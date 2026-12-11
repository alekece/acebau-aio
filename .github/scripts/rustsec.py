"""Deterministic RustSec decisions for the RustSec check and ignore review workflows.

Commands, run from the repository root:

- `check`: scan with the ignores of `deny.toml` and select the advisories no open `rustsec` issue or pull request
  names in its title.
- `review`: select the ignored advisories that no longer apply or that a targeted update resolves, and the advisories
  an open `rustsec` issue tracks that a targeted update now resolves. An advisory an open `rustsec` pull request
  names is skipped.
- `verify <report> <proposal> <title>`: check a proposed pull request, a git bundle or patch on the scanned commit,
  and print the advisory IDs it resolves. Fails when the proposal changes anything but the lockfile, the manifests
  or the ignores of the advisories its title names, leaves one of them, brings a new advisory, fails the dependency
  policy or no longer builds, or, without a manifest change, when its lockfile is not one targeted `cargo update`.

`check` and `review` write the report to `$RUNNER_TEMP/rustsec/report.json` and set the `needs_agent` step output.
Every scan covers all features. A scanner, registry or configuration failure stops a command: it is never a clean scan.
"""

import copy
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib


ADVISORY_ID = re.compile(r"\bRUSTSEC-[0-9]{4}-[0-9]{4}\b", re.ASCII)
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
MANIFEST = re.compile(r"Cargo\.toml|crates/[^/]+/Cargo\.toml")
POLICY = Path("deny.toml")
RESOLUTION_FAILURES = (
    "failed to select a version",
    "did not match any packages",
    "no matching package",
)


class Findings(dict):
    def __init__(self):
        super().__init__()
        self.patched_versions = {}


def read_findings(records, exit_code):
    """Advisory ID -> the dependency graphs it affects, from cargo-deny's JSON lines."""
    findings = Findings()
    summary = None
    errors = 0

    for record in records:
        kind = record["type"]
        fields = record.get("fields") or {}
        if kind == "log" and fields.get("level") == "ERROR":
            raise ValueError(f"cargo-deny failed: {fields.get('message')}")

        if kind == "summary":
            if summary is not None:
                raise ValueError("cargo-deny emitted several summaries")
            summary = fields.get("advisories") or {}

        if kind != "diagnostic":
            continue

        if fields.get("code") == "index-failure":
            raise ValueError("cargo-deny could not read the registry index")

        advisory = fields.get("advisory")
        if fields.get("severity") == "error":
            if not advisory:
                raise ValueError(f"cargo-deny reported a non-advisory error: {fields.get('message')}")
            errors += 1

        if advisory:
            id = advisory.get("id")
            if not isinstance(id, str) or not ADVISORY_ID.fullmatch(id):
                raise ValueError("Invalid RustSec ID")
            graphs = findings.setdefault(id, [])
            graphs.extend(graph for graph in fields.get("graphs", []) if graph not in graphs)
            solutions = [note.removeprefix("Solution: Upgrade to ").partition(" (try `")[0]
                         for note in fields.get("notes", [])
                         if note.startswith("Solution: Upgrade to ")]
            if solutions:
                findings.patched_versions[id] = sorted(set(findings.patched_versions.get(id, []) + solutions))

    if summary is None or type(summary.get("errors")) is not int:
        raise ValueError("cargo-deny did not complete its advisory scan")

    if summary["errors"] != errors or exit_code != int(errors > 0):
        raise ValueError("cargo-deny's summary, diagnostics and exit code disagree")

    return findings


def policy_config():
    return POLICY if POLICY.exists() else None


def probe(config, fetch=False):
    result = subprocess.run(
        ["cargo", "deny", "--locked", "--workspace", "--all-features", "--format", "json", "check",
         *([] if config is None else ["--config", str(config)]), "advisories",
         *([] if fetch else ["--disable-fetch"])],
        capture_output=True,
        text=True,
        check=False,
    )
    records = [json.loads(line) for output in (result.stdout, result.stderr)
               for line in output.splitlines() if line.strip()]

    return read_findings(records, result.returncode)


def ignored_ids(policy):
    ids = []
    for entry in policy.get("advisories", {}).get("ignore", []):
        id = entry.get("id") if isinstance(entry, dict) else entry
        if not isinstance(id, str) or not ADVISORY_ID.fullmatch(id) or id in ids:
            raise ValueError(f"Only distinct RustSec IDs can be ignored, found {id!r}")
        ids.append(id)

    return ids


