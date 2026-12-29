//! Offline CI validator for all declarative `/data` RON files.

use gf_data::GameData;
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let mut data_dir = PathBuf::from("data");

    while let Some(arg) = args.next() {
        if arg == "--data-dir" {
            let Some(val) = args.next() else {
                eprintln!("schema-check FAILED: missing path after --data-dir");
                return ExitCode::FAILURE;
            };
            data_dir = PathBuf::from(val);
        }
    }

    match GameData::load_and_validate(&data_dir) {
        Ok(data) => {
            println!(
                "schema-check OK: {} laws, {} factions, {} lineages, {} npcs, {} classes, {} items, {} recipes, {} regions, {} kiln_tiers validated.",
                data.laws.len(),
                data.factions.len(),
                data.lineages.len(),
                data.npcs.len(),
                data.classes.len(),
                data.items.len(),
                data.recipes.len(),
                data.regions.len(),
                data.kiln_tiers.len(),
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("schema-check FAILED: {err}");
            ExitCode::FAILURE
        }
    }
}
