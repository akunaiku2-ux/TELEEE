#!/usr/bin/env python3
"""Static AGENT-UI gates (BAB 16.1). Stdlib only; runs before Gradle in CI.

Usage:
  check_gates.py <app-android-root> [--self-test] [--merged-manifest PATH]

Fails on: empty onClick lambdas, TODO/FIXME markers, "coming soon" copy,
WebView/Material 2 usage, global cleartext, hardcoded Text literals in
release sources, PreviewSovereignGateway leaking out of the debug source
set, EN/ID string key or placeholder drift, and R.* references with no
matching string resource.

Run budget: this gate executes inside the single consolidated CI batch
per wave (BAB 3) — never as a per-edit trigger.
"""

from __future__ import annotations

import re
import sys
import tempfile
from pathlib import Path

EMPTY_CLICK = re.compile(r"onClick\s*=\s*\{\s*\}")
TODO_MARKER = re.compile(r"\bTODO\s*\(|\bTODO:|\bFIXME\b")
COMING_SOON = ("Segera hadir", "Coming soon")
HARDCODED_TEXT = re.compile(r'\bText\(\s*(text\s*=\s*)?"')
MATERIAL2_IMPORT = re.compile(r"import\s+androidx\.compose\.material\.(?!3\b|icons\b)[\w.]*")
STRING_REF = re.compile(r"R\.string\.([A-Za-z0-9_]+)")
PLURAL_REF = re.compile(r"R\.plurals\.([A-Za-z0-9_]+)")
PLACEHOLDER = re.compile(r"%(\d+)\$")
LEGACY_AUTH_CALL = re.compile(
    r"\b(?:requestLoginCode|submitTwoFactorPassword|requestQrToken)\s*\("
)
NULL_TARGET_WAVE = re.compile(r"targetWave\s*=\s*null")
NULLABLE_TARGET_WAVE = re.compile(r"targetWave\s*:\s*String\?")

ALLOWED_PERMISSIONS = {
    "android.permission.INTERNET",
    "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.READ_MEDIA_IMAGES",
    "android.permission.READ_MEDIA_VIDEO",
    "android.permission.READ_MEDIA_VISUAL_USER_SELECTED",
    "android.permission.READ_EXTERNAL_STORAGE",
    "android.permission.WRITE_EXTERNAL_STORAGE",
    "android.permission.MANAGE_EXTERNAL_STORAGE",
    "android.permission.RECORD_AUDIO",
    "android.permission.CAMERA",
    "android.permission.USE_BIOMETRIC",
    "android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK",
    "android.permission.FOREGROUND_SERVICE_MEDIA_PROCESSING",
    "android.permission.WAKE_LOCK",
    "android.permission.ACCESS_WIFI_STATE",
    "android.permission.CHANGE_WIFI_MULTICAST_STATE",
    "android.permission.RECEIVE_BOOT_COMPLETED",
    "android.permission.USE_FULL_SCREEN_INTENT",
    "android.permission.VIBRATE",
    "android.permission.ACCESS_LOCAL_NETWORK",
    "android.permission.USE_LOOPBACK_INTERFACE",
    "android.permission.RUN_USER_INITIATED_JOBS",
    "android.permission.SCHEDULE_EXACT_ALARM",
}


def parse_strings(path: Path) -> dict[str, str]:
    text = path.read_text(encoding="utf-8")
    entries: dict[str, str] = {}
    for match in re.finditer(r'<string name="([^"]+)">(.*?)</string>', text, re.S):
        entries[match.group(1)] = match.group(2)
    for match in re.finditer(r'<plurals name="([^"]+)">(.*?)</plurals>', text, re.S):
        entries["plurals:" + match.group(1)] = match.group(2)
    return entries


def placeholders(value: str) -> list[str]:
    return PLACEHOLDER.findall(value)


