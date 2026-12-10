**The original alert should now be classified as a false positive for the tested pre-change homepage behavior.** B1 supplies affirmative evidence that the original observer switched the header state and kept it switched while scrolling into the overview. That contradicts the stuck-overlay behavior predicted by R1 and repeated by R2.

### Evidence supporting the updated verdict

Two observations in **B1, the maintainer’s pre-change browser account**, support this conclusion:

| Interaction | Reported result | Implication |
|---|---|---|
| Jump to `#overview` | At `scrollY = 777.5`, with 83 px of the stage still visible, `study-scrolled` became true. | The original code performed the header-state transition on the navigation path identified in the alert. |
| Scroll down with the wheel | The class was false at `scrollY = 720`, with the stage bottom at 141 px. It became true at `scrollY = 840`, with 21 px remaining, and stayed true through `scrollY = 1320`. | The header state switched before the stage fully disappeared and remained switched after it had left the viewport. |

The reviewed callback controls this class through `!entries[0].isIntersecting` ([study.js](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/assets/js/study.js), line 156). R1 and R2 predicted that the class would fail to activate because the necessary callback would never arrive. B1 reports the class activating during both tested interactions. Their shared explanation therefore does not describe the observed execution.

### Scope of the conclusion

This verdict applies to the **live English homepage before the rewrite, in Chromium, at a 1280 × 860 viewport, in light mode, with an 861 px stage**, using the anchor jump and wheel-scroll paths recorded in B1.

B1 is the maintainer’s reported observation, not a browser run performed during this review. It establishes the reported class transitions; it does not include a complete callback trace or computed-style capture. It therefore supports rejecting the specific predicted failure under those conditions without establishing behavior across every browser, viewport, or navigation path. The exact observer-internal explanation should not be inferred from this record alone.

### What the later change contributes

**P1** records a subsequent change to `threshold: 0` with a `-96px` top `rootMargin`, plus a fallback aligned to 96 px. This makes the switching boundary explicit in terms of a 96 px top offset and aligns the fallback’s nominal boundary with it.

That can be a useful implementation change. **Its existence does not validate the original alert or demonstrate that PR #140 fixed an observed stuck header.** B1 occurred before the rewrite and already showed the original implementation transitioning successfully. P1 supplies a description of the new behavior’s intended boundary, but no post-change browser results or failing-before/passing-after comparison.

The supported assessment is: **the original alert’s predicted failure was contradicted in the documented pre-change Chromium test; PR #140 subsequently revised the transition boundary and fallback behavior.**
