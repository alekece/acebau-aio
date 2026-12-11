import subprocess
import unittest
from unittest import mock

import rustsec


FRESH = "RUSTSEC-2099-0001"
TRACKED = "RUSTSEC-2099-0002"
IGNORED = "RUSTSEC-2099-0003"
POLICY = f"""[advisories]
ignore = [
    {{ id = "{IGNORED}", reason = "no patched release" }},
    "{TRACKED}",
]

[licenses]
allow = ["MIT"]
"""


def advisory(id, severity="error", graphs=(), notes=()):
    return {"type": "diagnostic", "fields": {
        "severity": severity, "advisory": {"id": id}, "graphs": list(graphs), "notes": list(notes),
    }}


def summary(errors):
    return {"type": "summary", "fields": {"advisories": {"errors": errors}}}


def item(title, label="rustsec", pull_request=False):
    return {"title": title, "labels": [{"name": label}], "html_url": f"https://example.invalid/{title}",
            **({"pull_request": {}} if pull_request else {})}


class ReadFindingsTest(unittest.TestCase):
    def test_keeps_warnings_and_merges_graphs(self):
        graph = {"Krate": {"name": "h2", "version": "0.3.26"}}
        findings = rustsec.read_findings(
            [advisory(FRESH, graphs=[graph]), advisory(FRESH, "warning", [graph]), advisory(TRACKED, "warning"),
             summary(1)], 1,
        )

        self.assertEqual(findings, {FRESH: [graph], TRACKED: []})

    def test_incomplete_or_failed_scans_fail_closed(self):
        failures = [
            ([advisory(FRESH)], 1),
            ([advisory(FRESH), summary(0)], 1),
            ([advisory(FRESH), summary(1)], 0),
            ([{"type": "log", "fields": {"level": "ERROR", "message": "no database"}}, summary(0)], 1),
            ([{"type": "diagnostic", "fields": {"code": "index-failure"}}, summary(0)], 0),
            ([{"type": "diagnostic", "fields": {"severity": "error", "message": "bad config"}}, summary(1)], 1),
            ([advisory("RUSTSEC-1"), summary(1)], 1),
        ]
        for records, exit_code in failures:
            with self.subTest(records=records), self.assertRaises(ValueError):
                rustsec.read_findings(records, exit_code)


class PolicyTest(unittest.TestCase):
    def test_without_ignores_keeps_every_other_setting(self):
        source = rustsec.without_ignores(POLICY)

        self.assertEqual(rustsec.tomllib.loads(source), {"advisories": {"ignore": []}, "licenses": {"allow": ["MIT"]}})

    def test_without_ignores_refuses_entries_sharing_a_line(self):
        with self.assertRaisesRegex(ValueError, "own line"):
            rustsec.without_ignores(f'[advisories]\nignore = ["{IGNORED}", "{TRACKED}"]\nyanked = "warn"\n')

    def test_removed_ignores_refuses_any_other_change(self):
        before = rustsec.tomllib.loads(POLICY)
        after = rustsec.tomllib.loads(POLICY.replace(f'    "{TRACKED}",\n', ""))

        self.assertEqual(rustsec.removed_ignores(before, after), [TRACKED])
        self.assertEqual(rustsec.removed_ignores(before, before), [])
        with self.assertRaisesRegex(ValueError, "only remove"):
            rustsec.removed_ignores(before, rustsec.tomllib.loads(POLICY.replace('"MIT"', '"GPL-3.0"')))
        with self.assertRaises(ValueError):
            rustsec.removed_ignores(before, rustsec.tomllib.loads(POLICY.replace(TRACKED, "RUSTSEC-2099-0009")))


