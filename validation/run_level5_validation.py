#!/usr/bin/env python3
"""
PhysForge Level 5 Experimental Validation Harness.
Validates real benchtop hardware datasets (and format templates) with SHA-256
provenance verification, schema checks, and quantitative physical observable checks.
Zero external dependencies (Python 3 standard library only).
Copyright 2026 Burhan Karaduman (Apache-2.0).
"""
import argparse
import csv
import hashlib
import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).parent
REF_DIR = ROOT / "reference-data"
REPORT_PATH = ROOT / "reports" / "level5_experimental_report.json"

REQUIRED_TOP_KEYS = [
    "dataset_id",
    "module",
    "status",
    "data_file",
    "sha256",
    "provenance",
    "instrument",
    "expected_observables",
]
REQUIRED_PROV_KEYS = ["operator", "institution", "acquired_utc", "license"]
ALLOWED_MODULES = {
    "signal-chain",
    "daq-dsp",
    "optical-reader",
    "reconstruction",
    "uncertainty-graph",
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def load_csv_columns(path: Path):
    with path.open("r", encoding="utf-8", newline="") as f:
        lines = [ln for ln in f if ln.strip() and not ln.lstrip().startswith("#")]
    reader = csv.DictReader(lines)
    cols = {name.strip(): [] for name in (reader.fieldnames or [])}
    for row in reader:
        for k, v in row.items():
            if k is None:
                continue
            cols[k.strip()].append(float(v))
    return cols


def analyze_signal_chain(cols, instrument):
    ts = cols["time_s"]
    vs = cols["voltage_v"]
    n = len(vs)
    if n < 20:
        raise ValueError("signal-chain trace requires at least 20 samples")

    rf = float(instrument.get("tia_feedback_ohm", 1000.0))
    dt = (ts[-1] - ts[0]) / (n - 1) if len(ts) > 1 else (1.0 / float(instrument["sample_rate_hz"]))

    n_base = max(10, n // 5)
    base_slice = vs[:n_base]
    base_mean = sum(base_slice) / len(base_slice)
    base_rms = math.sqrt(sum((v - base_mean) ** 2 for v in base_slice) / len(base_slice))

    corr = [v - base_mean for v in vs]
    peak_idx = max(range(n), key=lambda i: corr[i])
    peak_v = corr[peak_idx]
    charge_c = (sum(corr) * dt) / rf

    t10 = None
    t90 = None
    v10 = 0.1 * peak_v
    v90 = 0.9 * peak_v
    for i in range(1, peak_idx + 1):
        if t10 is None and corr[i - 1] < v10 <= corr[i]:
            frac = (v10 - corr[i - 1]) / max(corr[i] - corr[i - 1], 1e-18)
            t10 = ts[i - 1] + frac * (ts[i] - ts[i - 1])
        if t90 is None and corr[i - 1] < v90 <= corr[i]:
            frac = (v90 - corr[i - 1]) / max(corr[i] - corr[i - 1], 1e-18)
            t90 = ts[i - 1] + frac * (ts[i] - ts[i - 1])
            break
    rise_time_ns = ((t90 - t10) * 1e9) if (t10 is not None and t90 is not None) else 0.0

    return {
        "baseline_rms_mv": base_rms * 1e3,
        "peak_voltage_mv": peak_v * 1e3,
        "integrated_charge_pc": charge_c * 1e12,
        "rise_time_10_90_ns": rise_time_ns,
    }


def analyze_daq_dsp(cols, instrument):
    ch1 = cols["ch1_v"]
    ch2 = cols.get("ch2_v", ch1)
    fs = float(instrument["sample_rate_hz"])
    n = len(ch1)
    if n < 16:
        raise ValueError("daq-dsp capture requires at least 16 samples")

    mean1 = sum(ch1) / n
    c1 = [x - mean1 for x in ch1]
    mean2 = sum(ch2) / len(ch2)
    c2 = [x - mean2 for x in ch2[:n]]

    ac_rms = math.sqrt(sum(x * x for x in c1) / n)
    vpp = max(c1) - min(c1)

    w = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / n)) for i in range(n)]
    w_sum = sum(w)
    sig_w = [c1[i] * w[i] for i in range(n)]
    half = n // 2
    best_k = 1
    best_mag = -1.0
    for k in range(1, half + 1):
        re = 0.0
        im = 0.0
        ang_step = -2.0 * math.pi * k / n
        for i in range(n):
            a = ang_step * i
            re += sig_w[i] * math.cos(a)
            im += sig_w[i] * math.sin(a)
        mag = (2.0 if k < half else 1.0) * math.hypot(re, im) / w_sum
        if mag > best_mag:
            best_mag = mag
            best_k = k
    peak_freq_hz = best_k * fs / n

    norm1 = math.sqrt(sum(x * x for x in c1))
    norm2 = math.sqrt(sum(x * x for x in c2))
    denom = max(norm1 * norm2, 1e-18)
    max_lag = min(max(8, n // 16), 40)
    best_lag = 0
    best_r = -2.0
    for lag in range(-max_lag, max_lag + 1):
        dot = 0.0
        for i in range(n):
            j = i + lag
            if 0 <= j < n:
                dot += c1[i] * c2[j]
        r = dot / denom
        if r > best_r:
            best_r = r
            best_lag = lag

    return {
        "ch1_ac_rms_v": ac_rms,
        "ch1_vpp_v": vpp,
        "ch1_peak_freq_hz": peak_freq_hz,
        "xcorr_lag_ms": (best_lag / fs) * 1e3,
        "xcorr_peak_r": best_r,
    }


def analyze_optical_series(cols, _instrument):
    vals = cols["reading"]
    if len(vals) < 3:
        raise ValueError("optical-reader series requires at least 3 samples")
    mean_v = sum(vals) / len(vals)
    diffs = [vals[i + 1] - vals[i] for i in range(len(vals) - 1)]
    mean_d = sum(diffs) / len(diffs)
    var_d = sum((d - mean_d) ** 2 for d in diffs) / max(1, len(diffs) - 1)
    type_a_drift_free = math.sqrt(var_d / 2.0)
    return {
        "mean_reading": mean_v,
        "type_a_drift_free_sigma": type_a_drift_free,
    }


def validate_manifest(manifest_path: Path):
    errors = []
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))

    for key in REQUIRED_TOP_KEYS:
        if key not in manifest:
            errors.append(f"Missing required manifest field: {key}")

    prov = manifest.get("provenance", {})
    for key in REQUIRED_PROV_KEYS:
        if not prov.get(key):
            errors.append(f"Missing required provenance field: {key}")

    module = manifest.get("module")
    if module not in ALLOWED_MODULES:
        errors.append(f"Unsupported module: {module}")

    status = manifest.get("status")
    if status not in ("experimental", "template"):
        errors.append(f"Invalid status '{status}' (expected 'experimental' or 'template')")

    data_path = manifest_path.parent / manifest.get("data_file", "")
    if not data_path.is_file():
        errors.append(f"Data file not found: {data_path}")
        return {
            "dataset_id": manifest.get("dataset_id", manifest_path.name),
            "module": module,
            "status": status,
            "passed": False,
            "errors": errors,
            "observables": {},
        }

    actual_hash = sha256_file(data_path)
    if actual_hash != manifest.get("sha256"):
        errors.append(f"SHA-256 mismatch: expected {manifest.get('sha256')}, got {actual_hash}")

    cols = load_csv_columns(data_path)
    inst = manifest.get("instrument", {})
    if module == "signal-chain":
        measured = analyze_signal_chain(cols, inst)
    elif module == "daq-dsp":
        measured = analyze_daq_dsp(cols, inst)
    elif module == "optical-reader":
        measured = analyze_optical_series(cols, inst)
    else:
        measured = {}

    obs_report = {}
    for name, spec in manifest.get("expected_observables", {}).items():
        if name not in measured:
            errors.append(f"Expected observable '{name}' not produced by analyzer for '{module}'")
            continue
        target = float(spec["target"])
        tol = float(spec["tolerance"])
        val = float(measured[name])
        diff = abs(val - target)
        ok = diff <= tol
        obs_report[name] = {
            "measured": round(val, 6),
            "target": target,
            "tolerance": tol,
            "abs_error": round(diff, 6),
            "unit": spec.get("unit", ""),
            "passed": ok,
        }
        if not ok:
            errors.append(
                f"Observable '{name}' out of tolerance: measured={val:.6g}, target={target:.6g} +/- {tol:.6g}"
            )

    return {
        "dataset_id": manifest["dataset_id"],
        "manifest": str(manifest_path.relative_to(ROOT.parent)).replace("\\", "/"),
        "module": module,
        "status": status,
        "sha256_verified": actual_hash == manifest.get("sha256"),
        "passed": len(errors) == 0,
        "errors": errors,
        "observables": obs_report,
    }


