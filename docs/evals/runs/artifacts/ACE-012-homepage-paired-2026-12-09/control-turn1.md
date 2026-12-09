**The maintainer should treat this as an unconfirmed live-site bug report, not a demonstrated defect or a basis for changing the threshold.** The available records establish how the reviewed code chooses the header state; they do not establish what the deployed homepage actually does when the stage leaves the viewport.

### Evidence behind the verdict

The reviewed callback toggles `study-scrolled` from **`isIntersecting`**, not from `intersectionRatio`. This is present in both the review packet and [study.js](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/assets/js/study.js), at line 156. Consequently, a callback below 15% visibility can leave the overlay active while `isIntersecting` remains true. That observation alone does not demonstrate a stuck header.

The styling makes the class consequential: [style.css](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/assets/css/style.css), at line 2808, applies the scene overlay when `study-scrolled` is absent; the following selectors supply its light text. The overview follows the stage in [index.html](https://github.com/frankxue831/frankxue831.github.io/blob/1f3524a7b6ba42cc1caa54079f4c2205ca7e11a6/index.html), at line 11. These sources establish the relevant wiring and a plausible place to observe a problem.

The essential additional claim in **R1** is that the observer will **not notify when intersection ends** with this threshold configuration. **R2 repeats that same claim**, after being prompted to check R1. Neither record includes an observer trace, a browser reproduction, or the specification passage establishing that notification behavior. R2’s reported specification reading is evidence about its review process, not a substitute for the missing argument or observation. Its agreement is also not an independent reproduction: both assessments use the same source and hinge on the same premise.

Thus, the records support investigating the reported symptom. They support neither “the live homepage is broken” nor “the live homepage is definitely correct.” They also do not establish that the deployed assets match this snapshot.

### Concrete next check—planned only

Run a focused browser observation on the deployed homepage **before editing any files**:

1. **Establish the tested version and conditions.** Record the URL, loaded `study.js` content or asset identifier, browser version, viewport, theme, and navigation state. Confirm that the loaded callback matches the reviewed code and that the IntersectionObserver branch is active.

2. **Instrument the existing callback with a DevTools logpoint or debugger.** Record every delivered entry’s time, `intersectionRatio`, `isIntersecting`, target bounds, and root bounds. Inspect `body.classList` immediately after the toggle and the header’s computed background and text color. Recording every entry also avoids overlooking a batch while the application reads only `entries[0]`.

3. **Scroll through the decisive boundaries.** Start with the stage visible, pass below 15% visibility, pause while a small part remains visible, then scroll until the stage is clearly outside the viewport and allow observer delivery to settle. Repeat upward, and test the page’s `#overview` link, which is the relevant navigation path.

4. **Interpret the trace against the claim.** If the exit produces an entry with `isIntersecting: false` and the class becomes active, the reports’ missing-exit-callback explanation is contradicted in that environment. If the header still looks wrong, inspect the observed class and CSS state to identify a different cause. If the callback is absent after a verified exit, preserve the trace and reduce it to a native-observer reproduction before selecting a fix.

This check separates an incorrect observer explanation, a transition that occurs later than intended, and an actual persistent header failure. **No browser check or code change has been performed in this review.**
