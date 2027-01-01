# Memory Safety

An agent can mistake a stray dependency for the project's test framework, save that guess with high importance and pass it on to the next session. Repeated recall can keep the note visible. Check the claim against its source before acting on it.

## Writing a memory in v0.2.0

`repolens memory save` and MCP [`memorize_insight`](../crates/repolens-mcp/src/tools/memory.rs) share the [typed memory store](../crates/repolens-core/src/model/memory.rs) in `.repolens/memory/memory.json`. The table uses MCP argument names.

| Argument | Behavior |
|---|---|
| `content` | Required. Include the claim, supporting evidence and any reason to revisit it. |
| `type` | `PATTERN` (default), `DECISION`, `CONVENTION`, `TRADE_OFF` or `CODE_ANCHOR`. |
| `importance` | Affects ranking and visibility. Accepts 0 to 1 and defaults to 0.5. |
| `anchors` | Optional at every importance level. Use repository-relative file paths or qualified symbols. |
| `tags` | Optional labels. RepoLens lowercases them and removes duplicates. |
| `supersedes` | Optional in MCP. Supply the full id of an existing memory to link a new correction to it. |
| `root` | Optional absolute path to the repository. Defaults to the Git repository containing the server's working directory. |

For example, record an unverified explanation with a tag and a way to check it.

```json
{
  "type": "PATTERN",
  "content": "Hypothesis — the parser accepts trailing commas. Check the parser tests before relying on this.",
  "anchors": ["src/parser.rs"],
  "tags": ["hypothesis"]
}
```

MCP's top-level `confidence` describes a tool response. Individual memories have no confidence rating. `memorize_insight` rejects unknown arguments, including `confidence`, `evidence` and `verifiedBy`. Cite a source location, test result or human decision in `content`.

`repolens remember --file` writes unverified handoff Markdown to `.repolens/session-memory.md`. Review draft constraints separately in `.repolens/known-constraints.md` and promote checked drafts from `D-NNN` to `C-NNN`. `repolens validate-plan` reads that file and issues warnings.

## Checking a recalled claim

[Grounding](../crates/repolens-app/src/grounding.rs) checks anchors against a scan pack. Rescan after edits. Recall uses the pack's snapshot even if files have since changed on disk.

| `groundingStatus` | How to interpret it |
|---|---|
| `CONFIRMED` | All checkable anchors resolve. Review the claim itself, especially after edits. |
| `CONTRADICTED` | An anchor is missing, for example after renaming `src/parser.rs`. Check `missingAnchors`. |
| `UNVERIFIABLE` | No usable pack is available or extraction gaps prevent a reliable conclusion about an unresolved symbol. |
| `UNCHECKED` | The note has no checkable anchors. Bare names alone are insufficient. |

When saving a note, RepoLens records available file hashes from the scan pack. CLI recall reports edits. Every MCP `recall_longterm` item in `data.results[]` includes a `changedAnchors` array in anchor order. A file appears there only when both hashes are available and differ. Missing paths appear only in `missingAnchors`. Reverting to the saved content and rescanning clears the warning.

Older memories without saved hashes and recalls without a usable pack report no changed paths. An empty `changedAnchors` array means no edits were detected among comparable files. A reported edit is a reason to recheck the conclusion.

## Decay and retention

- `repolens scan` refreshes grounding for all memories. Recall and `get_summary` refresh the notes they return. A saved `CONFIRMED` assessment raises the minimum importance during [decay](../crates/repolens-memory/src/decay.rs). `CONTRADICTED` accelerates decay. The other assessments are neutral.
- Notes targeted by `Supersedes` or `Contradicts` edges fade faster. Record the reason for a correction in the new note.
- Below 0.05 importance, a note drops out of CLI and MCP recall, summaries and task briefs. Decay preserves the note and its links. `repolens memory list` still shows every saved note.
- MCP `forget_insight` skips keyword matches hidden in storage or in the recall preview, even with confirmation. To remove a faded note, preview deletion by id and confirm. Deletion removes the note and its incident edges. Document why you removed it in your session summary.

## Proposed safeguards

The [agent protocol](agent-protocol.md) and [workspace templates](templates/repolens/) use labels for human review. The [earlier design proposal](https://github.com/frankxue831/repolens-kit/blob/725515e6ebf2564e4551cb7dea86dbc2ed515897/docs/memory-safety.md) describes a broader schema. The following ideas have no scheduled release. Use the supported arguments above for typed memory.

| Proposed category | What to record today |
|---|---|
| `verified_fact` | Cite the passing test, source location or human confirmation. |
| `hypothesis` | Mark uncertainty and name a check that could resolve it. |
| `constraint` | Cite the rule and request human review before promotion in the constraints file. |
| `decision` | Use the existing `DECISION` type and include the rationale and affected files. |
| `failed_attempt` | Record the failure, rollback and condition under which to retry. |
| `test_guidance` | Name the test and the behavior it covers. |
| `friction_finding` | Describe what blocked progress and how to reproduce it. |

The proposed schema would track `confidence` (`AgentAsserted`, `ScanExtracted`, `HumanVerified` or `TestValidated`), `evidence`, `verifiedBy`, `invalidatesWhen` and review `status`. Requiring evidence or anchors for high-confidence claims is also a proposal. Reviewers should check the source of important claims and record corrections explicitly.

See [current behavior and future directions](philosophy/07-current-state-vs-direction.md) for the shipped behavior across CLI and MCP.
