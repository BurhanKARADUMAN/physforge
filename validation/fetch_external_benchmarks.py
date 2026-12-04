#!/usr/bin/env python3
"""Fetch pinned external GATE/Geant4 data exports and verify SHA-256 before use.

Uses only Python's standard library. Existing files are never overwritten unless
--force is explicitly passed. All downloads are pinned to immutable source commits.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "validation" / "external-benchmarks" / "manifest.json"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()



def git_blob_sha1(payload: bytes) -> str:
    """Return Git SHA-1 object ID for a blob payload."""
    header = f"blob {len(payload)}".encode("ascii") + bytes([0])
    return hashlib.sha1(header + payload).hexdigest()


def source_url(repo: str, commit: str, path: str) -> str:
    return f"https://raw.githubusercontent.com/{repo}/{commit}/{path}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--force", action="store_true", help="replace an existing file only after its new content hash passes")
    args = parser.parse_args()

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    failures: list[str] = []
    downloaded = 0
    skipped = 0

    for dataset in manifest["datasets"].values():
        repo = dataset["repository"]
        commit = dataset["source_commit"]
        for item in dataset["files"]:
            dest = ROOT / item["local_path"]
            expected = item["sha256"]
            dest.parent.mkdir(parents=True, exist_ok=True)

            if dest.is_file() and not args.force:
                payload = dest.read_bytes()
                actual = hashlib.sha256(payload).hexdigest()
                actual_blob = git_blob_sha1(payload)
                expected_blob = item.get("git_blob_sha1")

                if actual == expected and (
                    expected_blob is None or actual_blob == expected_blob
                ):
                    suffix = (
                        f" git_blob_sha1={actual_blob}"
                        if expected_blob else ""
                    )
                    print(f"OK existing  {item['id']}  sha256={actual}{suffix}")
                    skipped += 1
                    continue

                failures.append(
                    f"{item['id']}: existing file provenance mismatch "
                    f"(sha256={actual}, git_blob_sha1={actual_blob})"
                )
                continue

            url = source_url(repo, commit, item["source_path"])
            request = urllib.request.Request(url, headers={"User-Agent": "PhysForge-external-benchmark-fetcher/1.0"})
            try:
                with urllib.request.urlopen(request, timeout=45) as response:
                    payload = response.read()
            except (urllib.error.URLError, TimeoutError) as exc:
                failures.append(f"{item['id']}: download failed: {exc}")
                continue

            actual = hashlib.sha256(payload).hexdigest()
            actual_blob = git_blob_sha1(payload)
            expected_blob = item.get("git_blob_sha1")

            if actual != expected:
                failures.append(
                    f"{item['id']}: downloaded SHA-256 mismatch; "
                    f"expected {expected}, got {actual}"
                )
                continue

            if expected_blob is not None and actual_blob != expected_blob:
                failures.append(
                    f"{item['id']}: Git blob SHA-1 mismatch; "
                    f"expected {expected_blob}, got {actual_blob}"
                )
                continue

            temp = dest.with_suffix(dest.suffix + ".download")
            temp.write_bytes(payload)
            temp.replace(dest)
            suffix = (
                f" git_blob_sha1={actual_blob}"
                if expected_blob else ""
            )
            print(
                f"DOWNLOADED  {item['id']}  {len(payload)} bytes  "
                f"sha256={actual}{suffix}"
            )
            downloaded += 1

    print(f"\nFetch summary: downloaded={downloaded}, already_verified={skipped}, failures={len(failures)}")
    if failures:
        for failure in failures:
            print("ERROR:", failure, file=sys.stderr)
        return 1
    print("All pinned source files passed SHA-256 verification.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
