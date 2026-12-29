#!/usr/bin/env python3
"""Run one CI command and expose a bounded failure annotation.

The command's exit status is preserved. Output remains in the Actions log; when
that log cannot be retrieved, the annotation still contains the final diagnostics.
"""
from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile


TAIL_BYTES = 12_000


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: ci_capture.py COMMAND [ARG ...]", file=sys.stderr)
        return 2
    with tempfile.TemporaryFile() as output:
        result = subprocess.run(
            sys.argv[1:], stdout=output, stderr=subprocess.STDOUT, check=False
        )
        output.seek(0)
        shutil.copyfileobj(output, sys.stdout.buffer)
        sys.stdout.buffer.flush()
        output.seek(0, 2)
        size = output.tell()
        output.seek(max(0, size - TAIL_BYTES))
        detail = output.read().decode("utf-8", errors="replace")
    if result.returncode:
        # GitHub workflow-command escaping: %, CR, and LF must be encoded.
        detail = (
            detail.replace("%", "%25")
            .replace("\r", "%0D")
            .replace("\n", "%0A")
        )
        print(f"::error title=command failed (exit {result.returncode})::{detail}")
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