def main():
    parser = argparse.ArgumentParser(description="PhysForge Level 5 Experimental Validation Harness")
    parser.add_argument("--validate-templates", action="store_true", help="Run schema & analyzer smoke checks on templates")
    parser.add_argument("--compute-sha256", type=str, help="Print SHA-256 checksum for a dataset CSV file and exit")
    args = parser.parse_args()

    if args.compute_sha256:
        print(sha256_file(Path(args.compute_sha256)))
        return

    all_manifests = sorted(REF_DIR.rglob("*.manifest.json"))
    exp_results = []
    tpl_results = []

    for mpath in all_manifests:
        is_template_dir = "templates" in mpath.parts
        if is_template_dir and not args.validate_templates:
            continue
        res = validate_manifest(mpath)
        if res["status"] == "experimental" and not is_template_dir:
            exp_results.append(res)
        else:
            tpl_results.append(res)

    exp_passed = all(r["passed"] for r in exp_results) and len(exp_results) > 0
    tpl_passed = all(r["passed"] for r in tpl_results)

    report = {
        "suite": "PhysForge Level 5 Experimental Validation Harness",
        "level5_verified": exp_passed,
        "level5_status": (
            "verified"
            if exp_passed
            else ("pending_real_hardware_data" if len(exp_results) == 0 else "failed")
        ),
        "experimental_datasets_count": len(exp_results),
        "experimental_passed_count": sum(1 for r in exp_results if r["passed"]),
        "template_checks_passed": tpl_passed,
        "experimental_results": exp_results,
        "template_results": tpl_results,
    }

    REPORT_PATH.parent.mkdir(parents=True, exist_ok=True)
    REPORT_PATH.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))

    has_failure = any(not r["passed"] for r in exp_results) or any(not r["passed"] for r in tpl_results)
    sys.exit(1 if has_failure else 0)


if __name__ == "__main__":
    main()