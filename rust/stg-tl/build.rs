use std::error::Error;
use std::path::PathBuf;

use stg_tl_gen::{SchemaProfile, generate_constructor_metadata, parse_schema};

const PRIMITIVE_CONSTRUCTORS: &[&str] = &[
    "boolFalse",
    "boolTrue",
    "true",
    "null",
    "int",
    "long",
    "double",
    "string",
    "bytes",
    "int128",
    "int256",
    "vector",
    "msgs_ack",
    "rpc_error",
    "future_salt",
    "future_salts",
    // Keep the MTProto namespace examples available in every profile. Their
    // bare vector elements and boxed IpPort elements exercise different wire
    // rules and must not disappear in a no-profile build.
    "ipPort",
    "ipPortSecret",
    "accessPointRule",
    "help.configSimple",
    "tlsClientHello",
    "tlsBlockString",
    "tlsBlockRandom",
    "tlsBlockZero",
    "tlsBlockDomain",
    "tlsBlockGrease",
    "tlsBlockPublicKey",
    "tlsBlockScope",
    "tlsBlockPermutation",
    "tlsBlockM",
    "tlsBlockE",
    "tlsBlockPadding",
];

fn run() -> Result<(), Box<dyn Error>> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let api_path = manifest.join("../../schemas/api.tl");
    let mtproto_path = manifest.join("../../schemas/mtproto.tl");
    println!("cargo:rerun-if-changed={}", api_path.display());
    println!("cargo:rerun-if-changed={}", mtproto_path.display());

    let api = parse_schema(&std::fs::read_to_string(&api_path)?)?;
    let mtproto = parse_schema(&std::fs::read_to_string(&mtproto_path)?)?;
    if api.layer != Some(stg_tl_gen::PINNED_SCHEMA_LAYER) {
        return Err("api.tl must declare the pinned TL layer".into());
    }
    let schemas = [&api, &mtproto];
    let mut profiles = Vec::new();
    for (feature, profile) in [
        ("CARGO_FEATURE_BOT_WORKER", SchemaProfile::BotWorker),
        ("CARGO_FEATURE_DRIVE_ONLY", SchemaProfile::DriveOnly),
        ("CARGO_FEATURE_CHAT_FULL", SchemaProfile::ChatFull),
    ] {
        if std::env::var_os(feature).is_some() {
            profiles.push(profile);
        }
    }

    let output = generate_constructor_metadata(&schemas, &profiles, PRIMITIVE_CONSTRUCTORS)?;
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out_dir.join("tl_constructors.rs"), output.as_bytes())?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    run()
}
