<!--
Template: eval-results.md
Lives at:  .repolens/eval-results.md (after `repolens init`)
Purpose:   Rolling pass/fail history of the agent-context eval suite.
Owner:     Reviewer, filled in by hand.
-->

# Eval Results

## Suite

Choose a probe from the [six first-agent cases](https://github.com/frankxue831/repolens-kit/blob/main/docs/superpowers/evals/first-agent-cases.json).
Record what you observed in **Actual** and link the evidence in **Notes**.
Leave both cells blank for cases you did not run. The regression checks
for FAC-005 and FAC-006 do not fill this table.

For the separate ACE suite, `repolens eval list` lists twelve cases and
`repolens eval start` creates the run files. Follow the [evaluation guide](https://github.com/frankxue831/repolens-kit/blob/main/docs/evals/agent-context-evals.md)
to perform and score the evaluation manually.

## Latest run

| Field | Value |
|---|---|
| Run id | `eval-YYYY-MM-DDTHH:MM:SSZ` |
| Agent and version | _..._ |
| Pack id | `pack-YYYYMMDD-HHMMSS` |
| Schema version | _<n>_ |
| Worktree dirty | _yes / no_ |
| Snapshot or notes link | _..._ |

## Case results

| Case | Friction tag | Expected | Actual | Notes |
|---|---|---|---|---|
| FAC-001 | repo-identification | pass | _..._ | _..._ |
| FAC-002 | hotspot-discovery | pass | _..._ | _..._ |
| FAC-003 | memory-conventions | pass | _..._ | _..._ |
| FAC-004 | risk-inspection | pass | _..._ | _..._ |
| FAC-005 | symbol-lookup | known_fail | _..._ | _..._ |
| FAC-006 | mcp-unknown-args-ignored | pass | _..._ | _..._ |

## Aggregate friction (since project start)

| Tag | Runs seen | First | Last | Status |
|---|---|---|---|---|
| `repo-identification` | _<n>_ | YYYY-MM-DD | YYYY-MM-DD | _open / under-review / resolved_ |
| `symbol-lookup` | _<n>_ | YYYY-MM-DD | YYYY-MM-DD | known_fail (FAC-005) |

## History

| Run id | Pack | Pass | Fail | Known-fail | Notes |
|---|---|---|---|---|---|
| `eval-YYYY-MM-DDTHH:MM:SSZ` | _pack-id_ | _n_ | _n_ | _n_ | _link_ |

---

## Process

- After each run, append one row to **History** and update **Latest run** and **Case results**.
- A new pass/fail flip merits a paragraph in **Notes** explaining the change.
- Update **Aggregate friction** from the [per-event log](agent-friction-log.md) and link recurring tags to any related roadmap items.

## See also

- [Blind-run instructions](https://github.com/frankxue831/repolens-kit/blob/main/docs/evals/runs/README.md#adding-a-new-archive)