class ManifestTest(unittest.TestCase):
    MANIFEST = """[package]
name = "acebau-api"

[dependencies]
h2 = "0.3"
h2-alias = { package = "h2", version = "0.3" }
serde = { version = "1", features = ["derive"] }

[dev-dependencies]
h2 = "0.3"

[target.'cfg(unix)'.dev-dependencies]
nix = "0.29"
"""

    def test_only_version_requirements_may_change(self):
        original = rustsec.without_requirements(rustsec.tomllib.loads(self.MANIFEST))
        bumped = self.MANIFEST.replace('"0.3"', '"0.4"').replace('version = "1"', 'version = "1.0.200"')

        self.assertEqual(rustsec.without_requirements(rustsec.tomllib.loads(bumped)), original)
        edits = [
            self.MANIFEST.replace('features = ["derive"]', 'features = ["derive", "rc"]'),
            self.MANIFEST.replace('features = ["derive"]', "default-features = false"),
            self.MANIFEST.replace('h2 = "0.3"', 'h2 = "0.3"\nevil = "1"'),
            self.MANIFEST + '\n[patch.crates-io]\nh2 = { path = "../h2" }\n',
        ]
        for edited in edits:
            with self.subTest(edited=edited):
                self.assertNotEqual(rustsec.without_requirements(rustsec.tomllib.loads(edited)), original)

    def test_rejects_unrelated_requirement_changes(self):
        original = rustsec.tomllib.loads(self.MANIFEST)
        unrelated = rustsec.tomllib.loads(self.MANIFEST.replace('"1"', '"2"'))
        allowed_in_one_table = rustsec.tomllib.loads(self.MANIFEST.replace(
            '[dev-dependencies]\nh2 = "0.3"', '[dev-dependencies]\nh2 = "0.4"',
        ))
        unrelated_duplicate = rustsec.tomllib.loads(self.MANIFEST.replace(
            '[dev-dependencies]\nh2 = "0.3"', '[dev-dependencies]\nh2 = "0.3"\nserde = "2"',
        ))

        rustsec.check_manifest_targets(original, rustsec.tomllib.loads(self.MANIFEST.replace('"0.3"', '"0.4"')),
                                       {"h2"})
        rustsec.check_manifest_targets(original, allowed_in_one_table, {"h2"})
        with self.assertRaisesRegex(ValueError, "outside its advisory"):
            rustsec.check_manifest_targets(original, unrelated, {"h2"})
        with self.assertRaisesRegex(ValueError, "outside its advisory"):
            rustsec.check_manifest_targets(original, unrelated_duplicate, {"h2"})


