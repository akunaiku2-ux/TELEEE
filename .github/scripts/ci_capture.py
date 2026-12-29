#!/usr/bin/env python3
"""Run one CI command, preserve its status, and retain complete diagnostics.

The command's output remains on stdout. When CI_CAPTURE_DIR is set, the complete
output is also written there for an Actions artifact. Failure annotations contain
all compact diagnostics from the full output, rather than only its last few
kilobytes; long outputs are split into bounded chunks for GitHub.
"""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time


ANNOTATION_CHARS = 3_000
MAX_ANNOTATION_CHUNKS = 45
ANSI_ESCAPE = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
DIAGNOSTIC_LINE = re.compile(
    r"(?:^|\s)(?:error|warning)(?:\[[^\]]+\])?\s*:"
    r"|\bFAILED\b|\bExpected\b|\bcannot find\b|\bnot found\b"
    r"|\badvisories\s|-->"
    r"|^\s*(?:left|right):"
    r"|^Diff in"
    r"|^---- .* stdout ----"
    r"|^RocksDB "
    r"|no versions|wal_files"
    r"|^[-+]",
    re.IGNORECASE,
)


def escaped(text: str) -> str:
    """Escape a GitHub workflow-command annotation payload."""
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def save_full_output(output, command: list[str]) -> None:
    directory = os.environ.get("CI_CAPTURE_DIR")
    if not directory:
        return
    try:
        target_dir = Path(directory)
        target_dir.mkdir(parents=True, exist_ok=True)
        identity = "\0".join(command) + f"\0{os.getpid()}\0{time.time_ns()}"
        digest = hashlib.sha256(identity.encode("utf-8")).hexdigest()[:20]
        target = target_dir / f"{digest}.log"
        output.seek(0)
        with target.open("wb") as destination:
            shutil.copyfileobj(output, destination)
        print(f"Full command output captured at {target}")
    except OSError as error:
        # Diagnostics must never change the wrapped command's exit status.
        print(f"warning: could not capture full command output: {error}", file=sys.stderr)


def graph_crates(value) -> list[str]:
    """Extract crate identities from cargo-deny's nested JSON graph nodes."""
    found: list[str] = []
    if isinstance(value, dict):
        for key, child in value.items():
            if key == "Krate" and isinstance(child, dict):
                name = child.get("name")
                version = child.get("version")
                if name:
                    found.append(f"{name} {version}" if version else str(name))
            elif key == "Feature" and isinstance(child, dict):
                name = child.get("crate_name")
                feature = child.get("name")
                if name:
                    found.append(f"{name} feature {feature}" if feature else str(name))
            else:
                found.extend(graph_crates(child))
    elif isinstance(value, list):
        for child in value:
            found.extend(graph_crates(child))
    return found


def json_diagnostic(line: str) -> str | None:
    """Turn cargo-deny's JSON diagnostics into a compact human-readable line."""
    try:
        value = json.loads(line)
    except (json.JSONDecodeError, TypeError):
        return None
    if not isinstance(value, dict):
        return None
    kind = value.get("type")
    fields = value.get("fields")
    if not isinstance(fields, dict):
        return None
    if kind == "diagnostic":
        severity = str(fields.get("severity", "diagnostic"))
        code = fields.get("code")
        prefix = severity + (f"[{code}]" if code else "")
        message = str(fields.get("message", ""))
        labels = fields.get("labels", [])
        if isinstance(labels, list) and labels:
            locations = []
            for label in labels:
                if not isinstance(label, dict):
                    continue
                location = ":".join(
                    str(label[key])
                    for key in ("line", "column")
                    if label.get(key) is not None
                )
                label_message = str(label.get("message", "")).strip()
                locations.append(
                    " ".join(part for part in (location, label_message) if part)
                )
            if locations:
                message += " (" + "; ".join(locations) + ")"
        if severity in {"error", "warning"}:
            notes = fields.get("notes", [])
            if isinstance(notes, list) and notes:
                note_text = " | ".join(str(note) for note in notes[:12])
                message += " notes: " + note_text
            crates = list(dict.fromkeys(graph_crates(fields.get("graphs", []))))
            if crates:
                shown = ", ".join(crates[:12])
                if len(crates) > 12:
                    shown += f" ... (+{len(crates) - 12} more)"
                message += " [graph: " + shown + "]"
        return f"{prefix}: {message}"
    if kind == "summary":
        return "summary " + json.dumps(fields, sort_keys=True, separators=(",", ":"))
    if kind == "log" and str(fields.get("level", "")).upper() in {"ERROR", "WARN"}:
        return f"{str(fields.get('level', '')).upper()}: {fields.get('message', '')}"
    return None


def diagnostic_excerpt(raw: bytes) -> str:
    """Extract diagnostics without dropping errors before the output tail."""
    text = ANSI_ESCAPE.sub("", raw.decode("utf-8", errors="replace"))
    selected: list[str] = []
    for line in text.splitlines():
        clean = line.rstrip()
        if not clean.strip():
            continue
        compact = json_diagnostic(clean.strip())
        if compact is not None:
            selected.append(compact)
        elif DIAGNOSTIC_LINE.search(clean):
            selected.append(clean.strip())
    if not selected:
        # Preserve useful context for commands that fail without a standard
        # error/warning line (for example, a missing file or a shell assertion).
        selected = [line.strip() for line in text.splitlines() if line.strip()][-40:]
    # Repeated graph/context lines add noise; retain the first occurrence while
    # preserving the order in which the command emitted the diagnostics.
    return "\n".join(dict.fromkeys(selected))


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: ci_capture.py COMMAND [ARG ...]", file=sys.stderr)
        return 2
    command = sys.argv[1:]
    with tempfile.TemporaryFile() as output:
        result = subprocess.run(
            command, stdout=output, stderr=subprocess.STDOUT, check=False
        )
        output.seek(0)
        raw = output.read()
        sys.stdout.buffer.write(raw)
        sys.stdout.buffer.flush()
        save_full_output(output, command)
    if result.returncode:
        detail = diagnostic_excerpt(raw) or f"command exited with status {result.returncode}"
        chunks = [
            detail[start : start + ANNOTATION_CHARS]
            for start in range(0, len(detail), ANNOTATION_CHARS)
        ]
        # GitHub displays at most 50 annotations for a check run. Leave room for
        # the runner's own failure annotation and make any truncation explicit.
        for chunk in chunks[:MAX_ANNOTATION_CHUNKS]:
            print(
                f"::error title=command failed (exit {result.returncode})::{escaped(chunk)}"
            )
        if len(chunks) > MAX_ANNOTATION_CHUNKS:
            print(
                "::error title=diagnostics truncated::"
                f"{len(chunks) - MAX_ANNOTATION_CHUNKS} additional chunks; "
                "see the complete command log artifact"
            )
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
