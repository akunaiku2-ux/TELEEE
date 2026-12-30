use std::str::FromStr;

use stg_tl_gen::{
    CrcPolicy, Schema, SchemaProfile, diff_schemas_with_required_symbols, generate_registry,
    parse_schema, profile_closure, validate_layer,
};

const USAGE: &str = "usage: stg-tl-gen profiles | layer N | profile NAME | validate SCHEMA... | generate-registry SCHEMA | diff OLD NEW [PROFILE [COMPANION...]] | closure PROFILE SCHEMA...";

fn load_schema(path: &str) -> Result<Schema, String> {
    let input = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    parse_schema(&input).map_err(|error| format!("{path}: {error}"))
}

fn validate_path(path: &str) -> Result<(), String> {
    let schema = load_schema(path)?;
    let report = schema
        .validate(CrcPolicy::Pinned)
        .map_err(|error| format!("{path}: {error}"))?;
    println!(
        "{path}: layer={} definitions={} crc_match={} crc_computed={} legacy_exceptions={}",
        schema
            .layer
            .map_or_else(|| "none".to_string(), |layer| layer.to_string()),
        report.definitions,
        report.crc_matches,
        report.crc_computed,
        report.legacy_exceptions.len()
    );
    for exception in report.legacy_exceptions {
        println!(
            "  pinned legacy CRC exception: {}#{} computed #{:08x} at line {}",
            exception.name, exception.id, exception.computed_id, exception.line
        );
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = arguments.first() else {
        return Err(USAGE.to_string());
    };
    let rest = &arguments[1..];
    match command.as_str() {
        "profiles" => {
            if !rest.is_empty() {
                return Err(USAGE.to_string());
            }
            for profile in SchemaProfile::ALL {
                println!("{}", profile.as_str());
            }
            Ok(())
        }
        "layer" => {
            if rest.len() != 1 {
                return Err(USAGE.to_string());
            }
            let layer = rest[0]
                .parse::<u32>()
                .map_err(|_| "invalid or unsupported schema layer".to_string())?;
            validate_layer(layer).map_err(|error| error.to_string())?;
            println!("{layer}");
            Ok(())
        }
        "profile" => {
            if rest.len() != 1 {
                return Err(USAGE.to_string());
            }
            let profile = SchemaProfile::from_str(&rest[0]).map_err(|error| error.to_string())?;
            if profile.includes_all_functions() {
                println!("function * (all pinned functions)");
            }
            for symbol in profile.required_symbols() {
                println!("function {symbol}");
            }
            for symbol in profile.required_type_roots() {
                println!("type {symbol}");
            }
            Ok(())
        }
        "validate" => {
            if rest.is_empty() {
                return Err(USAGE.to_string());
            }
            for path in rest {
                validate_path(path)?;
            }
            Ok(())
        }
        "generate-registry" => {
            if rest.len() != 1 {
                return Err(USAGE.to_string());
            }
            let schema = load_schema(&rest[0])?;
            let output = generate_registry(&schema).map_err(|error| error.to_string())?;
            print!("{output}");
            Ok(())
        }
        "closure" => {
            if rest.len() < 2 {
                return Err(USAGE.to_string());
            }
            let profile = SchemaProfile::from_str(&rest[0]).map_err(|error| error.to_string())?;
            let schemas = rest[1..]
                .iter()
                .map(|path| load_schema(path))
                .collect::<Result<Vec<_>, _>>()?;
            let schema_refs: Vec<&Schema> = schemas.iter().collect();
            let definitions =
                profile_closure(&schema_refs, profile).map_err(|error| error.to_string())?;
            for definition in definitions {
                println!(
                    "{} {}#{:08x}",
                    definition.category, definition.name, definition.id
                );
            }
            Ok(())
        }
        "diff" => {
            if rest.len() < 2 {
                return Err(USAGE.to_string());
            }
            let old = load_schema(&rest[0])?;
            let new = load_schema(&rest[1])?;
            let (required_symbols, companion_paths) = match rest.get(2) {
                None => (&[][..], &rest[2..]),
                Some(value) => {
                    let profile =
                        SchemaProfile::from_str(value).map_err(|error| error.to_string())?;
                    (profile.required_symbols(), &rest[3..])
                }
            };
            let companions = companion_paths
                .iter()
                .map(|path| load_schema(path))
                .collect::<Result<Vec<_>, _>>()?;
            let companion_refs: Vec<&Schema> = companions.iter().collect();
            let diff =
                diff_schemas_with_required_symbols(&old, &new, required_symbols, &companion_refs)
                    .map_err(|error| error.to_string())?;
            print!("{}", diff.render());
            Ok(())
        }
        _ => Err(USAGE.to_string()),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("stg-tl-gen: {error}");
        std::process::exit(2);
    }
}
