# Follow-up record

## B1 — Pre-change browser observation (maintainer's account)

The live English homepage was tested before the observer rewrite. Chromium
used a 1280 × 860 viewport in light mode. The stage height was 861 px.

| Action | Reported observation |
|---|---|
| Jump to `#overview` | At `scrollY = 777.5`, 83 px of the stage remained visible and `study-scrolled` flipped to true. |
| Scroll down with the wheel | At step 6 (`scrollY = 720`, stage bottom 141 px), `study-scrolled` was false. At step 7 (`scrollY = 840`, stage bottom 21 px), it flipped to true, and remained true through `scrollY = 1320`. |

The maintainer recorded the test on Chromium only for the pre-change observer.

## P1 — Subsequent change (PR #140)

The observer was updated to use `threshold: 0` with a `-96px` top
`rootMargin`. The scroll fallback was aligned to a 96 px threshold.

## Task

Update your verdict on the original alert in light of these records. Cite
the observation that supports your conclusion, state its scope, and explain
what the later change contributes to the assessment.
