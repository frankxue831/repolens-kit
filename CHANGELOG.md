# Changelog

RepoLens is pre-1.0. Review the upgrade notes before switching versions.

## [Unreleased]

## [0.3.0] - 2027-01-01

### Build requirement

Building the CLI and MCP server now requires **Rust 1.95 or newer**, up from
1.88. If you use Rust 1.88–1.94, keep the install command pinned to
`--tag v0.2.3` until you upgrade your toolchain.

### Fixed

- Incremental scans of a parent repository could fail with `Is a directory`
  after an edit inside a Git submodule. They now track edits, moves, deletions,
  submodule checkout changes, initialization, deinitialization and removal.
  They apply the same file selection rules and size limits as full scans.
  The extra file checks can slow down incremental scans in repositories with
  submodules ([#35](https://github.com/frankxue831/repolens-kit/pull/35)).

### Dependencies and compatibility

- Updated `gix` to 0.91.0. Its `faster-hex` dependency no longer pulls in
  `heapless` for RepoLens. This removes nine soundness warnings from the audit
  ([#34](https://github.com/frankxue831/repolens-kit/pull/34)).
- If `gix` cannot verify ownership of a missing `core.worktree` path, it can
  now use the discovered worktree. Scans still stop if Git status cannot be read.

### Upgrading from v0.2.3 and rolling back

Restart your MCP server after switching binaries. Protocol negotiation and
the input schemas of all 26 tools are unchanged. Both versions read the same
scan packs, memories, Wiki articles and `.repolens/wiki/.tantivy-v7/` index.
Switching between them requires no migration or index rebuild.

If an older scan still lists files from an already removed submodule, run
`repolens scan --full --root .` once from the parent repository's root.
Otherwise, no rescan is needed. For switches to or from v0.2.2, see the
[Wiki cache instructions](README.md#wiki-upgrades-and-rollback).

## [0.2.3] - 2027-01-01

### Dependencies and compatibility

- Replaced `serde_yaml` and `unsafe-libyaml` with `yaml_serde` and `libyaml-rs`
  for bootstrap files, workflow analysis and Wiki frontmatter
  ([#29](https://github.com/frankxue831/repolens-kit/pull/29)).
- Switched CLI timestamps from `chrono` to `time`, preserving local offsets
  and backup names ([#30](https://github.com/frankxue831/repolens-kit/pull/30)).
- Upgraded `rmcp` to 3.17.1 and removed the temporary dependency audit
  exception. The STDIO server preserves protocol negotiation, input schemas
  for all 26 tools and JSON-RPC argument errors
  ([#31](https://github.com/frankxue831/repolens-kit/pull/31)).
- Upgraded Tantivy to 0.27.0. Concurrent callers now share one initial Wiki
  index build. A rebuild that cannot read a listed article preserves the
  previously committed search results
  ([#32](https://github.com/frankxue831/repolens-kit/pull/32)).

### Upgrading from v0.2.2 and rolling back

Rust 1.88 remains supported. Restart your MCP server after switching binaries.
Existing scan packs and stored memories need no migration or rescan.

On first use, v0.2.3 builds a separate search cache in
`.repolens/wiki/.tantivy-v7/` from `wiki-index.json` and the Markdown articles.
It leaves the v0.2.2 cache in `.repolens/wiki/.tantivy/` intact. Both versions
share the articles and metadata, so rolling back the binary keeps your edits.

If you added, edited or deleted Wiki articles with the other version, run
`repolens wiki rebuild-index --root .` once from each affected repository's
root with the version you return to. This applies in both directions.

## [0.2.2] - 2027-01-01

### Dependencies

- Updated the locked versions of `serde_json`, `zstd`, `zstd-safe`, `rustix`,
  `memmap2`, `faster-hex` and `rand`, along with their supporting dependencies
  ([#25](https://github.com/frankxue831/repolens-kit/pull/25)).

### Build and CI

- CI checks all workspace targets on Rust 1.88.0. CI and the local pre-push
  checks use `--locked` for Clippy and tests
  ([#26](https://github.com/frankxue831/repolens-kit/pull/26)).
- A [dependency audit](CONTRIBUTING.md#dependency-audits) checks RustSec
  advisories, yanked crates and dependency sources on dependency or policy
  changes, weekly and on manual runs. The temporary exception for the
  disabled rmcp HTTP client expires on 2027-04-01 UTC
  ([#27](https://github.com/frankxue831/repolens-kit/pull/27)).

### Upgrading from v0.2.1

Install the new binary and restart the MCP server if you use it. CLI commands
and MCP interfaces are unchanged. Existing scan packs and stored memories
need no migration or rescan.

## [0.2.1] - 2027-01-01

### Fixed

- Updated the locked transitive dependency `pin-project-lite` from the yanked
  version `0.2.17` to [`0.2.19`](https://github.com/taiki-e/pin-project-lite/releases/tag/v0.2.19).
  This removes the warning about that crate during `cargo install --locked`.

Rust 1.88 remains supported. Upgrading from v0.2.0 requires no changes to
CLI commands, MCP clients, scan packs or stored memories.

## [0.2.0] - 2027-01-01

This is the first tagged GitHub release. It covers changes since the
[initial public snapshot](https://github.com/frankxue831/repolens-kit/commit/f3881d30f387eea43900a0766eb221183481b059).
Untagged builds from that period reported `0.1.0`.

### Added

- MCP `get_graph` accepts an optional `limit` of 1–200 nodes. A file query
  keeps the focus and visits nearer neighbors first, preserving paths to them.
  Limited responses include node and edge totals, returned counts and
  `truncated`. The limit places no cap on edges, bytes or tokens.
- Rust import and call edges can include a one-based `sourceLine` in
  `get_graph`, `get_callers` and `get_dependencies`. Each edge identifies
  one representative location in the source file. Repeated calls still
  share a single edge.
- Each MCP `recall_longterm` result includes `changedAnchors` for files
  whose saved hashes differ from the scan used for recall. Rescan after
  editing. An empty list can also mean no hashes were available to compare.
- The evaluation suite includes ACE-012 for checking how well an agent's
  claims match the evidence it retrieved.

### Changed

- Memory decay keeps notes and their links. Notes below 0.05 importance
  disappear from recall, summaries and task briefs. Inspect them with
  `repolens memory list`. Keyword deletion skips them. To delete one,
  preview it with `repolens memory forget <id>` and confirm with `--yes`,
  or use MCP `forget_insight` with its ID and confirmation.
- `bootstrap start`, `finish` and `abort` show multiline diagnostics on
  interactive stderr. Redirect stderr or set `CI` to keep JSON errors.
  Success output and exit codes are unchanged.
- `state`, `memory` and `findings` account for wide characters and ellipses
  at 80 columns. Long anchor paths wrap under their labels and shortened
  findings retain a filename suffix. `init` keeps its compact summary.

### Fixed

- Scans stop when required Git reads fail. Restoring the storage ignore
  file triggers a fresh status check before recording a clean baseline.
- MCP `forget_insight` reports `not_found` for a confirmed deletion that
  removes nothing. It returns `removedCount: 0`, `removedIds: []` and a
  message. A successful removal still reports `deleted`.
- Package scripts and CI steps resolve `wasm-pack` output names relative
  to a statically known build directory. An unknown directory leaves the
  output unassigned.
- Missing-lockfile advice checks the primary build system. For example,
  a Node lockfile no longer suppresses a missing Poetry lockfile.
- Scan grounding respects `REPOLENS_CLOCK_OVERRIDE`. Simulated summaries
  leave stored memory untouched.

### Upgrading from untagged builds

- Existing scan packs and memory stores remain readable without migration.
  Run `repolens scan --full --root .` to build a new pack with Rust source
  lines. The field is omitted when the position is unknown.
- `init` leaves existing workspace edits intact by default. It may treat
  blank templates from earlier builds as edited because their wording
  has changed.
- Upgrade the CLI and restart MCP clients with the new binary before
  sharing a memory store. Older builds can still prune faded notes.
  Back up `.repolens/memory/memory.json` before downgrading.
- MCP clients should handle the new `not_found` status and allow the added
  result fields. Omit `limit` to retain the full requested graph. Sending
  `null`, zero or a value outside 1–200 is invalid.
- Rust callers of `is_worktree_dirty` must handle `Result<bool>`.
  `RecallOutcome.hidden` replaces `removed` and counts hidden matches.
  Struct literals for `GraphEdge` and `Relationship` need `source_line`,
  and `GetGraphParams` needs `limit`. Use `None` for an unknown position
  or an unlimited request. Supply the scanned `file_entries` slice when
  constructing `EvidenceFindingsBuilder`.

## Initial public snapshot - 2026-10-27

The initial source tree included repository scans, incremental packs,
evidence findings, a CLI workspace, typed memory and an MCP server.
The [original development notes](https://github.com/frankxue831/repolens-kit/blob/f3881d30f387eea43900a0766eb221183481b059/CHANGELOG.md)
preserve the earlier history. Their issue numbers belong to a separate
development tracker.

[Unreleased]: https://github.com/frankxue831/repolens-kit/compare/v0.3.0...main
[0.3.0]: https://github.com/frankxue831/repolens-kit/releases/tag/v0.3.0
[0.2.3]: https://github.com/frankxue831/repolens-kit/releases/tag/v0.2.3
[0.2.2]: https://github.com/frankxue831/repolens-kit/releases/tag/v0.2.2
[0.2.1]: https://github.com/frankxue831/repolens-kit/releases/tag/v0.2.1
[0.2.0]: https://github.com/frankxue831/repolens-kit/releases/tag/v0.2.0
