# MCP forget_insight when zero memories are removed

Guided engineering dogfood, 2026-12-09. The task handoff identified the symptom and specified the compatibility cases. Base `4ed7f21c46c4fe13cc659294c20668c7dcc94e16`, branch `fix/mcp-forget-zero-result`, baseline binary built with `cargo build --locked -p repolens-cli` on macOS arm64 (Rust/Cargo 1.96.0).

## Contract recorded before the fix

| Question | Evidence on the base revision | What to check on the patch |
|---|---|---|
| What counts as a deletion? | The handoff requires the **final** count. Both an unknown ID and an unmatched query reached the hardcoded `deleted` response. Searches for `removedCount`, `removedIds` and `deleted` found successful-delete assertions and no in-tree consumer requiring `deleted` on a miss. [Handler](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-mcp/src/tools/memory.rs#L387-L437) · [Wire consumer](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-cli/tests/memory_e2e_test.rs#L224-L239) | Use `not_found` (consistent with `dry_run` spelling) for zero, keep both removal fields, and retain the persisted success case. |
| Which selector and message? | The handler prefers a nonblank ID, otherwise scores query tokens. Exact and unique IDs are case-insensitive; short or ambiguous prefixes have distinct refusal messages. The CLI provides the missing-ID wording. [Selection](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-mcp/src/tools/memory.rs#L279-L326) · [ID lookup](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-app/src/memory_ops.rs#L479-L506) · [CLI message](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-cli/src/memory.rs#L373-L385) | Exercise both selectors, including a query that would match if an unknown ID were ignored. Keep whitespace and stop-word behavior. |
| What should a client receive? | A preview returns `dry_run` with `matches`. Confirmed responses use the interpretation/variable envelope with memory-store provenance. The ordinary test helper unwraps `.data`. Existing refusals use a top-level JSON `error` inside tool content. [Preview](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-mcp/src/tools/memory.rs#L361-L385) · [Envelope](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-mcp/src/epistemic.rs#L78-L96) · [Error helper](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-mcp/src/lib.rs#L96-L100) | Check the full wire envelope and the MCP error flag for a miss. Retain previews, prefix refusals and save failures. |
| When may the graph change? | Initial selection only reads. A positive selection takes the lock and repeats the lookup. Only nonempty locked results reach removal and save. Acquiring the lock can create supporting files. [Transaction](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-mcp/src/tools/memory.rs#L347-L360) · [Recheck and save](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-mcp/src/tools/memory.rs#L387-L418) · [Store lock](https://github.com/frankxue831/repolens-kit/blob/4ed7f21c46c4fe13cc659294c20668c7dcc94e16/crates/repolens-memory/src/store.rs#L60-L91) | Check absent and populated stores. Force disappearance or new ambiguity between reads, permit the lock, and compare the graph after the competing writer finishes. |

## Baseline observations

Using `scripts/dev/mcp-call.sh forget_insight` against a disposable repository, confirmed `id="ffff1234"` and `query="quasar"` each returned `{"status":"deleted","removedCount":0,"removedIds":[]}` in `data`. Each preview returned `{"status":"dry_run","matches":[]}`. All calls exited 0 and the initial misses left the memory directory absent. After creating a note, confirmed deletion returned its one full ID and the persisted graph had zero nodes.

The new wire regression on unchanged product code exited **101**, with actual `"deleted"` and expected `"not_found"`:

```sh
cargo test --locked -p repolens-cli --test memory_e2e_test forget_reports_confirmed_misses_without_writing -- --exact
```

## RepoLens contribution

In a separate clean checkout at the base revision, all three commands exited 0:

```sh
repolens scan --root .
repolens init --root .
repolens brief --root . --task 'Fix MCP forget_insight reporting deleted when the final deletion count is zero' --stdout
```

The scan included 422 files. Init drafted nine constraints, including seven CI commands. The brief pointed to the handler, shared lookup and memory tests already named in the handoff. It also pointed to `lib.rs`, the CLI wire tests, and the two workflow files. The response contract above comes from source searches, reading those files and calling MCP. The brief supplied navigation. This guided run provides no independent discovery or comparative performance measurement.
