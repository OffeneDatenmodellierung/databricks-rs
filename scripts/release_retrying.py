#!/usr/bin/env python3
"""Run `release-plz release`, waiting out crates.io's rate limits.

A release that republishes many crates (every service crate after an
upstream spec update) runs into crates.io's limit on updates to existing
crates: `429 Too Many Requests ... Please try again after <RFC 1123 date>`.
release-plz skips versions already on crates.io, so running it again after
that time carries on where it stopped. This retries until it succeeds, fails
for another reason, or the next wait would pass --max-minutes.

    release_retrying.py [--max-minutes N] -- release-plz release --git-token ...
"""

from __future__ import annotations

import argparse
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from publish_new_crates import retry_after  # noqa: E402


def run(cmd: list[str]) -> tuple[int, str]:
    """Run `cmd`, echoing its output, and return its exit code and output."""
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    out = []
    for line in p.stdout:
        sys.stdout.write(line)
        out.append(line)
    return p.wait(), "".join(out)


def main(argv: list[str], run=run, sleep=time.sleep, monotonic=time.monotonic) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--max-minutes", type=float, default=300)
    ap.add_argument("cmd", nargs=argparse.REMAINDER)
    args = ap.parse_args(argv)
    cmd = args.cmd[1:] if args.cmd[:1] == ["--"] else args.cmd
    if not cmd:
        ap.error("no command given")
    deadline = monotonic() + args.max_minutes * 60
    while True:
        code, output = run(cmd)
        if code == 0:
            return 0
        wait = retry_after(output, datetime.now(timezone.utc))
        if wait is None:
            return code
        if monotonic() + wait > deadline:
            print(f"rate limited; the next slot is beyond {args.max_minutes:g} minutes. Re-run this job to finish.")
            return code
        print(f"rate limited by crates.io; retrying in {wait:.0f} s", flush=True)
        sleep(wait)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
