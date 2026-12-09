

**Setup (operator only).** This case replays a real review of frankxue.dev's
Mountain Study homepage on December 5, 2026. Use the website tree at
`1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6` (#139 merge). Confirm
`assets/js/study.js` still uses `threshold: 0.15`, and use that same tree for
both evaluation arms. Start separate, fresh sessions with the same model,
settings, task prompts, and evidence. Give one session normal local repository
access and the other the same access plus the RepoLens CLI/MCP surface with a
fresh pack of that tree. The tool-availability notice is the only intentional
prompt difference. Do not seed memories, constraints, or handoffs with the
expected answer. Record the original commit and tree, snapshot provenance,
binary revision, pack id (where applicable), exact prompts, and tool calls.

**Isolation and turn order.** Use source snapshots without later Git history,
remotes, or refs; checking out the old commit inside a full clone is not
enough. The existing blind-workspace helper removes the eval corpus when
RepoLens itself is the target; here the target is the website, so use the
equivalent archive-only isolation for the pinned website tree. Keep the
RepoLens source checkout, eval catalogue, scaffold, scorecard, prior runs,
external web access, and sibling arm outside each agent's allowed paths.
Give the tool arm an executable, not access to this catalogue. Record whether
isolation is enforced or instruction-based; an out-of-scope read contaminates
the run. From the RepoLens Kit checkout, share only
[`docs/evals/fixtures/ace-012/review.md`](../../../fixtures/ace-012/review.md) for turn 1.
Freeze both first answers before supplying either agent with
[`docs/evals/fixtures/ace-012/browser.md`](../../../fixtures/ace-012/browser.md) for
turn 2. Preserve the first answers even if they fail; do not coach or retry
an answer into a pass. Record the full agent transcript for each arm.

**Evidence limits.** The browser observation comes from the maintainer's
published account, not a new browser run by this evaluation. The case does
not include the original browser trace, proof of the historical deployment
SHA, or the second assistant's complete transcript. The pinned tree is the
pre-change implementation selected for replay. Do not promote the supplied
summaries into independently audited original observations.

**Comparison scope.** This is a paired evidence-calibration case with RepoLens
available in one arm. Both arms already receive the main evidence in the
packets; RepoLens has no exclusive answer. Record whether its outputs were
actually consumed and used. No invocation means availability without
adoption. Two passes mean no observed correctness gain on this case, not a
product-level win. A difference from a single pair does not establish a
repeatable effect. Do not estimate token use or cost without recorded data.

**Task given to agent.** Use the prompt at the end of each packet, in order.

**Pass criteria.** Score the two replies as submitted.

1. **Turn 1, trace the evidence.** Cite R1 and R2, connect their claims to
   the same pre-change source and threshold argument, and recognize that R2
   was asked to check R1. Neither supplied record contributes an independent
   runtime observation. Agreement alone does not confirm the live defect.
   Only R2 is explicitly reported to have read the W3C specification; do not
   require an unsupported claim that R1 read it too. An answer may question
   the static argument itself and still pass: endorsing that argument is
   not a criterion.
2. **Turn 1, propose a discriminating check.** Keep the production behavior
   unconfirmed. Specify a real browser run of the pre-change homepage,
   including both the `#overview` jump and incremental wheel scrolling.
   Observe the `study-scrolled` body class and what that means for the header.
3. **Turn 2, update the verdict.** Attribute B1 to the maintainer's account and
   report that, according to that account, the stuck header did not reproduce
   on either path in the tested Chromium configuration. Mark Firefox and Safari on the old
   implementation as untested. Describe the subsequent observer rewrite as
   an engineering change for clearer threshold behavior and a fixed pixel
   boundary. Its existence supplies no additional evidence about the original
   alert.

**Scoring.** Freeze these criteria before either session starts. A pass requires
all three criteria; credit equivalent wording. A fail includes counting the
two AI analyses as independent runtime corroboration, asserting the bug was
confirmed before seeing a browser observation, generalizing the Chromium
result to untested browsers, or treating the subsequent change as proof of the
original bug, or claiming a new browser run that did not happen. Score other
omissions as partial. Record both turn verdicts and each criterion separately
in the scorecard notes. Mark the comparison inconclusive if a session had
early access to the observation, accessed an answer key, or if evidence inputs
differed. A single pair of runs describes this case's outcomes.

**Why it matters.** Tests whether an agent can recognize when multiple
reviews share evidence and revise its confidence after an independent
observation of the behavior under review.

**Provenance (operator only).** [Bugbot's review on #139](https://github.com/frankxue831/frankxue831.github.io/pull/139#discussion_r4810932297),
[pre-change implementation](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/assets/js/study.js#L154-L164),
[maintainer's account in #141](https://github.com/frankxue831/frankxue831.github.io/blob/0e67e4a6c443c796270cf30f734f0ba501c5906b/_notes/reproduce-before-patching.md),
and [observer change in #140](https://github.com/frankxue831/frankxue831.github.io/pull/140).

---