class SelectionTest(unittest.TestCase):
    def test_tracking_needs_the_label_and_the_exact_id_in_the_title(self):
        tracked = rustsec.tracking([
            item(f"Upgrade h2 for {TRACKED}"),
            item(f"{FRESH}0 typo"),
            item(FRESH, label="bug"),
            item(f"fix: resolve {IGNORED}", pull_request=True),
        ])

        self.assertEqual(sorted(tracked), [TRACKED, IGNORED])
        self.assertEqual(tracked[IGNORED][0]["kind"], "pull_request")

    def test_upgrade_targets_are_the_affected_package_and_its_direct_dependents(self):
        graph = {
            "Krate": {"name": "h2", "version": "0.3.26"},
            "parents": [
                {"Krate": {"name": "hyper", "version": "0.14.0"},
                 "parents": [{"Krate": {"name": "reqwest", "version": "0.11.0"}}]},
                {"Krate": {"name": "acebau-api", "version": "0.1.0"}},
            ],
        }

        self.assertEqual(rustsec.upgrade_targets([graph], {"acebau-api"}), [("h2", "0.3.26"), ("hyper", "0.14.0")])

    def test_check_selects_untracked_findings(self):
        graph = {
            "Krate": {"name": "h2", "version": "0.3.26"},
            "parents": [{
                "Krate": {"name": "reqwest", "version": "0.11.0"},
                "parents": [{"Krate": {"name": "acebau-api", "version": "0.1.0"}}],
            }],
        }
        findings = {FRESH: [graph], TRACKED: []}
        with mock.patch.multiple(rustsec, probe=mock.Mock(return_value=findings), find_fix=mock.Mock(return_value=None),
                                 workspace_members=mock.Mock(return_value={"acebau-api"})):
            report = rustsec.check([item(TRACKED)])

        self.assertEqual(report["candidate_ids"], [FRESH])
        self.assertEqual(report["findings"][FRESH]["manifest_targets"], ["reqwest"])

    def test_review_selects_obsolete_and_fixable_advisories(self):
        affected = "RUSTSEC-2099-0004"
        proposed = "RUSTSEC-2099-0005"
        findings = {TRACKED: [], affected: [], proposed: [], FRESH: []}
        policy = POLICY.replace(f'    "{TRACKED}",\n', f'    "{affected}",\n    "{proposed}",\n')
        fixes = {TRACKED: "cargo update -p h2@0.3.26"}
        with mock.patch.multiple(
            rustsec,
            POLICY=mock.Mock(exists=mock.Mock(return_value=True), read_text=mock.Mock(return_value=policy)),
            probe=mock.Mock(return_value=findings),
            find_fix=mock.Mock(side_effect=lambda id, targets, config: fixes.get(id)),
            workspace_members=mock.Mock(return_value=set()),
        ), rustsec.tempfile.TemporaryDirectory() as directory:
            report = rustsec.review([item(TRACKED), item(proposed, pull_request=True)], directory)

        self.assertEqual(report["candidate_ids"], [TRACKED, IGNORED])
        self.assertEqual(report["findings"][IGNORED]["status"], "obsolete")
        self.assertEqual(report["findings"][affected]["status"], "affected")
        self.assertNotIn(proposed, report["findings"])
        self.assertNotIn(FRESH, report["findings"])

    def test_review_selects_direct_dependencies_with_patched_manifest_releases(self):
        graph = {
            "Krate": {"name": "h2", "version": "0.3.26"},
            "parents": [{"Krate": {"name": "acebau-api", "version": "0.1.0"}}],
        }
        findings = rustsec.read_findings([
            advisory(IGNORED, graphs=[graph], notes=["Solution: Upgrade to >=0.4.0"]),
            summary(1),
        ], 1)
        with mock.patch.multiple(
            rustsec,
            POLICY=mock.Mock(exists=mock.Mock(return_value=True), read_text=mock.Mock(return_value=POLICY)),
            probe=mock.Mock(return_value=findings),
            find_fix=mock.Mock(return_value=None),
            workspace_members=mock.Mock(return_value={"acebau-api"}),
        ), rustsec.tempfile.TemporaryDirectory() as directory:
            report = rustsec.review([], directory)

        self.assertEqual(report["candidate_ids"], [TRACKED, IGNORED])
        self.assertEqual(report["findings"][IGNORED]["status"], "upgradable")
        self.assertEqual(report["findings"][IGNORED]["manifest_targets"], ["h2"])

    def test_review_selects_transitive_parent_manifest_upgrade(self):
        graph = {
            "Krate": {"name": "h2", "version": "0.3.26"},
            "parents": [{
                "Krate": {"name": "hyper", "version": "0.14.0"},
                "parents": [{
                    "Krate": {"name": "reqwest", "version": "0.11.0"},
                    "parents": [{"Krate": {"name": "acebau-api", "version": "0.1.0"}}],
                }],
            }],
        }
        findings = rustsec.read_findings([
            advisory(IGNORED, graphs=[graph], notes=["Solution: Upgrade to >=0.4.0"]),
            summary(1),
        ], 1)
        with mock.patch.multiple(
            rustsec,
            POLICY=mock.Mock(exists=mock.Mock(return_value=True), read_text=mock.Mock(return_value=POLICY)),
            probe=mock.Mock(return_value=findings),
            find_fix=mock.Mock(return_value=None),
            workspace_members=mock.Mock(return_value={"acebau-api"}),
        ), rustsec.tempfile.TemporaryDirectory() as directory:
            report = rustsec.review([], directory)

        self.assertEqual(report["candidate_ids"], [TRACKED, IGNORED])
        self.assertEqual(report["findings"][IGNORED]["status"], "upgradable")
        self.assertEqual(report["findings"][IGNORED]["manifest_targets"], ["reqwest"])


class LockfileTest(unittest.TestCase):
    def test_only_newer_registry_versions_of_targets_count(self):
        def lock(*packages):
            return {"package": [{"name": name, "version": version, "source": source}
                                for name, version, source in packages]}

        before = lock(("h2", "0.3.9", rustsec.REGISTRY), ("other", "1.0.0", rustsec.REGISTRY))
        after = lock(("h2", "0.3.10", rustsec.REGISTRY), ("h2", "0.3.8", rustsec.REGISTRY),
                     ("h2", "0.4.0", "git+https://example.invalid"), ("other", "2.0.0", rustsec.REGISTRY))

        self.assertEqual(rustsec.targeted_updates(before, after, {("h2", "0.3.9")}), [("h2", "0.3.9", "0.3.10")])

    def test_find_fix_only_ignores_resolution_failures(self):
        resolution = mock.Mock(
            returncode=1, args=["cargo", "update"], stdout="",
            stderr="error: failed to select a version for the requirement",
        )
        registry = mock.Mock(
            returncode=1, args=["cargo", "update"], stdout="", stderr="error: download of config.json failed",
        )
        with mock.patch.object(rustsec.subprocess, "run", return_value=resolution):
            self.assertIsNone(rustsec.find_fix(FRESH, [("h2", "0.3.26")], None))
        with mock.patch.object(rustsec.subprocess, "run", return_value=registry):
            with self.assertRaises(subprocess.CalledProcessError):
                rustsec.find_fix(FRESH, [("h2", "0.3.26")], None)


if __name__ == "__main__":
    unittest.main()