def without_ignores(source):
    """The policy text with no advisory ignored and every other setting unchanged."""
    policy = tomllib.loads(source)
    ids = ignored_ids(policy)
    result = "".join(line for line in source.splitlines(keepends=True)
                     if not any(f'"{id}"' in line or f"'{id}'" in line for id in ids))
    expected = copy.deepcopy(policy)
    if ids:
        expected["advisories"]["ignore"] = []

    try:
        if tomllib.loads(result) == expected:
            return result
    except tomllib.TOMLDecodeError:
        pass

    raise ValueError("deny.toml must list each ignored advisory on its own line")


def tracking(open_items):
    """Advisory ID -> the open `rustsec` issues and pull requests naming it in their title."""
    tracked = {}
    for item in open_items:
        if not any(label["name"] == "rustsec" for label in item["labels"]):
            continue

        kind = "pull_request" if "pull_request" in item else "issue"
        for id in set(ADVISORY_ID.findall(item["title"])):
            tracked.setdefault(id, []).append({"kind": kind, "url": item["html_url"]})

    return tracked


def upgrade_targets(graphs, members):
    """The affected packages and their direct dependents outside the workspace, as [name, version]."""
    return sorted({
        (node["Krate"]["name"], node["Krate"]["version"])
        for graph in graphs
        for node in [graph, *graph.get("parents", [])]
        if node["Krate"]["name"] not in members
    })


def direct_dependencies(graphs, members):
    """The packages on affected dependency paths that workspace members depend on directly."""
    targets = set()

    def walk(node):
        name = node["Krate"]["name"]
        for parent in node.get("parents", []):
            if parent["Krate"]["name"] in members:
                targets.add(name)
            else:
                walk(parent)

    for graph in graphs:
        walk(graph)

    return sorted(targets)


def workspace_members():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
    ))

    return {package["name"] for package in metadata["packages"]}


def find_fix(id, targets, config):
    """The first targeted `cargo update` that removes the advisory. Leaves `Cargo.lock` unchanged."""
    lockfile = Path("Cargo.lock")
    original = lockfile.read_text()
    try:
        for name, version in targets:
            result = subprocess.run(["cargo", "update", "-p", f"{name}@{version}"],
                                    capture_output=True, text=True, check=False)
            if result.returncode and not any(message in result.stderr.lower() for message in RESOLUTION_FAILURES):
                raise subprocess.CalledProcessError(
                    result.returncode, result.args, output=result.stdout, stderr=result.stderr,
                )
            if result.returncode == 0 and lockfile.read_text() != original and id not in probe(config):
                return f"cargo update -p {name}@{version}"

            lockfile.write_text(original)
    finally:
        lockfile.write_text(original)

    return None


def open_items():
    output = subprocess.check_output([
        "gh", "api", "--paginate", "--slurp",
        f"repos/{os.environ['GITHUB_REPOSITORY']}/issues?state=open&labels=rustsec&per_page=100",
    ])

    return [item for page in json.loads(output) for item in page]


def packages(graphs):
    return sorted({f"{graph['Krate']['name']}@{graph['Krate']['version']}" for graph in graphs})


def check(items):
    config = policy_config()
    findings = probe(config, fetch=True)
    tracked = tracking(items)
    candidates = sorted(id for id in findings if id not in tracked)
    members = workspace_members() if candidates else set()
    report = {"findings": {}, "candidate_ids": candidates}

    for id, graphs in sorted(findings.items()):
        finding = {"packages": packages(graphs), "tracked_by": [item["url"] for item in tracked.get(id, [])]}
        if id in candidates:
            finding["upgrade_targets"] = upgrade_targets(graphs, members)
            finding["fix"] = find_fix(id, finding["upgrade_targets"], config)
            finding["manifest_targets"] = direct_dependencies(graphs, members)
        report["findings"][id] = finding

    return report


def review(items, directory):
    source = POLICY.read_text() if POLICY.exists() else ""
    ignored = ignored_ids(tomllib.loads(source))
    config = Path(directory) / "deny.toml"
    config.write_text(without_ignores(source))
    findings = probe(config, fetch=True)
    tracked = tracking(items)
    members = workspace_members()
    report = {"findings": {}, "candidate_ids": []}

    for id in sorted(set(ignored) | set(findings)):
        tracked_by = tracked.get(id, [])
        # An open pull request already proposes a fix, and the daily check handles an untracked finding.
        if any(item["kind"] == "pull_request" for item in tracked_by) or (id not in ignored and not tracked_by):
            continue

        finding = {"ignored": id in ignored, "tracked_by": [item["url"] for item in tracked_by]}
        if id not in findings:
            finding["status"] = "obsolete"
        else:
            finding["packages"] = packages(findings[id])
            finding["upgrade_targets"] = upgrade_targets(findings[id], members)
            finding["fix"] = find_fix(id, finding["upgrade_targets"], config)
            patched = findings.patched_versions.get(id, []) if isinstance(findings, Findings) else []
            manifests = direct_dependencies(findings[id], members) if patched else []
            if patched and manifests:
                finding["patched_versions"] = patched
                finding["manifest_targets"] = manifests
            finding["status"] = "fixable" if finding["fix"] else "upgradable" if manifests else "affected"

        report["findings"][id] = finding
        if finding["status"] != "affected":
            report["candidate_ids"].append(id)

    return report


