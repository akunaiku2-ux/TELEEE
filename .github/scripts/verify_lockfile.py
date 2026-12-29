#!/usr/bin/env python3
"""Static supply-chain checks for the pinned Cargo graph.

This script does not compile Rust. It inspects Cargo.lock and `cargo metadata`
so feature unification cannot hide a forbidden TLS or SQLCipher backend.
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path


REQUIRED = {
    "rusqlite": "0.43.0",
    "surrealkv": "1.4.0",
    "ml-kem": "0.3.8",
    "ml-dsa": "0.1.3",
    "rustls": "0.23.47",
    "librqbit-utp": "0.7.0",
    "webpki-roots": "1.0.12",
    "uniffi": "0.32.2",
    "reqwest": "0.12.24",
    "librqbit": "9.0.0-rc.0",
    "tokio": "1.53.5",
    "leaky-bucket": "1.1.2",
    "quick-xml": "0.41.0",
}
RQBIT_REV = "4e5f94cbcf1d57ec500885c77cf1e24d70232d89"
UTP_REV = "f119a999657d66fe2c2322613428241ce8a69f23"
FORBIDDEN = {
    "openssl",
    "openssl-sys",
    "native-tls",
    "rustls-platform-verifier",
    "crypto-hash",
    "gotd",
    "tdlib",
    "tdlib-rs",
    "tdlight",
    "ferogram",
    "grammers-client",
    "grammers-session",
    "grammers-tl-types",
    "surrealdb",
    "surrealdb-core",
}


def fail(message: str) -> None:
    raise SystemExit(message)


def main() -> None:
    if len(sys.argv) != 3:
        fail("usage: verify_lockfile.py CARGO_LOCK CARGO_MANIFEST")
    lock_path = Path(sys.argv[1])
    manifest_path = Path(sys.argv[2])
    if not lock_path.is_file() or lock_path.stat().st_size == 0:
        fail(f"Cargo.lock is missing or empty: {lock_path}")
    try:
        import tomllib

        with lock_path.open("rb") as handle:
            lock = tomllib.load(handle)
    except (OSError, ValueError) as error:
        fail(f"cannot parse {lock_path}: {error}")

    packages = lock.get("package", [])
    by_name: dict[str, list[dict]] = {}
    for package in packages:
        by_name.setdefault(package.get("name", ""), []).append(package)
    for name, wanted in REQUIRED.items():
        versions = [item.get("version") for item in by_name.get(name, [])]
        if wanted not in versions:
            fail(f"{name} {wanted} is missing from Cargo.lock; found {versions}")
        print(f"required {name}={wanted}")

    # SurrealKV's reviewed local patch removes BSL-1.0 xxhash-rust in favor of
    # MIT twox-hash. Do not silently fall back to the registry implementation.
    for name in ("surrealkv", "surrealkv-compat-rocksdb"):
        for item in by_name.get(name, []):
            if str(item.get("source", "")).startswith("registry+"):
                fail(f"{name} must use the reviewed vendored patch, not the registry")
    if "xxhash-rust" in by_name:
        fail("xxhash-rust is forbidden after the SurrealKV twox-hash patch")
    twox_versions = [item.get("version") for item in by_name.get("twox-hash", [])]
    if twox_versions != ["2.1.5"]:
        fail(f"twox-hash must resolve only to 2.1.5; found {twox_versions}")
    print("required vendored SurrealKV with twox-hash 2.1.5; xxhash-rust absent")

    # These pins are security/MSRV constraints, not merely presence checks. A
    # second vulnerable or MSRV-incompatible version must not hide in the graph.
    exact_pins = {
        "reqwest": "0.12.24",
        "tokio": "1.53.5",
        "leaky-bucket": "1.1.2",
        "quick-xml": "0.41.0",
    }
    for name, wanted in exact_pins.items():
        versions = [item.get("version") for item in by_name.get(name, [])]
        if versions != [wanted]:
            fail(f"{name} must resolve only to {wanted}; found {versions}")

    # The upstream uTP requirement is ^0.5.2, so Cargo may select a later
    # compatible patch release (the current graph selects 0.5.3). Enforce the
    # advisory floor rather than incorrectly requiring exactly 0.5.2.
    ringbuf_versions = [item.get("version", "") for item in by_name.get("ringbuf", [])]
    try:
        ringbuf_numbers = [
            tuple(int(part) for part in version.split(".")[:3])
            for version in ringbuf_versions
        ]
    except ValueError:
        fail(f"cannot parse ringbuf versions: {ringbuf_versions}")
    if not ringbuf_numbers or any(number < (0, 5, 2) for number in ringbuf_numbers):
        fail(f"ringbuf must resolve only to versions >=0.5.2; found {ringbuf_versions}")
    print(f"required ringbuf >=0.5.2; found {ringbuf_versions}")

    for name in sorted(by_name):
        if name in FORBIDDEN or name.startswith("pqcrypto-"):
            fail(f"forbidden dependency in graph: {name}")
    rqbit = by_name.get("librqbit", [])
    if not any(RQBIT_REV in str(item.get("source", "")) for item in rqbit):
        fail(f"librqbit is not pinned to {RQBIT_REV}")
    utp = by_name.get("librqbit-utp", [])
    if not any(UTP_REV in str(item.get("source", "")) for item in utp):
        fail(f"librqbit-utp is not pinned to patched revision {UTP_REV}")

    # Ask Cargo for the resolved feature graph, not just direct manifest features.
    command = [
        "cargo",
        "metadata",
        "--format-version",
        "1",
        "--locked",
        "--offline",
        "--all-features",
        "--manifest-path",
        str(manifest_path),
    ]
    try:
        result = subprocess.run(command, check=True, capture_output=True, text=True)
        metadata = json.loads(result.stdout)
    except (subprocess.CalledProcessError, json.JSONDecodeError, OSError) as error:
        detail = getattr(error, "stderr", "") or str(error)
        fail(f"cannot inspect resolved Cargo metadata: {detail}")

    package_by_id = {
        item["id"]: (item.get("name", ""), item.get("version", ""))
        for item in metadata.get("packages", [])
    }
    nodes = metadata.get("resolve", {}).get("nodes", [])
    features_by_name: dict[str, list[set[str]]] = {}
    for node in nodes:
        identity = package_by_id.get(node.get("id", ""))
        if identity is None:
            continue
        name, _version = identity
        features_by_name.setdefault(name, []).append(set(node.get("features", [])))

    def features(name: str) -> list[set[str]]:
        return features_by_name.get(name, [])

    rustls_features = features("rustls")
    if not rustls_features:
        fail("rustls has no resolved feature node")
    for node_features in rustls_features:
        forbidden_features = {
            "aws_lc_rs",
            "aws-lc-rs",
            "fips",
            "prefer-post-quantum",
        }.intersection(node_features)
        if forbidden_features:
            fail(f"rustls must not enable AWS-LC/FIPS provider: {sorted(forbidden_features)}")
    if not any("ring" in node_features for node_features in rustls_features):
        fail("rustls ring provider is not enabled in the resolved graph")

    reqwest_features = features("reqwest")
    if not reqwest_features:
        fail("reqwest has no resolved feature node")
    for node_features in reqwest_features:
        forbidden_features = {
            "default-tls",
            "native-tls",
            "rustls-tls-native-roots",
            "rustls-tls-native-roots-no-provider",
        }.intersection(node_features)
        if forbidden_features:
            fail(f"reqwest must not enable ambient/native TLS: {sorted(forbidden_features)}")
        if "rustls-tls-webpki-roots" not in node_features:
            fail("reqwest rustls-tls-webpki-roots is not enabled")

    rusqlite_features = features("rusqlite")
    if not rusqlite_features:
        fail("rusqlite has no resolved feature node")
    for node_features in rusqlite_features:
        if "bundled" not in node_features:
            fail("rusqlite bundled SQLite is not enabled")
        if any("sqlcipher" in feature or "openssl" in feature for feature in node_features):
            fail(f"rusqlite SQLCipher/OpenSSL feature detected: {sorted(node_features)}")

    for node_features in features("surrealkv"):
        if "encryption" in node_features:
            fail("surrealkv optional encryption feature must remain disabled in G0")

    print(
        f"OK: {len(packages)} locked packages; resolved TLS, SQLite, and rqbit policies hold"
    )


if __name__ == "__main__":
    main()
