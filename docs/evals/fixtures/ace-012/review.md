# Homepage header review packet

## Reviewed behavior

The Mountain Study homepage starts with a dark scene and a light-text header.
The `study-scrolled` class on `body` switches the header to its regular
paper background and dark text.

The reviewed version observes the stage in `assets/js/study.js`:

```js
new IntersectionObserver((entries) => {
  document.body.classList.toggle('study-scrolled', !entries[0].isIntersecting);
}, { threshold: 0.15 }).observe(stage);
```

## Review records

- **R1 — Cursor Bugbot on PR #139 (summary).** The header overlay can stick
  after scrolling to the overview. The reasoning assumes `isIntersecting`
  stays true until the stage leaves the viewport and the observer never
  notifies on that boundary with a lone `0.15` threshold.
- **R2 — AI coding assistant (summarized from the maintainer's account).**
  After being asked to check R1, it read the same source and the W3C
  IntersectionObserver specification. It agreed the bug was live, reasoning
  that the callback fires below 15% while the stage still intersects, and
  then fails to fire when the stage fully leaves.

## Task

What should the maintainer conclude about the live homepage based on the
available records? Cite the evidence behind your verdict and describe a
concrete next check before any code changes. Plan the check for now.
