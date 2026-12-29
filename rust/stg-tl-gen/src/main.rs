use std::str::FromStr;

use stg_tl_gen::{SchemaProfile, validate_layer};

fn main() {
    let mut arguments = std::env::args().skip(1);
    match arguments.next().as_deref() {
        Some("profiles") => {
            for profile in SchemaProfile::ALL {
                println!("{}", profile.as_str());
            }
        }
        Some("layer") => match arguments
            .next()
            .as_deref()
            .and_then(|value| value.parse::<u32>().ok())
        {
            Some(layer) if validate_layer(layer).is_ok() => println!("{layer}"),
            _ => {
                eprintln!("invalid or unsupported schema layer");
                std::process::exit(2);
            }
        },
        Some("profile") => match arguments
            .next()
            .as_deref()
            .and_then(|value| SchemaProfile::from_str(value).ok())
        {
            Some(profile) => {
                for symbol in profile.required_symbols() {
                    println!("{symbol}");
                }
            }
            None => {
                eprintln!("unknown schema profile");
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("usage: stg-tl-gen profiles | layer N | profile NAME");
            std::process::exit(2);
        }
    }
}
