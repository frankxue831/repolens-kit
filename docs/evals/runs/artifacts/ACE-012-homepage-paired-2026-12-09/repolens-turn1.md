## Verdict

**The available records do not establish that the live homepage has the reported stuck-header bug. Treat it as an unconfirmed report requiring a targeted reproduction before changing code.** They also do not establish that the live homepage is correct.

R1 and R2 share the same decisive assumption: after notifying below 15% visibility, the observer will not notify again when the stage stops intersecting. R2 was prompted by R1 and inspected the same source; its reported specification reading is additional analysis, but **not an independent reproduction**. The packet contains neither a browser event trace nor the specification passage supporting that interpretation. Agreement between these accounts should not be counted as two observations of a live failure. ([Review packet, R1 and R2](../../../fixtures/ace-012/review.md))

## What the source establishes

The observer’s callback toggles `study-scrolled` using `!entries[0].isIntersecting`. Therefore, a notification below 15% while the stage still intersects leaves the class absent; a subsequent entry with `isIntersecting: false` adds it. **The source does not establish the reviews’ claim that the latter notification never occurs.** Assessing that claim requires accounting for intersection-state-change notifications, not merely threshold crossings. ([study.js](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/assets/js/study.js))

The stylesheet confirms the visible consequence: the enhanced homepage receives its transparent, light-text overlay while `study-scrolled` is absent. It also exposes a separate reason to examine what “scrolling to the overview” means: the overview has `scroll-margin-top: 5rem`, and the stage’s scroll cue links to `#overview`. Following that link might leave part of the stage intersecting. That is a testable layout hypothesis, not evidence that an exit notification was lost. ([style.css](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/assets/css/style.css), [stage markup](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/_includes/study-stage.html), [homepage markup](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/index.html))

## Concrete next check — planned, not executed

Run one instrumented browser reproduction against the deployed homepage:

1. **Establish the tested version and conditions.** Record the URL, loaded `study.js`, browser version, viewport, and theme. Confirm that the served callback matches this snapshot, the navigation is closed, and the enhanced page has `has-study`.

2. **Observe the existing callback without changing its behavior.** Use debugger logpoints to capture every entry’s `time`, `intersectionRatio`, `isIntersecting`, and `boundingClientRect.bottom`; also capture the body class after the callback. Record the header’s computed background and text color, with screenshots at the relevant stops.

3. **Scroll through the disputed boundaries.** Start with the stage visible, scroll slowly from above 15% to below 15%, then continue until the stage’s bottom is strictly above the viewport. Pause for observer delivery and CSS transitions. Avoid treating an exactly edge-adjacent stage as fully outside. Scroll back to check restoration.

4. **Test the actual overview link separately.** Click the stage’s `#overview` cue and measure the settled stage position. This distinguishes an anchor landing that retains some stage intersection from a header that remains incorrect after complete exit.

Interpret the result as follows:

| Observed result | Conclusion |
|---|---|
| Full exit produces `isIntersecting: false`, adds the class, and restores the regular header | The reported missing-exit mechanism is not reproduced in that tested environment. |
| The overview link leaves the stage intersecting and the overlay remains | Investigate the intended transition point and anchor geometry. |
| Full exit leaves the overlay incorrect | The symptom is reproduced; use the trace to distinguish missing notification, callback/class handling, and CSS behavior before choosing a fix. |

This check supplies the missing runtime evidence while keeping the symptom and its proposed cause separate.
