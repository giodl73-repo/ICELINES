# ICELINES player profile acceptance

ICELINES computes source-aware hockey profiles. The RINKCRAFT public preview
opens captured player-season records. The CLI computes profiles from the
available native sources. See the [stat-profile contract](design/specs/rinkcraft-stat-profile.md)
and the [preview delivery contract](design/specs/rinkcraft-public-preview.md).

| Requirement | Fixture and steps | Expected outcome | Observed outcome and evidence |
| --- | --- | --- | --- |
| One useful task | Open the README's MacKinnon preview link at 390 CSS pixels. Switch from 2024–25 to 2023–24 and back. | The card and URL identify the selected season. Returning restores the original card. | Both seasons displayed for Nathan MacKinnon. The season URL changed and the original profile text returned on restoration. |
| One failure and recovery | Enter a player search with no matches, then clear it. Run the locked native profile test for a reversed season window. | The picker reports zero matches and clearing restores the named profile. The native command rejects the reversed window. | The picker reported zero matches and recovered MacKinnon's profile. The native regression asserted the nonzero exit and first-season diagnostic. |
| Native evidence scope | Run the locked profile integration tests. | The historical goalie request returns one playoff row for the requested season. | The historical fixture returned one goalie row in the playoff timeline. |

From the repository root, replay the native and browser checks:

    cargo test --locked -p icelines-cli --test rinkcraft_profile
    cd icelines-browser
    npm ci
    npx --no-install tsc
    node --test tests/rinkcraft-preview.test.mjs tests/rinkcraft-observations.test.mjs tests/rinkcraft-sheet.test.mjs tests/rinkcraft-profile.test.mjs

Tested revision: `0c5d257fb2f40fa5122894de77343034897df5f5`.
Reviewer and review date: Automated portfolio verification, 2026-12-15.
Environment: Windows, Chromium through Playwright, Node 24.16.0.
Decision and open evidence: The two native profile tests, 48 browser-unit
tests, and live mobile preview journey passed. The replay covers the
preview's displayed selection and native command behavior. The deployment
build and capture parity are outside this replay.
