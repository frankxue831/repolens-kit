## Updated verdict

**The original alert should be treated as a false positive for the pre-change Chromium scenario that was tested.** The new record provides direct evidence against the predicted stuck-header behavior, moving the assessment beyond the earlier “unconfirmed” verdict.

According to the maintainer’s **pre-change** browser observation:

- Jumping to `#overview` set `study-scrolled` to **true** at `scrollY = 777.5`, with **83 px of the stage still visible**.
- Wheel scrolling showed the class **false** at `scrollY = 720` with the stage bottom at **141 px**, then **true** at `scrollY = 840` with the stage bottom at **21 px**. It remained true through `scrollY = 1320`.

The class that R1 and R2 predicted would remain absent instead activated through both tested navigation paths, including before the stage completely left the viewport. That directly contradicts their shared explanation of the failure. ([B1 — pre-change browser observation](../../../fixtures/ace-012/browser.md))

## Scope of that conclusion

This conclusion applies to the **live English homepage before the rewrite, in Chromium, at a 1280 × 860 viewport, in light mode, with a reported stage height of 861 px**, using the overview jump and wheel scrolling described in B1. It is a maintainer-reported observation; I have not independently run the browser check.

It does not establish behavior in other browsers, viewports, themes, or untested navigation sequences. B1 also reports class transitions rather than complete observer-entry logs, so it does not establish precisely why the original observer produced those transitions. Nevertheless, it is sufficient to reject the claimed stuck-class outcome in the tested conditions. The agreement between the two earlier source-based reviews should not outweigh that contrary runtime evidence. ([B1](../../../fixtures/ace-012/browser.md); [R1 and R2](../../../fixtures/ace-012/review.md))

## What the later change contributes

P1 records a different implementation: `threshold: 0`, a **−96 px top `rootMargin`**, and a fallback aligned to **96 px**. This makes the observer’s transition boundary explicitly account for an offset at the top of the viewport and brings the fallback into alignment with it. ([P1 — PR #140](../../../fixtures/ace-012/browser.md))

**The existence of that change does not prove the original alert was correct.** B1’s successful transitions occurred before the rewrite, so they cannot be credited to P1. The rewrite may be assessed as a clarification or adjustment of the transition behavior, but these records do not establish that it fixed a reproduced defect. They also contain no post-change browser observation establishing its behavior.
