# RepoLens

Gives your AI coding agent a memory of your repo that carries over between sessions and fades when it isn't used.

RepoLens scans a repository, flags things worth knowing (unused files, files everything depends on), and keeps typed memories (decisions, conventions, trade-offs) that lose weight over time unless they're used. Agents reach it through an MCP server; you can try the core of it from the command line.

## Try it (about 5 minutes)

**v0.3.0 requires Rust 1.95 or newer** to build the CLI and MCP server.
Incremental scans now track file changes inside Git submodules.
See [Upgrading from v0.2.3](#upgrading-from-v023) and the [changelog](CHANGELOG.md).

Check your compiler with `rustc --version`. If you use rustup, run
`rustup update stable` to update it. On Rust 1.88–1.94, use `--tag v0.2.3`
in the install command below.

```sh
cargo install --locked --git https://github.com/frankxue831/repolens-kit --tag v0.3.0 repolens-cli
repolens --version
cd your-repo
repolens scan --root .
repolens init
```

On ripgrep, `init` prints:

```
RepoLens is set up: 6 files in .repolens/
Git ignores .repolens/ via its own .gitignore; your files are unchanged.

The last scan (pack-20261025-052924) found 2 things worth a look:

  Med   10 widely imported files, e.g. crates/regex/src/error.rs (34)
  Low   5 groups of files import each other in a loop (largest: 8 files)
  Coverage: imports aren't read for 3 languages: Lua, Ruby, Shell (876 lines)
  Findings are heuristics; each one lists what it doesn't check.
  Run `repolens findings` to see them all; add --verbose for the evidence.

Drafted for you to check (nothing is enforced yet):
  known-constraints.md  7 draft constraints, D-001 to D-007
    5 CI commands (cargo 5)
  repo-overview.md      package, languages, build and test commands
  Read from: README.md, Cargo.toml, 2 CI workflows

Next: open .repolens/known-constraints.md. Rename a draft from D-NNN to C-NNN
once you've checked it; only C-NNN rules are enforced by validate-plan.
```

<sub>Captured on ripgrep at commit `3fce3b5`. Counts and the pack id will differ on your repo.</sub>

## Save a memory and watch it fade

The examples below were run on a ripgrep clone. On your own repo, point `--anchor` at one of your files.

```sh
repolens memory save --type decision --importance 0.5 \
  "ripgrep prints results in file order only when --sort path is passed"
repolens memory save --type convention --importance 0.8 \
  --anchor crates/core/main.rs \
  "ripgrep CLI entry point is crates/core/main.rs and flag parsing lives in crates/core/flags"
repolens memory recall "ripgrep"
```

Types are `PATTERN`, `DECISION`, `CONVENTION`, `TRADE_OFF` and `CODE_ANCHOR`. Recall prints:

```
2 memories match "ripgrep":

1. CONVENTION  score 0.80 = importance 0.80 x keywords 100%
   ripgrep CLI entry point is crates/core/main.rs and flag parsing lives in
   crates/core/flags
   Decay: last used less than an hour ago; fades while unused (a confirmed
   anchor keeps a minimum)
   Grounding: CONFIRMED (crates/core/main.rs found in pack-20261025-052924)
   id: fc014290-fe63-4c72-aecc-308b64c4f300

2. DECISION  score 0.50 = importance 0.50 x keywords 100%
   ripgrep prints results in file order only when --sort path is passed
   Decay: last used less than an hour ago; fades while unused
   Grounding: none (no file anchors)
   id: 4abd6326-9738-4e29-800b-67cbb2803f42
```

A few weeks later, with neither memory used:

```sh
REPOLENS_CLOCK_OVERRIDE=$(date -u -d '+21 days' +%FT%TZ) repolens memory recall "ripgrep"
```

```
2 memories match "ripgrep":

1. CONVENTION
   Decay: last used 21.0 days ago; fades while unused (a confirmed anchor keeps
   a minimum)
   Grounding: CONFIRMED (crates/core/main.rs found in pack-20261025-052924)

2. DECISION
   Decay: last used 21.0 days ago; fades while unused
   Grounding: none (no file anchors)
```

Scores, memory text and ids are left out here; run the command to see how far each memory has faded.

A confirmed file anchor keeps a memory above a minimum importance. Below 0.05, a memory drops out of recall, summaries and task briefs. Its text, id and links stay in the store. CLI recall reports hidden matches, and `repolens memory list` shows every saved memory. To remove a hidden memory, confirm deletion by id. MCP `forget_insight` skips hidden memories in keyword searches, even with confirmation.

<sub>`REPOLENS_CLOCK_OVERRIDE` is a test hook that pretends time has passed. Simulated recall and summaries save nothing. Saving a memory or refreshing its grounding during a scan can still write the pinned time. You don't need the override in normal use. On macOS, use `date -u -v+21d +%FT%TZ`. Output is from an 80-column terminal. Your ids and pack id will differ.</sub>

`repolens state` then shows what's stored:

```
RepoLens state

Root: /tmp/ripgrep

Scan packs
  Status: present
  Surface: derived repo context, regenerable
  Path: .repolens/pack-*
  Packs on disk: 1
  Active pack: pack-20261025-052924
  Last scan mode: full
  Written by: repolens scan
  Note: not long-term memory; safe to regenerate.

Typed memory graph
  Surface: structured long-term memory
  Path: .repolens/memory/memory.json
  Status: present
  Nodes: 2
  Edges: 0
  Types:
    CONVENTION: 1
    DECISION: 1
  Newest: CONVENTION "ripgrep CLI entry point is crates/cor…" (importance 0.80)
  Last updated: 2026-10-25 13:29:24 +08:00 (2026-10-25 05:29:24 UTC)
  Written by: repolens memory save/recall,
              MCP memorize_insight / recall_longterm / forget_insight
  Note: repolens remember does not write this file.

Session handoff markdown
  Surface: unverified session handoff notes
  Path: .repolens/session-memory.md
  Status: template-only
  Lines: 62
  Written by: repolens remember --file
  Note: included by repolens brief; not typed memory.
```

To see every saved memory, or remove one, use its id (at least the first 4 characters):

```sh
repolens memory list
repolens memory forget 4abd6326        # preview only
repolens memory forget 4abd6326 --yes  # remove it
```

## Connect your agent

```sh
repolens mcp     # MCP server over stdin/stdout, 26 tools
```

Point your agent's MCP config at that command. The same memories you saved above are available to it through `recall_longterm` and `memorize_insight`.

Each `recall_longterm` result in `data.results[]` includes a `changedAnchors` string array, listing that memory's file anchors whose saved hashes differ from the scan pack used for recall. The array is always present, including `[]`. A memory whose anchors still resolve keeps `CONFIRMED` after edits; the agent must review whether its old conclusion still holds.

For dependency questions, see [how to read `get_callers` results](docs/evals/agent-context-evals.md#reading-get_callers-results), including why a call within one file can leave the result empty.

To explore a dependency graph in a smaller response, pass these arguments to
`get_graph` in your MCP client.

```json
{"file": "src/main.rs", "depth": 2, "limit": 20}
```

This keeps up to 20 files, including `src/main.rs`, within two hops in either
direction. The nearest files come first, with ties broken by path. Without
`file`, a limited query selects from the whole graph in path order.

`limit` accepts integers from 1 through 200. Omit it to get the complete
requested graph in pack order. When you supply a limit, `totalNodes` and
`totalEdges` count the requested scope before selection. `returnedNodes`
and `returnedEdges` count the result. `truncated` is true if anything was
left out. All edges between selected files remain in pack order. A dense
graph can still return many edges. The node limit sets no byte or token budget.

## What ships in v0.3.0

- `scan` builds a local pack. `findings` shows potential issues and their evidence. `init` drafts workspace files for review.
- The CLI and MCP share five memory types. Recall checks optional anchors against a scan pack. `state` inventories packs, typed memory and session handoffs.
- `brief --task` matches words in your task to files and saved notes. `validate-plan` issues warnings. `remember --file` saves a Markdown handoff. `eval list` and `eval start` help you set up manual evaluations.
- `mcp` exposes 26 tools over standard input and output.

See [current behavior and future directions](docs/philosophy/07-current-state-vs-direction.md) for the details.

### Upgrading from v0.2.3

Install v0.3.0 and restart your MCP server. All 26 tools keep their input
schemas. Existing scan packs, memories and Wiki articles need no migration.
Both versions use the same Wiki search index. To roll back, rerun the
install command with `--tag v0.2.3` and restart the server.

Incremental scans now use the same file selection rules and size limits as
full scans for checked-out submodules. They pick up edits, moves and deletions
even when the parent repository records no new submodule commit. The extra
file checks can make incremental scans slower in repositories with submodules.

If an older scan still lists files from an already removed submodule, run
`repolens scan --full --root .` once from the parent repository's root.
Otherwise, upgrading from v0.2.3 requires no rescan or Wiki index rebuild.

### Wiki upgrades and rollback

If you switch between v0.2.2 and either v0.2.3 or v0.3.0, the versions share
Wiki articles and metadata but use separate search caches. On first use,
v0.2.3 and v0.3.0 build `.repolens/wiki/.tantivy-v7/` from `wiki-index.json`
and Markdown articles, leaving the v0.2.2 cache in `.repolens/wiki/.tantivy/`
intact.

If you added, edited or deleted articles while using the other cache, refresh
the index once with the version you return to. Run this from each affected
repository's root.

```sh
repolens wiki rebuild-index --root .
```

## The problem

Modern AI coding agents (Claude Code, Cursor, Copilot, Codex, Devin) generate code well, but lose project context the moment a session ends. Every new session starts cold:

- They re-discover the same files via `grep` and `find`.
- They re-derive the same architectural conventions.
- They re-make mistakes that were caught and rolled back weeks ago.
- They miss constraints humans implicitly know but never wrote down.
- They guess plausibly but wrongly because nothing pushes back.

The naive fix — bigger context windows, more files dumped into the prompt — does not work; relevant signal gets diluted in noise ("Lost in the Middle"). The real bottleneck is not intelligence, it is **durable, structured perception**.

## Target user

You are running coding agents on a non-trivial codebase and have hit at least one of:

- "Why is the agent grepping again? It read this file last session."
- "The agent just suggested a change we already tried and rolled back."
- "I keep re-explaining this codebase to the agent every morning."
- "I want a benchmark for whether agent context is actually improving."

RepoLens is for the human-in-the-loop running those agents — and for the agents themselves.

## What RepoLens does not do

- **It does not write code.** Agents do that.
- **It does not replace tests.** Tests verify behavior; RepoLens helps agents find and respect them.
- **It does not guarantee correctness.** Memory is decay-based and grounded, not a source of truth.
- **It does not remove humans from the loop.** Important facts, constraints, and decisions should be human-confirmed.
- **It is not a code-search engine.** Search exists, but it is one tool among 26.
- **It is not a generic RAG store.** Memory is typed, checked against the files in the current pack, and decays — not a flat embedding bucket.
- **It is not a multi-repo memory layer.** One repo per memory store, today.

## How is this different from grep / IDE search / RAG / docs?

|  | grep / ripgrep | IDE search | RAG (embeddings) | Project docs | RepoLens |
|---|---|---|---|---|---|
| Cross-session memory | No | No | Indirect | If maintained | **Yes** (typed, decaying) |
| Dedicated memory type for failed attempts | No | No | No | Rarely | No |
| Per-memory confidence labels | No | No | No | No | No |
| Checks file anchors | No | No | No | Often stale | **Yes** (against a scan pack) |
| Built for agent-shaped queries | No | No | Partially | No | **Yes** (MCP) |
| Designed to be wrong, then corrected | n/a | n/a | No | n/a | **Yes** (decay + supersedes + contradicts) |

## Memory safety rules

1. **Record the evidence.** Include a test name, source location or human confirmation in the note. `importance` affects ranking and visibility. The `confidence` on an MCP response describes the response as a whole.
2. **Add anchors when possible.** Anchors are optional. Without a checkable anchor, [`recall_longterm`](crates/repolens-mcp/src/tools/memory.rs) returns `UNCHECKED`. Without a usable pack, file anchors are `UNVERIFIABLE`.
3. **Rescan after edits.** A missing file path such as `src/main.rs` gives `CONTRADICTED` and appears in `missingAnchors`. If all anchors still resolve, the note stays `CONFIRMED` even if a file changed. CLI recall prints detected edits and MCP lists them in `changedAnchors`. Review the claim before relying on it.
4. **Preserve corrections.** Use `supersedes` in `memorize_insight` to link a correction to an older note. Notes targeted by `Supersedes` or `Contradicts` edges [fade faster](crates/repolens-memory/src/decay.rs).
5. **Review draft constraints.** Promote checked drafts from `D-NNN` to `C-NNN` in `.repolens/known-constraints.md` for `validate-plan`.

See [memory safety](docs/memory-safety.md) for the supported fields, retention rules and proposed safeguards.

## Limitations

- **One repo per memory store.** No multi-repo or org-level memory.
- **English-only convention parsing.**
- **Single-author tested.** No production deployments.
- **Grounding does not prove that the note is still true.** Change detection needs a hash saved with the memory and a file hash in the usable recall pack; rescan after editing. Old notes without hashes and recalls without a usable pack report no changed paths. Without a pack, a file-path memory remains `UNVERIFIABLE`. An empty `changedAnchors` array means no change was detected among comparable files, not that the memory is valid. A detected edit calls for review and does not itself disprove the old conclusion.
- **Untracked files that are not ignored are re-read on every scan.** Add build output such as `dist/`, `build/` or `.next/` to `.gitignore`.
- **WebAssembly output matching is static.** RepoLens reads `wasm-pack build --out-name` commands in package scripts and GitHub Actions steps without executing them. It follows literal `cd` and `working-directory` paths and skips matches that depend on dynamic paths or unsupported directory changes.
- **Memory has no upper bound today.** Behavior at 10k+ memories is unverified.
- **`repolens state` is read-only human output.** It inventories local files only; it does not call MCP, repair corrupt files, prune packs, run decay, or provide a stable machine-readable JSON contract.
- **`repolens validate-plan` is warnings only.** A clean lint output does **not** prove the plan is valid; checks are deterministic regex/substring heuristics with intentional false negatives. The command is a guardrail, not a replacement for tests or human review.
- **`repolens remember --file` is workspace-markdown only today.** It prepends an unverified agent handoff to `.repolens/session-memory.md`; it does not write `.repolens/memory/memory.json` or the typed memory graph.
- **`repolens brief` is workspace-driven today.** It composes `.repolens/` files into a deterministic markdown brief and adds a `## Runtime Freshness` section that reads `.repolens/session.json` and the git HEAD to surface the authoritative active pack and warn when `repo-overview.md` cites a stale pack id; with `--task`, it also lists files from the latest scan and saved notes that share words with the task (matched by name, not by meaning). It does not call MCP tools or use an LLM.
- **No CI integration of the eval suite yet.** Eval is a contributor-discipline today, not a build gate.

## Roadmap

Future work includes dedicated memory types for failed attempts and hypotheses, per-memory confidence, and aggregation of friction reports across sessions. Larger-scale testing with 10,000 or more notes, stronger plan validation and evaluation summaries are still open goals. These proposals have no scheduled release.

## Build & run

```sh
cargo build
cargo test --workspace
cargo run -- scan --root <path>
cargo run -- mcp                  # start MCP server over STDIO
```

For `repolens bootstrap start`, `finish` and `abort`, errors appear as plain text on an interactive stderr. Redirect stderr or set `CI` to receive a single JSON error object. Successful commands still write JSON to stdout.

Pre-push gate: `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security issues as described in [SECURITY.md](SECURITY.md). Participation is governed by the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

MIT. See [LICENSE](LICENSE).
