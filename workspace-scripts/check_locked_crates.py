#!/usr/bin/env python3
"""Fail when Cargo.lock holds a crate that is yanked, altered or has a known vulnerability.

Cargo only warns about a yanked crate that is already locked, so a stale lock can
ship one unnoticed. For every crates.io package in the lockfile this checks:

* the crates.io index lists the version, does not mark it yanked, and has the locked checksum;
* the OSV database (which carries RustSec and GitHub advisories) has no advisory for it.

"Unmaintained" notices are printed but do not fail: they name no defect.
A lookup that fails is an error, never a pass.

Usage: check_locked_crates.py [LOCKFILE]...    (default: the workspace Cargo.lock)
"""

from __future__ import annotations

import json
import sys
import tomllib
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
USER_AGENT = "structuredmerge-locked-crate-check"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
INDEX = "https://index.crates.io"
OSV = "https://api.osv.dev/v1"


def fetch(url: str, payload: dict | None = None) -> str:
    data = json.dumps(payload).encode() if payload is not None else None
    headers = {"User-Agent": USER_AGENT, "Content-Type": "application/json"}
    for attempt in range(3):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, data, headers), timeout=30) as response:
                return response.read().decode()
        except OSError:
            if attempt == 2:
                raise
    raise AssertionError("unreachable")


def index_path(name: str) -> str:
    name = name.lower()
    if len(name) < 3:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def locked_crates(lockfile: Path) -> list[dict]:
    packages = tomllib.loads(lockfile.read_text())["package"]
    return [package for package in packages if package.get("source") == CRATES_IO]


def index_problem(package: dict, releases: list[dict]) -> str | None:
    """What the crates.io index says is wrong with a locked package, if anything."""
    release = next((entry for entry in releases if entry["vers"] == package["version"]), None)
    if release is None:
        return "is not in the crates.io index"
    if release["cksum"] != package["checksum"]:
        return "has a checksum that differs from the crates.io index"
    return "is yanked" if release["yanked"] else None


def unmaintained(advisory: dict) -> bool:
    affected = advisory.get("affected", [])
    return bool(affected) and all(
        entry.get("database_specific", {}).get("informational") == "unmaintained" for entry in affected
    )


def check(lockfile: Path) -> tuple[list[str], list[str]]:
    """Problems that fail the check, and notices that do not."""
    packages = locked_crates(lockfile)
    problems, notices = [], []
    with ThreadPoolExecutor(16) as pool:
        indexes = pool.map(lambda package: fetch(f"{INDEX}/{index_path(package['name'])}"), packages)
        for package, index in zip(packages, indexes):
            if problem := index_problem(package, [json.loads(line) for line in index.splitlines()]):
                problems.append(f"{package['name']} {package['version']} {problem}")

        queries = [
            {"package": {"name": package["name"], "ecosystem": "crates.io"}, "version": package["version"]}
            for package in packages
        ]
        results = json.loads(fetch(f"{OSV}/querybatch", {"queries": queries}))["results"]
        if len(results) != len(packages):
            raise RuntimeError(f"OSV answered {len(results)} of {len(packages)} queries")
        hits = [
            (package, vulnerability["id"])
            for package, result in zip(packages, results)
            for vulnerability in result.get("vulns", [])
        ]
        advisories = pool.map(lambda hit: json.loads(fetch(f"{OSV}/vulns/{hit[1]}")), hits)
        for (package, identifier), advisory in zip(hits, advisories):
            summary = advisory.get("summary", "no summary")
            line = f"{package['name']} {package['version']} has advisory {identifier}: {summary}"
            (notices if unmaintained(advisory) else problems).append(line)
    return problems, notices


def main(argv: list[str] | None = None) -> int:
    lockfiles = [Path(argument) for argument in (sys.argv[1:] if argv is None else argv)] or [ROOT / "Cargo.lock"]
    failed = False
    for lockfile in lockfiles:
        problems, notices = check(lockfile)
        for notice in notices:
            print(f"notice: {notice}")
        for problem in problems:
            print(f"error: {problem}", file=sys.stderr)
        failed = failed or bool(problems)
        print(f"{lockfile}: {len(locked_crates(lockfile))} crates checked, {len(problems)} problems")
    if failed:
        print("Update each one with: cargo update <crate>", file=sys.stderr)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
