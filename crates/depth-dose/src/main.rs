use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use phys_depth_dose::run_reference_suite;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() != 4 {
        eprintln!(
            "Usage: proton-profile-benchmark <profile-data-dir> <quantitative-metrics.csv> <output.json>"
        );
        return ExitCode::from(2);
    }

    let data_dir = Path::new(&args[1]);
    let reference_csv = Path::new(&args[2]);
    let output = Path::new(&args[3]);

    match run_reference_suite(data_dir, reference_csv) {
        Ok(report) => {
            if let Some(parent) = output.parent() {
                if let Err(error) = fs::create_dir_all(parent) {
                    eprintln!("Could not create report directory: {error}");
                    return ExitCode::FAILURE;
                }
            }
            if let Err(error) = fs::write(output, &report) {
                eprintln!("Could not write {}: {error}", output.display());
                return ExitCode::FAILURE;
            }
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("PROTON PROFILE BENCHMARK FAILED: {error}");
            ExitCode::FAILURE
        }
    }
}