def changed_files(base):
    """The paths the proposal modifies, refusing anything but edits of the lockfile, manifests and policy."""
    raw = subprocess.check_output(["git", "diff", "--raw", "--no-renames", "-z", base, "HEAD"])
    fields = raw.decode().split("\0")
    changes = set()
    for metadata, path in zip(fields[::2], fields[1::2]):
        old_mode, new_mode, _, _, status = metadata.split()
        if (old_mode, new_mode, status) != (":100644", "100644", "M"):
            raise ValueError(f"The proposal may only edit existing files, not {path}")
        if path not in {"Cargo.lock", "deny.toml"} and not MANIFEST.fullmatch(path):
            raise ValueError(f"The proposal may not change {path}")
        changes.add(path)

    if not changes:
        raise ValueError("The proposal changes nothing")

    return changes


def removed_ignores(before, after):
    """The advisories whose ignore the proposed policy removes, refusing any other policy change."""
    kept = set(ignored_ids(after))
    removed = [id for id in ignored_ids(before) if id not in kept]
    expected = copy.deepcopy(before)
    if removed:
        expected["advisories"]["ignore"] = [
            entry for entry in expected["advisories"]["ignore"]
            if (entry.get("id") if isinstance(entry, dict) else entry) not in removed
        ]

    if expected != after:
        raise ValueError("The proposed deny.toml may only remove ignores")

    return removed


def targeted_updates(before, after, targets):
    """The upgrades of targeted registry packages between two lockfiles, as (name, old, new)."""
    def versions(lock):
        return {(package["name"], package["version"]) for package in lock["package"]
                if package.get("source") == REGISTRY}

    def key(version):
        return tuple(int(part) for part in re.findall(r"[0-9]+", re.split(r"[-+]", version)[0]))

    original, proposed = versions(before), versions(after)

    return sorted(
        (name, old, new)
        for name, old in (original - proposed) & targets
        for new_name, new in proposed - original
        if name == new_name and key(new) > key(old)
    )


def without_requirements(manifest):
    """The manifest with the version requirement of each dependency blanked."""
    manifest = copy.deepcopy(manifest)
    for table in [manifest, manifest.get("workspace", {}), *manifest.get("target", {}).values()]:
        for kind in {"dependencies", "dev-dependencies", "build-dependencies"} & table.keys():
            for name, requirement in table[kind].items():
                if isinstance(requirement, str):
                    table[kind][name] = {}
                elif isinstance(requirement, dict):
                    requirement.pop("version", None)

    return manifest


def changed_requirements(before, after):
    """The package names of dependency declarations whose version requirements changed."""
    def requirements(manifest):
        result = {}
        tables = [
            (("root",), manifest),
            (("workspace",), manifest.get("workspace", {})),
            *((("target", target), table) for target, table in manifest.get("target", {}).items()),
        ]
        for path, table in tables:
            for kind in {"dependencies", "dev-dependencies", "build-dependencies"} & table.keys():
                for name, requirement in table[kind].items():
                    version = requirement if isinstance(requirement, str) else requirement.get("version")
                    package = requirement.get("package", name) if isinstance(requirement, dict) else name
                    result[(*path, kind, name)] = (package, version)
        return result

    original, proposed = requirements(before), requirements(after)
    return sorted({
        (original.get(key) or proposed[key])[0]
        for key in set(original) | set(proposed)
        if original.get(key) != proposed.get(key)
    })


def check_manifest_targets(before, after, allowed):
    changed = changed_requirements(before, after)
    unrelated = sorted(set(changed) - set(allowed))
    if unrelated:
        raise ValueError(f"The proposal changes dependency requirements outside its advisory: {unrelated}")


def reproduce_lockfile(base, updates):
    """Check that one of the `cargo update` commands, run on the scanned lockfile, yields the proposed lockfile."""
    lockfile = Path("Cargo.lock")
    proposed_text = lockfile.read_text()
    original_text = subprocess.check_output(["git", "show", f"{base}:Cargo.lock"], text=True)
    try:
        for update in updates:
            lockfile.write_text(original_text)
            result = subprocess.run(["cargo", "update", *update], stdout=sys.stderr, check=False)
            if result.returncode == 0 and tomllib.loads(lockfile.read_text()) == tomllib.loads(proposed_text):
                return
    finally:
        lockfile.write_text(proposed_text)

    raise ValueError("The lockfile must be what one targeted cargo update gives")


