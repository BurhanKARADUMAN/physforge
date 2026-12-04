#!/usr/bin/env python3
"""Recompute selected statistics from external GATE/Geant4 run exports.

This is an external-data integrity and statistical-reaggregation suite. It does
not validate the underlying Geant4 physics against laboratory truth.
Standard library only.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent
BENCHMARK_ROOT = ROOT / "external-benchmarks"
DATA_ROOT = BENCHMARK_ROOT / "data"
MANIFEST_PATH = BENCHMARK_ROOT / "manifest.json"
Z_975 = 1.959963984540054
T_975_DF2 = 4.302652729911275


class BenchmarkError(RuntimeError):
    pass


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def require(condition: bool, message: str) -> None:
    if not condition:
        raise BenchmarkError(message)


def read_csv(path: Path, required: set[str]) -> list[dict[str, str]]:
    require(path.is_file(), f"Missing source data file: {path}")
    with path.open("r", encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        fields = set(reader.fieldnames or [])
        require(required <= fields, f"{path.name}: missing columns {sorted(required - fields)}")
        rows = list(reader)
    require(bool(rows), f"{path.name}: CSV is empty")
    return rows


def git_blob_sha1_file(path: Path) -> str:
    payload = path.read_bytes()
    header = f"blob {len(payload)}\0".encode("ascii")
    return hashlib.sha1(header + payload).hexdigest()


def verify_manifest_files(manifest: dict[str, Any]) -> dict[str, str]:
    verified: dict[str, str] = {}
    for dataset in manifest["datasets"].values():
        for item in dataset["files"]:
            path = ROOT.parent / item["local_path"]
            require(path.is_file(), f"Missing data file {path}; run validation/fetch_external_benchmarks.py first")
            actual_sha256 = sha256_file(path)
            expected_sha256 = item.get("sha256")
            expected_blob = item.get("git_blob_sha1")
            require(expected_sha256 or expected_blob, f"{item['id']}: manifest has no content hash")
            if expected_sha256:
                require(actual_sha256 == expected_sha256, f"SHA-256 mismatch for {item['id']}: expected {expected_sha256}, got {actual_sha256}")
            if expected_blob:
                actual_blob = git_blob_sha1_file(path)
                require(actual_blob == expected_blob, f"Git blob SHA-1 mismatch for {item['id']}: expected {expected_blob}, got {actual_blob}")
            verified[item["id"]] = actual_sha256
    return verified


def wilson_interval(successes: int, trials: int, z: float = Z_975) -> tuple[float, float]:
    require(trials > 0 and 0 <= successes <= trials, "Wilson interval requires 0 <= successes <= trials and trials > 0")
    p = successes / trials
    z2 = z * z
    denom = 1.0 + z2 / trials
    center = (p + z2 / (2.0 * trials)) / denom
    half = z * math.sqrt((p * (1.0 - p) / trials) + z2 / (4.0 * trials * trials)) / denom
    return max(0.0, center - half), min(1.0, center + half)


def fisher_two_sided_zero_cell(successes_on: int, trials_on: int, successes_off: int, trials_off: int) -> float:
    """Two-sided Fisher exact p-value for a 2x2 table with zero OFF successes.

    The exact probability ordering definition is used: sum all hypergeometric
    table probabilities less than or equal to the observed table probability.
    Log-gamma arithmetic avoids forming large combinations directly.
    """
    require(trials_on > 0 and trials_off > 0, "Fisher test requires positive group sizes")
    require(successes_on >= 0 and successes_off == 0, "This exact-tail helper expects OFF successes == 0")
    require(successes_on <= trials_on, "ON successes cannot exceed ON trials")
    total_n = trials_on + trials_off
    total_success = successes_on

    def log_choose(n: int, k: int) -> float:
        if k < 0 or k > n:
            return float("-inf")
        return math.lgamma(n + 1) - math.lgamma(k + 1) - math.lgamma(n - k + 1)

    def log_pmf(x: int) -> float:
        return (
            log_choose(total_success, x)
            + log_choose(total_n - total_success, trials_on - x)
            - log_choose(total_n, trials_on)
        )

    lower = max(0, trials_on - (total_n - total_success))
    upper = min(total_success, trials_on)
    observed_log_p = log_pmf(successes_on)
    probabilities = [
        math.exp(log_pmf(x))
        for x in range(lower, upper + 1)
        if log_pmf(x) <= observed_log_p + 1e-12
    ]
    return min(1.0, sum(probabilities))


def summarize_radiant(manifest: dict[str, Any]) -> dict[str, Any]:
    dataset = manifest["datasets"]["radiantdaq_fluorescence"]
    reference = dataset["reference"]
    per_run: dict[tuple[str, int], dict[str, Any]] = {}

    for item in dataset["files"]:
        if item.get("kind") == "run_summary":
            continue
        path = ROOT.parent / item["local_path"]
        rows = read_csv(path, {"eventID", "deposited_energy_keV"})
        ids: set[int] = set()
        values: list[float] = []
        for row in rows:
            event_id = int(row["eventID"])
            value = float(row["deposited_energy_keV"])
            require(event_id not in ids, f"{item['id']}: duplicate eventID {event_id}")
            require(math.isfinite(value) and value >= 0.0 and value <= 511.01, f"{item['id']}: invalid deposited energy {value} keV")
            ids.add(event_id)
            values.append(value)

        require(len(rows) == 10000 and len(ids) == 10000, f"{item['id']}: expected exactly 10,000 unique event rows")
        roi = sum(reference["roi_low_keV_inclusive"] <= value <= reference["roi_high_keV_inclusive"] for value in values)
        nearfull = sum(reference["nearfull_low_keV_inclusive"] <= value <= reference["nearfull_high_keV_inclusive"] for value in values)
        key = (item["condition"], int(item["seed"]))
        per_run[key] = {
            "rows": len(rows),
            "unique_event_ids": len(ids),
            "roi_400_440": roi,
            "nearfull_490_520": nearfull,
            "mean_edep_keV": sum(values) / len(values),
        }
        expected_roi = reference["per_seed_roi_events"][str(item["seed"])][item["condition"]]
        require(roi == expected_roi, f"{item['id']}: ROI count mismatch: expected {expected_roi}, got {roi}")

    run_metrics_item = next(x for x in dataset["files"] if x.get("kind") == "run_summary")
    metrics_rows = read_csv(ROOT.parent / run_metrics_item["local_path"], {
        "seed", "condition", "histories", "roi_400_440", "nearfull_490_520"
    })
    require(len(metrics_rows) == 4, f"RadiantDAQ run_metrics.csv: expected 4 rows, got {len(metrics_rows)}")
    for row in metrics_rows:
        key = (row["condition"], int(row["seed"]))
        require(key in per_run, f"Unexpected run-metrics row {key}")
        detail = per_run[key]
        require(int(row["histories"]) == detail["rows"], f"{key}: histories disagree with event CSV")
        require(int(row["roi_400_440"]) == detail["roi_400_440"], f"{key}: ROI count disagrees with event CSV")
        require(int(row["nearfull_490_520"]) == detail["nearfull_490_520"], f"{key}: near-full count disagrees with event CSV")

    totals: dict[str, dict[str, int]] = {}
    for condition in ("ON", "OFF"):
        selected = [detail for (cond, _seed), detail in per_run.items() if cond == condition]
        histories = sum(detail["rows"] for detail in selected)
        roi = sum(detail["roi_400_440"] for detail in selected)
        nearfull = sum(detail["nearfull_490_520"] for detail in selected)
        require(histories == reference["primaries_per_condition"], f"{condition}: incorrect total histories")
        require(roi == reference["roi_events"][condition], f"{condition}: total ROI count differs from published source summary")
        require(nearfull == reference["nearfull_events"][condition], f"{condition}: near-full count differs from published source summary")
        totals[condition] = {"primaries": histories, "roi_400_440": roi, "nearfull_490_520": nearfull}

    on_lo, on_hi = wilson_interval(totals["ON"]["roi_400_440"], totals["ON"]["primaries"])
    off_lo, off_hi = wilson_interval(totals["OFF"]["roi_400_440"], totals["OFF"]["primaries"])
    fisher_p = fisher_two_sided_zero_cell(
        totals["ON"]["roi_400_440"], totals["ON"]["primaries"],
        totals["OFF"]["roi_400_440"], totals["OFF"]["primaries"]
    )

    return {
        "status": "PASS",
        "evidence_class": "GATE/Geant4 Monte Carlo event-level energy-deposition exports; not experiment",
        "source_repository": dataset["repository"],
        "source_commit": dataset["source_commit"],
        "per_run": {f"{condition}_seed{seed}": values for (condition, seed), values in sorted(per_run.items())},
        "condition_totals": totals,
        "roi_fraction": {"ON": totals["ON"]["roi_400_440"] / totals["ON"]["primaries"], "OFF": 0.0},
        "wilson_95_ci_roi_fraction": {"ON": [on_lo, on_hi], "OFF": [off_lo, off_hi]},
        "fisher_exact_two_sided_p": fisher_p,
        "interpretation": "Recounting confirms the published event-level ROI and near-full counts. The Fisher/Wilson intervals are conditional counting statistics only; they do not quantify physics-model, geometry, material, or detector-response uncertainty.",
    }


def sample_statistics(values: list[float]) -> dict[str, float]:
    require(len(values) >= 2, "Sample statistics require at least two observations")
    mean = sum(values) / len(values)
    variance = sum((value - mean) ** 2 for value in values) / (len(values) - 1)
    sd = math.sqrt(variance)
    sem = sd / math.sqrt(len(values))
    half_width = T_975_DF2 * sem if len(values) == 3 else float("nan")
    return {
        "n": len(values),
        "mean": mean,
        "sample_sd": sd,
        "sem": sem,
        "t_95_df2_ci": [mean - half_width, mean + half_width] if len(values) == 3 else [],
    }


def summarize_proton(manifest: dict[str, Any]) -> dict[str, Any]:
    dataset = manifest["datasets"]["proton_gate_physics_lists"]
    item = dataset["files"][0]
    rows = read_csv(ROOT.parent / item["local_path"], {
        "folder", "physics", "energy_MeV", "primaries", "replicate", "seed",
        "peak_depth_mm", "distal_R80_mm", "distal_R20_mm",
        "distal_80_20_falloff_mm", "edep_MeV_per_primary"
    })
    reference = dataset["reference"]
    require(len(rows) == reference["expected_rows"], f"Proton benchmark: expected 36 rows, got {len(rows)}")
    seeds = [row["seed"] for row in rows]
    folders = [row["folder"] for row in rows]
    require(len(set(seeds)) == len(seeds), "Proton benchmark: duplicate random seeds")
    require(len(set(folders)) == len(folders), "Proton benchmark: duplicate run folder IDs")
    require({int(row["primaries"]) for row in rows} == {reference["primaries_per_run"]}, "Proton benchmark: unexpected histories per run")

    groups: dict[tuple[str, int], list[dict[str, str]]] = defaultdict(list)
    for row in rows:
        groups[(row["physics"], int(row["energy_MeV"]))].append(row)
    require(len(groups) == 12, f"Proton benchmark: expected 12 physics/energy groups, got {len(groups)}")

    summarized: dict[str, Any] = {}
    precision = float(reference["published_precision_tolerance"])
    for (physics, energy), group in sorted(groups.items()):
        require(len(group) == reference["replicates_per_group"], f"{physics} {energy} MeV: expected 3 replicates")
        require(len({row["seed"] for row in group}) == len(group), f"{physics} {energy} MeV: duplicate group seeds")
        r80 = sample_statistics([float(row["distal_R80_mm"]) for row in group])
        edep = sample_statistics([float(row["edep_MeV_per_primary"]) for row in group])
        falloff = sample_statistics([float(row["distal_80_20_falloff_mm"]) for row in group])
        expected_r80 = float(reference["published_mean_R80_mm"][str(energy)][physics])
        expected_edep = float(reference["published_mean_edep_MeV_per_primary"][str(energy)][physics])
        require(abs(r80["mean"] - expected_r80) <= precision, f"{physics} {energy} MeV: recomputed R80 mean {r80['mean']:.9f} differs from published rounded value {expected_r80}")
        require(abs(edep["mean"] - expected_edep) <= precision, f"{physics} {energy} MeV: recomputed Edep mean {edep['mean']:.9f} differs from published rounded value {expected_edep}")
        key = f"{physics}_E{energy}MeV"
        summarized[key] = {"R80_mm": r80, "Edep_MeV_per_primary": edep, "falloff_80_20_mm": falloff}

    return {
        "status": "PASS",
        "evidence_class": "GATE/Geant4 Monte Carlo run-level summary export; not experiment or clinical dosimetry",
        "source_repository": dataset["repository"],
        "source_commit": dataset["source_commit"],
        "run_count": len(rows),
        "unique_seed_count": len(set(seeds)),
        "total_primary_histories": sum(int(row["primaries"]) for row in rows),
        "group_count": len(groups),
        "replicates_per_group": reference["replicates_per_group"],
        "student_t_95_critical_df2": T_975_DF2,
        "groups": summarized,
        "interpretation": "Run-level means and across-seed sample uncertainties have been recomputed from the 36 exported rows. The t intervals describe only between-seed sampling for n=3 and exclude systematic uncertainties. R80 is a distal profile crossing, not CSDA range.",
    }


def build_report() -> dict[str, Any]:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    hashes = verify_manifest_files(manifest)
    radiant = summarize_radiant(manifest)
    proton = summarize_proton(manifest)
    return {
        "suite": manifest["suite_id"],
        "status": "PASS",
        "evidence_class": manifest["evidence_class"],
        "warning": manifest["evidence_warning"],
        "sha256_verified_files": hashes,
        "radiantdaq_fluorescence": radiant,
        "proton_gate_physics_lists": proton,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="Optional path to write the JSON report")
    args = parser.parse_args()
    try:
        report = build_report()
    except (BenchmarkError, OSError, ValueError, KeyError, json.JSONDecodeError) as exc:
        print(json.dumps({"suite": "PhysForge external reference benchmarks", "status": "FAIL", "error": str(exc)}, indent=2))
        return 1

    payload = json.dumps(report, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(payload, encoding="utf-8")
    print(payload, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
