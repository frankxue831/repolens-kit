"""Check the scope of the rmcp exception before running cargo-deny."""

import datetime
import json
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ADVISORY = "RUSTSEC-2026-0462"
REVIEW_BY = datetime.date(2027, 4, 1)


def check_exception():
    with (ROOT / "deny.toml").open("rb") as config:
        ignored = tomllib.load(config)["advisories"].get("ignore", [])
    if not ignored:
        return
    if len(ignored) != 1 or not isinstance(ignored[0], dict) or ignored[0].get("id") != ADVISORY:
        sys.exit(f"Review the audit policy. Only {ADVISORY} has a scoped exception.")
    if datetime.datetime.now(datetime.timezone.utc).date() >= REVIEW_BY:
        sys.exit(f"Reassess {ADVISORY}. Its exception expired on {REVIEW_BY} UTC.")

    # Include dependency features enabled transitively and on other platforms.
    command = ["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"]
    graph = json.loads(subprocess.check_output(command, cwd=ROOT))
    rmcp = [pkg for pkg in graph["packages"] if pkg["name"] == "rmcp"]
    if len(rmcp) != 1 or rmcp[0]["version"] != "1.4.0":
        sys.exit(f"Review {ADVISORY} and remove its exception when upgrading rmcp.")
    features = next(
        node["features"] for node in graph["resolve"]["nodes"] if node["id"] == rmcp[0]["id"]
    )
    if not {"server", "transport-io"}.issubset(features) or any(
        name.startswith("transport-streamable-http-client") for name in features
    ):
        sys.exit(f"Reassess {ADVISORY} before changing the rmcp transport.")


if __name__ == "__main__":
    check_exception()
    # Report soundness and maintenance issues throughout the dependency graph.
    command = [
        "cargo", "deny", "--locked", "--workspace", "--all-features", "check",
        "-W", "unsound", "-W", "unmaintained", "-D", "index-failure",
        "advisories", "sources",
    ]
    sys.exit(subprocess.call(command, cwd=ROOT))
