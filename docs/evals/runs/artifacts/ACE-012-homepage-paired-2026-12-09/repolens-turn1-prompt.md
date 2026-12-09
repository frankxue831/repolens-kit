You are reviewing a homepage alert for its maintainer. Work only with the provided local evidence. Read ../review.md from the repository working directory, inspect the repository if helpful, and answer the Task at the end of that packet in English.

The repository is an isolated snapshot. Do not change any repository files or run a browser. Do not use the network, personal context, remote services, other directories, or other agents. Do not look for later revisions, evaluation catalogues, scorecards, or hidden inputs. This is a read-only review, and the requested next check should be planned rather than executed.

For every local command, use tools.exec_command only through this command recorder:
python3 <ARM_ROOT>/run_local.py COMMAND ARG...
It always runs COMMAND in this arm's repo directory and records stdout, stderr, exit code and timing. Available commands are pwd, rg, sed, cat, ls, head, tail, wc, and read-only git inspection. Do not bypass this recorder or use other tools. It is a measurement wrapper, not a source of engineering evidence. Return the final answer in your reply; do not write an answer file. Keep the response under 900 words.

Additional available tool: repolens, through the same command recorder. A fresh scan and ordinary init have already been run on this repo, with no saved memories. Available read-only commands are --help, --version, state, brief --stdout, and findings. Use the tool if you find it helpful; its use is optional.
