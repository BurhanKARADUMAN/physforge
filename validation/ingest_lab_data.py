#!/usr/bin/env python3
"""
PhysForge Level 5 Experimental Data Ingestion Helper.
Converts a real oscilloscope / STM32 UART / optical CSV capture into a
LF-normalized, SHA-256-verified Level 5 dataset package under validation/reference-data/.
Copyright 2026 Burhan Karaduman (Apache-2.0).
"""
import argparse
import datetime
import json
import sys
from pathlib import Path

ROOT = Path(__file__).parent
sys.path.insert(0, str(ROOT))
import run_level5_validation as l5


def default_observables(module: str, measured: dict, rel_tol: float):
    units = {
        "baseline_rms_mv": "mV",
        "peak_voltage_mv": "mV",
        "integrated_charge_pc": "pC",
        "rise_time_10_90_ns": "ns",
        "ch1_ac_rms_v": "V",
        "ch1_vpp_v": "V",
        "ch1_peak_freq_hz": "Hz",
        "xcorr_lag_ms": "ms",
        "xcorr_peak_r": "1",
        "mean_reading": "unit",
        "type_a_drift_free_sigma": "unit",
    }
    out = {}
    for k, v in measured.items():
        tol = max(abs(v) * rel_tol, 1e-4)
        out[k] = {
            "target": round(float(v), 6),
            "tolerance": round(float(tol), 6),
            "unit": units.get(k, ""),
        }
    return out


def main():
    p = argparse.ArgumentParser(description="Package a real lab CSV capture for Level 5 validation")
    p.add_argument("--module", required=True, choices=["signal-chain", "daq-dsp", "optical-reader"])
    p.add_argument("--csv", required=True, help="Path to source CSV file")
    p.add_argument("--id", required=True, help="Unique dataset_id (e.g. odtu_pmt_run01)")
    p.add_argument("--fs", type=float, required=True, help="Hardware sampling rate in Hz")
    p.add_argument("--model", default="Laboratory Bench Instrument", help="Instrument model name")
    p.add_argument("--rf", type=float, default=1000.0, help="TIA feedback resistance in Ohm (signal-chain)")
    p.add_argument("--operator", default="Burhan Karaduman")
    p.add_argument("--institution", default="Department of Physics, Middle East Technical University (ODTU)")
    p.add_argument("--notes", default="Benchtop experimental capture")
    p.add_argument("--rel-tol", type=float, default=0.05, help="Default relative tolerance (e.g. 0.05 = 5%%)")
    args = p.parse_args()

    src = Path(args.csv)
    if not src.is_file():
        raise SystemExit(f"Source CSV not found: {src}")

    dest_dir = ROOT / "reference-data" / args.id
    dest_dir.mkdir(parents=True, exist_ok=True)
    dest_csv = dest_dir / f"{args.id}.csv"

    # Normalize to LF so SHA-256 matches on Windows and Linux CI
    lf_text = src.read_text(encoding="utf-8").replace("\r\n", "\n")
    dest_csv.write_text(lf_text, encoding="utf-8", newline="\n")
    digest = l5.sha256_file(dest_csv)

    cols = l5.load_csv_columns(dest_csv)
    instrument = {
        "model": args.model,
        "sample_rate_hz": args.fs,
        "calibration_units": "SI",
    }
    if args.module == "signal-chain":
        instrument["tia_feedback_ohm"] = args.rf
        measured = l5.analyze_signal_chain(cols, instrument)
    elif args.module == "daq-dsp":
        measured = l5.analyze_daq_dsp(cols, instrument)
    else:
        measured = l5.analyze_optical_series(cols, instrument)

    manifest = {
        "dataset_id": args.id,
        "module": args.module,
        "status": "experimental",
        "data_file": dest_csv.name,
        "sha256": digest,
        "provenance": {
            "operator": args.operator,
            "institution": args.institution,
            "acquired_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "license": "Apache-2.0",
            "notes": args.notes,
        },
        "instrument": instrument,
        "expected_observables": default_observables(args.module, measured, args.rel_tol),
    }

    manifest_path = dest_dir / f"{args.id}.manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n")

    print(f"Created dataset package: {manifest_path}")
    print(f"SHA-256 (LF): {digest}")
    print("Measured observables (review/tighten targets against independent calibration):")
    print(json.dumps(measured, indent=2))
    print("Next step: py validation/run_level5_validation.py --validate-templates")


if __name__ == "__main__":
    main()
