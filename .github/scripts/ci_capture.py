#!/usr/bin/env python3
"""Run one CI command, preserve its status, and retain complete diagnostics.

The command's output remains on stdout. When CI_CAPTURE_DIR is set, the complete
output is also written there for an Actions artifact. Failure annotations are
split into bounded chunks because a single long GitHub annotation can be
truncated in the middle of a compiler error.
"""
from __future__ import annotations

import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time


TAIL_BYTES = 12_000
ANNOTATION_CHARS = 3_000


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
        shutil.copyfileobj(output, sys.stdout.buffer)
        sys.stdout.buffer.flush()
        save_full_output(output, command)
        output.seek(0, 2)
        size = output.tell()
        output.seek(max(0, size - TAIL_BYTES))
        detail = output.read().decode("utf-8", errors="replace")
    if result.returncode:
        if not detail:
            detail = f"command exited with status {result.returncode}"
        for start in range(0, len(detail), ANNOTATION_CHARS):
            chunk = escaped(detail[start : start + ANNOTATION_CHARS])
            print(
                f"::error title=command failed (exit {result.returncode})::{chunk}"
            )
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