def apply_proposal(base, proposal):
    git = ["git", "-c", "core.hooksPath=/dev/null", "-c", "user.name=RustSec verification",
           "-c", "user.email=rustsec@example.invalid"]
    if proposal.endswith(".bundle"):
        heads = subprocess.check_output([*git, "bundle", "list-heads", proposal], text=True).split()
        if len(heads) != 2:
            raise ValueError("The bundle must hold one branch")
        subprocess.run([*git, "fetch", "--no-tags", proposal, heads[1]], check=True, stdout=sys.stderr)
        subprocess.run([*git, "checkout", "--detach", heads[0]], check=True, stdout=sys.stderr)
    else:
        subprocess.run([*git, "am", "--no-3way", proposal], check=True, stdout=sys.stderr)

    merge_base = subprocess.check_output([*git, "merge-base", base, "HEAD"], text=True).strip()
    if merge_base != base or subprocess.check_output([*git, "rev-parse", "HEAD"], text=True).strip() == base:
        raise ValueError("The proposal must build on the scanned commit")


def verify(report_path, proposal, title):
    report = json.loads(Path(report_path).read_text())
    base = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if report["sha"] != base:
        raise ValueError("The checkout is not the scanned commit")

    ids = sorted(set(ADVISORY_ID.findall(title)))
    if not ids or not set(ids) <= set(report["candidate_ids"]):
        raise ValueError("The title must name advisories the scan selected, and only those")

    before = probe(policy_config(), fetch=True)
    policy_before = tomllib.loads(POLICY.read_text()) if POLICY.exists() else {}
    apply_proposal(base, proposal)
    changes = changed_files(base)

    policy_after = tomllib.loads(POLICY.read_text()) if POLICY.exists() else {}
    removed = removed_ignores(policy_before, policy_after)
    if set(removed) != set(ids) & set(ignored_ids(policy_before)):
        raise ValueError("The proposal must remove the ignore of each ignored advisory its title names, and only those")

    manifests = sorted(path for path in changes if MANIFEST.fullmatch(path))
    allowed = {
        target[0]
        for id in ids
        for target in report["findings"][id].get("upgrade_targets", [])
    } | {
        package.rsplit("@", 1)[0]
        for id in ids
        for package in report["findings"][id].get("packages", [])
    } | {
        target
        for id in ids
        for target in report["findings"][id].get("manifest_targets", [])
    }
    for path in manifests:
        original = tomllib.loads(subprocess.check_output(["git", "show", f"{base}:{path}"], text=True))
        proposed = tomllib.loads(Path(path).read_text())
        if without_requirements(original) != without_requirements(proposed):
            raise ValueError(f"The proposal may only change dependency version requirements in {path}")
        check_manifest_targets(original, proposed, allowed)

    if manifests:
        reproduce_lockfile(base, [["--workspace"]])
    elif "Cargo.lock" in changes:
        targets = {tuple(target) for id in ids for target in report["findings"][id].get("upgrade_targets", [])}
        original = tomllib.loads(subprocess.check_output(["git", "show", f"{base}:Cargo.lock"], text=True))
        updates = targeted_updates(original, tomllib.loads(Path("Cargo.lock").read_text()), targets)
        reproduce_lockfile(base, [["-p", f"{name}@{old}", "--precise", new] for name, old, new in updates])

    after = probe(policy_config())
    if set(after) & set(ids):
        raise ValueError(f"The proposal leaves {sorted(set(after) & set(ids))}")
    if set(after) - set(before):
        raise ValueError(f"The proposal brings new advisories: {sorted(set(after) - set(before))}")

    subprocess.run(["cargo", "deny", "--locked", "--workspace", "--all-features", "check",
                    "bans", "licenses", "sources"], check=True, stdout=sys.stderr)
    if changes != {"deny.toml"}:
        subprocess.run(["cargo", "check", "--locked", "--workspace", "--all-targets", "--all-features"],
                       check=True, stdout=sys.stderr)

    return ids


def publish(report):
    report["sha"] = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    directory = Path(os.environ["RUNNER_TEMP"]) / "rustsec"
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "report.json").write_text(json.dumps(report, indent=2))
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        output.write(f"needs_agent={'true' if report['candidate_ids'] else 'false'}\n")
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
        summary.write(f"## RustSec\n\n```json\n{json.dumps(report, indent=2)}\n```\n")


if __name__ == "__main__":
    command, *args = sys.argv[1:]
    if command == "check":
        publish(check(open_items()))
    elif command == "review":
        with tempfile.TemporaryDirectory(dir=os.environ.get("RUNNER_TEMP")) as directory:
            publish(review(open_items(), directory))
    elif command == "verify":
        print(json.dumps(verify(*args)))
    else:
        raise ValueError(f"Unknown command: {command}")
