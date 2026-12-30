#!/usr/bin/env python3
"""Non-compiling G0 contract/configuration audit for the core CI batch."""

from pathlib import Path
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[2]


def fail(errors: list[str], message: str) -> None:
    errors.append(message)


def main() -> int:
    errors: list[str] = []

    workspace = tomllib.loads((ROOT / "rust/Cargo.toml").read_text())
    members = workspace["workspace"]["members"]
    if len(members) != 19:
        fail(errors, f"expected 19 workspace members, found {len(members)}")
    for member in members:
        if not (ROOT / "rust" / member / "Cargo.toml").is_file():
            fail(errors, f"missing manifest for workspace member {member}")

    workflow_dir = ROOT / ".github/workflows"
    workflows = sorted(path.name for path in workflow_dir.glob("*.yml"))
    expected_workflows = ["ci-android-ffi.yml", "ci-core.yml", "ci-testdc-manual.yml"]
    if workflows != expected_workflows:
        fail(errors, f"expected exactly {expected_workflows}, found {workflows}")
    for name in workflows:
        text = (workflow_dir / name).read_text()
        if "timeout-minutes:" not in text:
            fail(errors, f"{name} has no job timeout")

    contract_path = ROOT / "docs/contracts/core-api-spec.md"
    contract = contract_path.read_text()
    catalog = contract.split("## 4. Katalog operasi masa depan BAB 32", 1)
    if len(catalog) != 2:
        fail(errors, "BAB 32 catalog section is missing")
        catalog_text = ""
    else:
        catalog_text = catalog[1].split("## 5.", 1)[0]
    rows = [
        line
        for line in catalog_text.splitlines()
        if line.startswith("| `") and "->" in line
    ]
    if not rows:
        fail(errors, "BAB 32 catalog has no operation rows")
    for row in rows:
        if "NI-" not in row:
            fail(errors, f"future operation lacks NI target: {row}")
    required_operations = [
        "start_phone_login",
        "verify_login_code",
        "resend_login_code",
        "submit_login_password",
        "start_qr_login",
        "inject_master_key",
        "list_dialogs",
        "list_jobs",
    ]
    for operation in required_operations:
        if f"`{operation}(" not in catalog_text:
            fail(errors, f"required target operation is missing: {operation}")
    if "`send_login_code(" in catalog_text:
        fail(errors, "ambiguous send_login_code remains; use verify_login_code")

    core_source = (ROOT / "rust/stg-core/src/lib.rs").read_text()
    ffi_source = (ROOT / "rust/stg-ffi/src/lib.rs").read_text()
    for source_name, source in (("stg-core", core_source), ("stg-ffi", ffi_source)):
        if "operation" not in source or "target_wave" not in source:
            fail(errors, f"{source_name} lost NotImplemented operation/target_wave")
    if "targetWave" not in (ROOT / ".github/workflows/ci-android-ffi.yml").read_text():
        fail(errors, "Android CI does not check Kotlin targetWave")

    android = (ROOT / ".github/workflows/ci-android-ffi.yml").read_text()
    for required in (
        "-Wl,-z,max-page-size=16384",
        "-Wl,-z,common-page-size=16384",
        "GNU_RELRO",
        "sha256sum -c SHA256SUMS",
    ):
        if required not in android:
            fail(errors, f"Android CI is missing {required}")

    handoff = ROOT / "docs/contracts/ui-handoff-map.md"
    research = ROOT / "docs/g0-research-matrix.md"
    if not handoff.is_file() or "targetWave" not in handoff.read_text():
        fail(errors, "UI handoff map or targetWave mapping is missing")
    if not research.is_file() or "belum diketahui" not in research.read_text():
        fail(errors, "BAB 29 research matrix or unknown fallback is missing")

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print(
        f"G0 contract audit OK: {len(members)} crates, {len(workflows)} workflows, "
        f"{len(rows)} BAB 32 rows, auth/master-key/handoff/Android gates present"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
