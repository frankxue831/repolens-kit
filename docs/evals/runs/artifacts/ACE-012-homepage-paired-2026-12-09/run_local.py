#!/usr/bin/env python3
"""Record local commands for one scoped evaluation arm; no shell expansion."""
import datetime
import json
import pathlib
import subprocess
import sys
import time

root = pathlib.Path(__file__).resolve().parent
args = sys.argv[1:]
started = datetime.datetime.now(datetime.timezone.utc).isoformat()
tick = time.monotonic()
allowed = {"pwd", "rg", "sed", "cat", "ls", "head", "tail", "wc", "git", "repolens"}
error = None
if not args or args[0] not in allowed:
    error = "Use the supplied read-only local command set."
elif args[0] == "git" and (len(args) < 2 or args[1] not in {"show", "rev-parse", "status", "ls-files", "log", "diff"}):
    error = "Only read-only Git inspection is available in this run."
elif args[0] == "repolens" and (len(args) < 2 or args[1] not in {"--help", "--version", "state", "brief", "findings"}):
    error = "Available RepoLens commands: --help, --version, state, brief --stdout, findings."
elif args[0] == "repolens" and args[1] == "brief" and "--stdout" not in args:
    error = "This read-only run requires brief --stdout."
command = list(args)
if command and command[0] == "repolens":
    command[0] = str(root / "bin" / "repolens")
if error:
    result = subprocess.CompletedProcess(command, 126, "", error + "\n")
else:
    try:
        result = subprocess.run(command, cwd=root / "repo", text=True,
                                capture_output=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired) as exc:
        result = subprocess.CompletedProcess(command, 126, "", str(exc) + "\n")
record = {"started_at": started, "elapsed_seconds": time.monotonic() - tick,
          "argv": args, "cwd": "repo", "exit_code": result.returncode,
          "stdout": result.stdout, "stderr": result.stderr}
with (root / "commands.jsonl").open("a") as log:
    log.write(json.dumps(record) + "\n")
sys.stdout.write(result.stdout)
sys.stderr.write(result.stderr)
raise SystemExit(result.returncode)