def scan_sources(root: Path) -> list[str]:
    violations: list[str] = []
    app_dir = root / "app" / "src"
    kt_files = sorted(app_dir.rglob("*.kt")) if app_dir.exists() else []
    string_refs: set[str] = set()
    plural_refs: set[str] = set()

    for kt in kt_files:
        rel = kt.relative_to(app_dir).as_posix()
        # CI-generated UniFFI bindings are copied into src/main/java/uniffi
        # from libstg_ffi.so and regenerated every run (the committed tree
        # never carries them). Handwritten-source rules (TODO markers,
        # hardcoded copy, ...) do not apply to machine-generated code; every
        # handwritten file remains fully scanned.
        if rel.startswith("main/java/uniffi/"):
            continue
        is_debug_only = rel.startswith("debug/")
        # UniFFI output is generated and verified by ci-android-apk; it is not
        # hand-written UI and must not trigger source-style rules.
        if rel.startswith("main/java/uniffi/"):
            continue
        source = kt.read_text(encoding="utf-8")
        if EMPTY_CLICK.search(source):
            violations.append(f"{rel}: empty onClick lambda")
        if TODO_MARKER.search(source):
            violations.append(f"{rel}: TODO/FIXME marker present")
        for phrase in COMING_SOON:
            if phrase in source:
                violations.append(f"{rel}: placeholder copy '{phrase}'")
        if "WebView" in source or "android.webkit" in source:
            violations.append(f"{rel}: WebView usage")
        if MATERIAL2_IMPORT.search(source):
            violations.append(f"{rel}: Material 2 import")
        if not is_debug_only and HARDCODED_TEXT.search(source):
            violations.append(f"{rel}: hardcoded Text literal")
        if not is_debug_only and "PreviewSovereignGateway" in source:
            violations.append(f"{rel}: PreviewSovereignGateway outside debug source set")
        if LEGACY_AUTH_CALL.search(source):
            violations.append(f"{rel}: legacy phone/code/2FA/QR auth API")
        if NULL_TARGET_WAVE.search(source) or NULLABLE_TARGET_WAVE.search(source):
            violations.append(f"{rel}: targetWave must be non-null and explicit")
        if "NOT_IMPLEMENTED_NO_WAVE" in source or "err_not_implemented_no_wave" in source:
            violations.append(f"{rel}: no-wave error fallback is forbidden")
        string_refs.update(STRING_REF.findall(source))
        plural_refs.update(PLURAL_REF.findall(source))

    manifest = app_dir / "main" / "AndroidManifest.xml"
    if manifest.exists() and 'usesCleartextTraffic="true"' in manifest.read_text(encoding="utf-8"):
        violations.append("AndroidManifest.xml: global cleartext traffic enabled")

    en_path = app_dir / "main" / "res" / "values" / "strings.xml"
    id_path = app_dir / "main" / "res" / "values-in" / "strings.xml"
    if en_path.exists() and id_path.exists():
        en = parse_strings(en_path)
        idn = parse_strings(id_path)
        for key in sorted(set(en) ^ set(idn)):
            violations.append(f"strings parity: key '{key}' exists in only one locale")
        for key in sorted(set(en) & set(idn)):
            if placeholders(en[key]) != placeholders(idn[key]):
                violations.append(f"strings parity: placeholder mismatch for '{key}'")
        for ref in sorted(string_refs):
            if ref not in en:
                violations.append(f"missing string resource R.string.{ref}")
        for ref in sorted(plural_refs):
            if "plurals:" + ref not in en:
                violations.append(f"missing plural resource R.plurals.{ref}")
    else:
        violations.append("strings.xml missing in values/ or values-in/")
    return violations


def scan_merged_manifest(path: Path) -> list[str]:
    violations: list[str] = []
    text = path.read_text(encoding="utf-8", errors="replace")
    for permission in re.findall(r'android:name="([^"]*permission[^"]*)"', text):
        if permission not in ALLOWED_PERMISSIONS:
            violations.append(f"merged manifest: permission '{permission}' not in UI allowlist")
    if 'usesCleartextTraffic="true"' in text:
        violations.append("merged manifest: global cleartext traffic enabled")
    return violations


def self_test() -> int:
    bad_source = """
        // fixture
        fun Bad(onClick: () -> Unit) {
            Button(onClick = {}) { Text("Segera hadir") }
            TODO("later")
            val w = WebView
            val t = Text("hardcoded")
            val oldError = UiError.NotImplemented(operation = "op", targetWave = null)
            fun oldAuth() { requestQrToken() }
        }
    """
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        kt_dir = root / "app" / "src" / "main" / "java" / "fixture"
        kt_dir.mkdir(parents=True)
        (kt_dir / "Bad.kt").write_text(bad_source, encoding="utf-8")
        manifest_dir = root / "app" / "src" / "main"
        (manifest_dir / "AndroidManifest.xml").write_text(
            '<manifest><application android:usesCleartextTraffic="true" /></manifest>',
            encoding="utf-8",
        )
        gen_dir = root / "app" / "src" / "main" / "java" / "uniffi" / "stg_ffi"
        gen_dir.mkdir(parents=True)
        (gen_dir / "Generated.kt").write_text("// TODO: generated marker must be ignored\n", encoding="utf-8")
        violations = scan_sources(root)
        joined = "\n".join(violations)
        if "uniffi/stg_ffi/Generated.kt" in joined:
            print(f"SELF-TEST FAILED: generated UniFFI sources must be excluded\n{joined}")
            return 1
        expected_fragments = [
            "empty onClick",
            "TODO/FIXME",
            "Segera hadir",
            "WebView",
            "hardcoded Text",
            "cleartext",
            "targetWave must be non-null",
            "legacy phone/code/2FA/QR auth API",
        ]
        missing = [fragment for fragment in expected_fragments if fragment not in joined]
        if missing:
            print(f"SELF-TEST FAILED: gate missed {missing}\n{joined}")
            return 1
    print("check_gates self-test: PASS (all fixture violations detected)")
    return 0


def main(argv: list[str]) -> int:
    args = [a for a in argv[1:] if not a.startswith("--")]
    root = Path(args[0]) if args else Path("app-android")
    if "--self-test" in argv:
        rc = self_test()
        if rc != 0:
            return rc
    violations = scan_sources(root)
    merged_index = [i for i, a in enumerate(argv) if a == "--merged-manifest"]
    if merged_index:
        merged_path = Path(argv[merged_index[0] + 1])
        if merged_path.exists():
            violations += scan_merged_manifest(merged_path)
        else:
            violations.append(f"merged manifest not found: {merged_path}")
    if violations:
        print("AGENT-UI static gates FAILED:")
        for violation in violations:
            print(f"  - {violation}")
        return 1
    print("AGENT-UI static gates: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
