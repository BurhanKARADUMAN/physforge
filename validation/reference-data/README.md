# Level 5 Experimental Validation Reference Data

Copyright 2026 Burhan Karaduman (Apache-2.0)

This directory stores real benchtop laboratory measurements used to validate PhysForge against physical hardware (Level 5 V&V).

## Strict Scientific Honesty Rule
- Files inside `templates/` have `"status": "template"` and serve **only** as format smoke tests. They do **not** mark Level 5 as verified.
- Level 5 becomes `"verified"` in `validation/reports/level5_experimental_report.json` **only** when at least one real laboratory dataset with `"status": "experimental"` is placed under `validation/reference-data/<dataset-name>/` and passes all provenance, SHA-256, and physical observable checks.

## How to Add a Real Laboratory Measurement
1. Export your measurement as CSV:
   - **Module 5 (Oscilloscope PMT/SiPM pulse):** columns `time_s,voltage_v`
   - **Module 3 (STM32/Arduino UART DAQ):** columns `ch1_v,ch2_v` (matching `docs/WEBSERIAL_PROTOCOL.md`)
   - **Module 1 (Optical reader time series):** columns `time_s,reading`
2. Compute the dataset SHA-256 checksum:

       py validation/run_level5_validation.py --compute-sha256 validation/reference-data/my_run/data.csv

3. Copy a manifest from `templates/`, set `"status": "experimental"`, fill in instrument metadata, calibration units, and SHA-256.
4. Run the validator:

       py validation/run_level5_validation.py --validate-templates