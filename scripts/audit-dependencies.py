"""Audit the locked workspace with no ignored advisories."""

import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


if __name__ == "__main__":
    with (ROOT / "deny.toml").open("rb") as config:
        if tomllib.load(config)["advisories"].get("ignore"):
            sys.exit("The dependency audit does not allow ignored advisories.")

    # Report soundness and maintenance issues throughout the dependency graph.
    command = [
        "cargo", "deny", "--locked", "--workspace", "--all-features", "check",
        "-W", "unsound", "-W", "unmaintained", "-D", "index-failure",
        "advisories", "sources",
    ]
    sys.exit(subprocess.call(command, cwd=ROOT))
