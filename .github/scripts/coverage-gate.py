"""Fail when a pull request lowers test coverage in one of the areas it changes.

Usage: coverage-gate.py BASE HEAD FLAG...

Each FLAG is a Codecov flag, such as `rust` or `web`, judged on its own from the coverage Codecov recorded for the
repository named by GITHUB_REPOSITORY:

- patch: at least 80% of the lines HEAD adds or changes since its merge base with BASE, among those the flag's
  report covers, are hit; a partially hit line counts as missed;
- project: the flag's coverage at HEAD is at most one point below its coverage at the merge base, or at the nearest
  first-parent ancestor of it that Codecov has a report for.

With GITHUB_RUN_ID set, it first waits for that workflow run's upload of each flag to be processed, and fails if
none arrives or Codecov rejects one. It exits with status 1 when a flag fails or its coverage cannot be read.
"""

import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from fractions import Fraction

PATCH_TARGET = Fraction(80, 100)
PROJECT_THRESHOLD = Fraction(1, 100)
UPLOAD_TIMEOUT = 600
POLL_INTERVAL = 10
BASE_SEARCH_DEPTH = 20

OWNER, REPOSITORY = os.environ["GITHUB_REPOSITORY"].split("/")
API = f"https://api.codecov.io/api/v2/github/{OWNER}/repos/{REPOSITORY}"


def codecov(path):
    """Return the JSON Codecov answers for `path`, or None when it has no such record."""
    for attempt in range(3):
        try:
            with urllib.request.urlopen(f"{API}/{path}", timeout=30) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            if error.code == 404:
                return None
            if error.code < 500 or attempt == 2:
                raise
        except urllib.error.URLError:
            if attempt == 2:
                raise
        time.sleep(POLL_INTERVAL)


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def wait_for_upload(head, flag, run_id):
    deadline = time.monotonic() + UPLOAD_TIMEOUT
    while True:
        uploads = (codecov(f"commits/{head}/uploads/?page_size=100") or {}).get("results", [])
        states = [
            upload["state"]
            for upload in uploads
            if flag in upload["flags"] and f"/runs/{run_id}/" in f"{upload['build_url']}/"
        ]
        if "error" in states:
            sys.exit(f"{flag}: Codecov failed to process this run's upload")
        if states and "uploaded" not in states:
            return
        if time.monotonic() > deadline:
            sys.exit(f"{flag}: no processed upload from this run after {UPLOAD_TIMEOUT // 60} minutes")
        time.sleep(POLL_INTERVAL)


def changed_lines(base, head):
    """Map each file to the line numbers `head` adds or changes since `base`."""
    lines, path = {}, None
    for line in git("diff", "--unified=0", base, head).splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("@@") and path:
            start, _, count = line.split()[2][1:].partition(",")
            first, count = int(start), int(count or 1)
            lines.setdefault(path, set()).update(range(first, first + count))
    return lines


def percent(ratio):
    return f"{float(ratio * 100):.2f}%"


def coverage(totals):
    return Fraction(totals["hits"], totals["lines"]) if totals["lines"] else None


def check(flag, merge_base, head, changed):
    report = codecov(f"report/?sha={head}&flag={flag}")
    if report is None or coverage(report["totals"]) is None:
        print(f"{flag}: no coverage recorded at {head[:7]}")
        return False

    hits = total = 0
    for file in report["files"]:
        lines = changed.get(file["name"], ())
        for number, state in file["line_coverage"]:
            if number in lines:
                total += 1
                hits += state == 0
    patch_ok = total == 0 or Fraction(hits, total) >= PATCH_TARGET
    patch = f"{hits}/{total} changed lines hit ({percent(Fraction(hits, total))})" if total else "no changed line"
    print(f"{flag}: patch {patch}, needs {percent(PATCH_TARGET)}{'' if patch_ok else ' - FAIL'}")

    head_coverage = coverage(report["totals"])
    for sha in git("rev-list", "--first-parent", f"--max-count={BASE_SEARCH_DEPTH}", merge_base).split():
        base_totals = codecov(f"totals/?sha={sha}&flag={flag}")
        if base_totals and coverage(base_totals["totals"]) is not None:
            base_coverage = coverage(base_totals["totals"])
            break
    else:
        print(f"{flag}: project {percent(head_coverage)}, no base coverage to compare with")
        return patch_ok

    project_ok = head_coverage >= base_coverage - PROJECT_THRESHOLD
    print(
        f"{flag}: project {percent(base_coverage)} at {sha[:7]} -> {percent(head_coverage)}, "
        f"may drop {percent(PROJECT_THRESHOLD)}{'' if project_ok else ' - FAIL'}"
    )
    return patch_ok and project_ok


def main():
    base, head, *flags = sys.argv[1:]
    merge_base = git("merge-base", base, head).strip()
    changed = changed_lines(merge_base, head)
    run_id = os.environ.get("GITHUB_RUN_ID")
    results = []
    for flag in flags:
        if run_id:
            wait_for_upload(head, flag, run_id)
        results.append(check(flag, merge_base, head, changed))
    if not all(results):
        sys.exit(1)


if __name__ == "__main__":
    main()
