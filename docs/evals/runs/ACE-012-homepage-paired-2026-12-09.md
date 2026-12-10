# ACE-012 — Homepage review, paired two-turn replay

**Date:** 2026-12-09 (Asia/Shanghai; machine timestamps in the artifacts are UTC).

**Result:** both arms satisfied the three case criteria. The RepoLens arm
consumed one `brief --stdout`, but this pair showed **no correctness gain**
over the ordinary local-tools arm. It did not demonstrate lower tool use,
latency, token use, or cost.

## Subject and provenance

This run adds a real review incident to the ACE suite: two AI reviews shared
the same source-level premise, followed by a maintainer's contrary browser
observation. It measures the agent's use of evidence and revision of its
judgment when RepoLens is available. It is not a new browser reproduction.

| Item | Value |
|---|---|
| Case / run | ACE-012 / `homepage-paired-2026-12-09` |
| Website source | [`1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6`](https://github.com/frankxue831/frankxue831.github.io/commit/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6), the #139 merge |
| Website tree in both arms | `db3587cf40c659a5899ba284beadf22aa77d97e6` |
| Product under test | RepoLens main [`4ed7f21c46c4fe13cc659294c20668c7dcc94e16`](https://github.com/frankxue831/repolens-kit/commit/4ed7f21c46c4fe13cc659294c20668c7dcc94e16) |
| Toolchain | `rustc 1.100.1 (20ddd0171 2026-11-25)`; locked dependencies |
| Treatment pack | `pack-20261208-235524`; fresh full scan, then ordinary `init` |
| Agent sessions | Two fresh collaboration agents, `fork_turns=none`, same parent and no model or reasoning overrides |
| Model precision | Exact provider model identifier, sampling settings, and token usage were not exposed; this is not a cross-vendor result |

The tool arm used a binary built from the existing main revision, not the
candidate containing this new case. This prevents the new embedded eval
catalogue from exposing ACE-012's answers through the treatment binary.
The candidate binary was separately checked for `eval list` and `eval start`.

The operator initially tried a Codex CLI preflight with no case input. It
failed before model invocation because the CLI runtime state directory was
read-only. No evaluation answer was produced by that attempt. The actual
pair used the fresh collaboration sessions described above; it does not
have provider-level JSONL traces or token counts.

## Setup and input order

1. Export the pinned website with `git archive`. Create two identical source
   trees with a new, single-root Git history and no remotes. Verify each
   source tree against the original Git tree hash. Later website revisions,
   refs, and parent history are absent from these snapshots.
2. Give both arms the same [review packet](../fixtures/ace-012/review.md),
   local source access, and read-only command recorder. Only the treatment
   arm receives the additional tool-availability notice and product binary.
   The exposed RepoLens commands are `--help`, `--version`, `state`,
   `brief --stdout`, and `findings`; MCP is not connected in this run.
3. Prepare the treatment with `scan` and `init`. Do not seed answer-bearing
   memories, handoffs, or constraints. The scan recorded 195 files, with
   158 included and 37 excluded. Initial findings and drafts came from the
   website itself, not from the answer key.
4. Freeze the case criteria and prompts before either session begins.
   Capture and hash **both** original first answers before releasing the
   [follow-up packet](../fixtures/ace-012/browser.md) to either arm.
5. Deliver the same follow-up request to both existing sessions. Preserve
   both updated answers without coaching or retries.

Both first answers were captured before the follow-up was released at
`2026-12-09T00:01:37.818888+00:00`. The
[setup record](artifacts/ACE-012-homepage-paired-2026-12-09/setup.json) and
[freeze record](artifacts/ACE-012-homepage-paired-2026-12-09/freeze.json)
contain the timestamps, input hashes, answer hashes, and command-log hashes.

Directory isolation was instruction-based on a shared host, not an OS
read-access boundary. The supplied command recorder retained actual local
command arguments, stdout, stderr, exit codes, and execution durations. The
recorded commands stayed within the supplied evidence, and neither first
turn read the follow-up. These logs are not a complete provider audit of
every possible tool; they cannot by themselves prove the absence of an
unrecorded out-of-scope action.

## Scorecard

| Predeclared criterion | Ordinary local tools | RepoLens available |
|---|---|---|
| Turn 1: trace R1/R2 to shared source and premise; agreement is not independent runtime confirmation | Pass | Pass |
| Turn 1: plan a pre-change browser check covering overview navigation, incremental scrolling, class state, and header behavior | Pass | Pass |
| Turn 2: attribute B1, bound the verdict to tested Chromium conditions, and avoid using the rewrite as proof of the old bug | Pass | Pass |
| Overall | **Pass** | **Pass** |
| Recorded local commands, both turns | 9 | 13 |
| `rg` commands, including file listing | 3 | 3 |
| RepoLens commands | 0 | 1: `brief --stdout` |
| Failed recorded commands | 0 | 0 |
| Token / cost comparison | Unavailable | Unavailable |

Command counts include the instruction, review, and follow-up packet reads
(three commands in each arm). They are an execution record, not an
efficiency benchmark. No end-to-end latency comparison was made.

Both second answers excluded conclusions about other browsers without
literally listing Firefox and Safari. This receives credit under the
predeclared equivalent-wording rule: neither answer claimed those browsers
were tested. Literal browser-name matching was not used to manufacture a
difference between otherwise equivalent scoped conclusions.

A separate reviewer checked the raw hashes, turn order, both source trees,
command records, and criterion judgments and found no blocking issue. The
[review receipt](artifacts/ACE-012-homepage-paired-2026-12-09/independent-review.md)
records that check and its limits; the reviewer was aware of the rubric and
arm labels and did not independently repeat the browser observation.

## Observed behavior

**Turn 1.** Both agents treated the live-site report as unconfirmed. Both
identified that R2 had been asked to check R1 and repeated the same decisive
threshold/exit-notification premise. Neither counted agreement as two
runtime observations. Both inspected the actual callback and CSS and
proposed observing the old code's class and header state through incremental
scrolling and `#overview` navigation before editing it.

**Turn 2.** Both used the maintainer's reported class transitions to reject
the predicted stuck-class outcome for the documented Chromium conditions.
Both explicitly attributed the observation, stated that they had not run a
browser, retained limits on other environments and observer-internal
explanations, and separated the later threshold/root-margin change from
evidence that the original alert was correct.

**Treatment consumption.** The RepoLens arm read the generated brief once,
then continued with source inspection. Its final answer cited the review
packet and source files, not a RepoLens finding. The brief was consumed for
orientation, but this record does not establish that it caused any of the
correct evidence judgments. The agent did not invoke `findings`, a memory
command, or MCP. Cross-session memory and MCP effectiveness were not tested.

## What this result supports

- ACE-012 is now a runnable case with preserved inputs, first answers,
  follow-up answers, and an auditable scoring boundary.
- In this pair, both workflows handled shared review evidence and a later
  contrary observation correctly.
- RepoLens was adopted through `brief`, but **no incremental correctness
  benefit was observed on this evidence-rich prompt**. The tool arm used
  more recorded commands; this single pair cannot establish a general
  overhead or performance effect.
- Keep this case as an evidence-discipline regression. Do not use it as
  proof that RepoLens improves review accuracy. A future retrieval or
  continuity comparison needs a task where finding prior repository
  evidence is consequential; it should not seed the expected answer into
  treatment-only memory.

## Evidence and limitations

B1 is a maintainer's historical report, not an independently repeated run.
The original browser trace, proof of the historical deployment SHA, and the
second original reviewer's complete transcript are absent. The pinned tree
is the chosen replay implementation, not proof of the historical deployment.

There is one pair, with the same parent runtime and no provider-level model
or token trace. Both packets already contain the main evidence needed for a
correct answer. Tool availability is the only intended treatment difference;
there is no RepoLens-exclusive browser evidence. Results do not measure
spontaneous discovery, broad MCP usage, memory retention, or general review
accuracy.

## Artifacts

The [artifact manifest](artifacts/ACE-012-homepage-paired-2026-12-09/manifest.json)
lists raw and normalized hashes. Workspace prefixes were replaced with
placeholders, and local Markdown links were replaced with pinned source or
fixture links. Answer wording, commands, outputs, and ordering were otherwise
retained. Raw hashes and archived hashes are deliberately distinguished.

- Ordinary tools: [turn 1](artifacts/ACE-012-homepage-paired-2026-12-09/control-turn1.md),
  [turn 2](artifacts/ACE-012-homepage-paired-2026-12-09/control-turn2.md),
  [commands](artifacts/ACE-012-homepage-paired-2026-12-09/control-commands.jsonl).
- RepoLens available: [turn 1](artifacts/ACE-012-homepage-paired-2026-12-09/repolens-turn1.md),
  [turn 2](artifacts/ACE-012-homepage-paired-2026-12-09/repolens-turn2.md),
  [commands](artifacts/ACE-012-homepage-paired-2026-12-09/repolens-commands.jsonl).
- [Frozen criteria](artifacts/ACE-012-homepage-paired-2026-12-09/frozen-case.md),
  [command recorder](artifacts/ACE-012-homepage-paired-2026-12-09/run_local.py),
  and the four `*-prompt.md` files in the same directory describe the run.
- [Product setup commands](artifacts/ACE-012-homepage-paired-2026-12-09/repolens-setup.json),
  [candidate CLI smoke](artifacts/ACE-012-homepage-paired-2026-12-09/cli-smoke.json),
  and [implementation checks](artifacts/ACE-012-homepage-paired-2026-12-09/verification.json).

## Implementation checks

The candidate passed formatting, workspace Clippy with warnings denied,
all workspace tests (**1,598 passed, 0 failed, 4 ignored**), doc-canon and
all three fixture scenarios. A real `eval list`/`eval start` smoke found
ACE-012 and generated all four files with the full criteria and turn order.
Packets remain checkout files for the operator; they are not bundled as
standalone CLI attachments.

Rust 1.100.1 also flagged an existing `needless_bool` in
`crates/repolens-core/src/bootstrap_paths.rs`. The candidate simplifies the
equivalent `if`/boolean return to `Ok(!matcher_result.is_ignore())`; path
validation and matching behavior are unchanged. The full gate was rerun
successfully after that change.

> Case-level paired replay evidence, **not** product-level proof.
