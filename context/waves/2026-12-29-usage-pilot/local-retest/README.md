# Local replay of the 100-question ICELINES audit

The replay keeps the published audit’s question bank, assignments, and
answer criteria. It uses a locally built MkDocs site with the workbench
staged alongside it, and a fresh native scoring fixture. The [published
audit](../audit/results.csv) is the comparison run.

| Verdict | Published baseline | Local replay |
| --- | ---: | ---: |
| Answered | 0 | 23 |
| Partial | 3 | 27 |
| Not demonstrated | 67 | 20 |
| Outside scope | 30 | 30 |

Each question was entered verbatim into site search at the assigned phone
or desktop width. The replay retains the first five returned links.
Answer verdicts come from reviewed evidence routes and the frozen
criteria. A known route can qualify as a complete answer even when
that exact section was missing from search. No participant took part,
and this single-query check does not measure how users reformulate.

Only 7 of 23 complete answers and 3 of 27 partial answers appeared as
the exact evidence section in the first five results. Among the 52
questions with a retained evidence route, 42 required a route outside
those results. An evidence section absent from the first five can still
be reachable from a related result or the site navigation. Examples
include plus/minus, NHL tiebreakers, and whether a team can decline a
penalty.

The six existing workbench probes ran at both widths. Source tracing
passed at both widths. Peak coverage, fantasy categories, and the
three in-workbench methodology probes did not pass. The external help
links and the content at their destinations are separate checks.

The 70 in-scope rows carry synthetic recommendation ratings and comments.
The fixed diagnostic scoring produced **−18.6 synthetic NPS** from
7 promoters, 43 passives, and 20 detractors. A one-point shift down or
up changed it to −67.1 or +4.3 respectively. The published baseline
contains no comparable NPS measurement.

## Search follow-up

The search configuration now splits punctuation and balances title
matches with section text. The MkDocs hook adds hockey search terms
to existing guide sections and lowers the weight of VTRACE records.
It retains the records in the index for targeted technical searches.

Rerunning the original wording moved complete-answer sections in the
top five from **7 of 23 to 21 of 23**. Across all 52 reviewed evidence
routes, the count went from **10 to 28**, then to **31** after the
worked examples for illegal sticks, goalie puck freezing, and pucks
going directly out from a draw. Those three sections all ranked second
for their original questions, and the last pass retained every top-five
hit from the original replay. The comparison keeps the earlier content
verdicts. In particular, the stick example explains enforcement while
the date and teams for the most recent call remain unverified.
The four separate team, rules, methodology and technical queries also
returned their expected sections in the top five.

The [search comparison](search-comparison.json) retains query-level
results. For a new staged build, run
`python -B compare_search.py STAGED_SITE` from this directory.
The original answer verdicts remain the comparison rubric for this
search-only experiment.

## Replay

Build MkDocs and use `scripts/stage-browser-pages.py` to compose the
local site with a built workbench. Run the native
`check_goals_by_period.py --check-html` fixture with the ICELINES binary
and local NHL data cache. Then run these commands from this directory
with Playwright Chromium, Beautiful Soup and `charter-usage` available.

~~~sh
python -B replay.py prepare STAGED_SITE
charter-usage freeze template.json > plan.json
python -B replay.py run STAGED_SITE
charter-usage seal study.json plan.json --baseline baseline-results.json --retest target.json --retest review.txt --retest replay.py --retest results.json --retest results.csv > receipt.json
charter-usage verify study.json plan.json receipt.json > report.json
~~~

The local plan retains the baseline task text, assignments and revision.
It freezes added reader-profile and rating metadata for this replay.
The original audit receipt also verified independently.

[Question scorecard](results.csv) · [Browser observations](results.json)
· [CHARTER verification and ratings](report.json)
