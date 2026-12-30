# ICELINES USAGE pilot

## 100 public hockey questions

[The bank](questions.csv) contains 100 distinct public threads selected on
2026-12-29. It includes 98 Sports Stack Exchange question titles from the
`ice-hockey` and `nhl` tag results, plus two paraphrased Reddit prompts.
The Stack Exchange rows retain the original title, source link, author,
author URL when available, publication date, and source license. The API
pool was ranked by votes before topic selection. This is a curated intake
and does not estimate how often users ask each question.

The screening column identifies analytics and methodology candidates,
questions requiring other data, and questions about rules, equipment, or
play. These are intake notes. The pilot adapts HK-001 to a single shared
regular season and checks the workbench entry point. HK-002, about fantasy
availability, stays in the bank for a future task with a fixed mock roster.
[Titles and attribution](questions.csv) · [Stack Exchange licensing](https://stackoverflow.com/help/licensing)

## Frozen baseline

This is a scripted browser study with four fictional profiles and two
assignments per profile. It checks initial landing-page visibility of a
direct workbench link, then separately checks correct historical numbers
from the direct workbench route. The second route is guided. The panel
varies viewport and profile description. It does not measure human
discovery or keyboard operability.

The expected 1988–89 regular-season rows are Gretzky 168 points in
78 games and Lemieux 199 in 76. Dividing points by games gives about 2.15
and 2.62 respectively. This is the raw scoring rate for one season.
[NHL Records](https://records.nhl.com/records/skater-records/points/skater-most-points-one-season)

[Target identity](target.json) pins the served source revision, shell,
catalog, landing HTML and season package. The runner checks those identities
before and after the browser sessions. The browser runs in fresh contexts
with service workers blocked so saved app state does not alter the baseline.

## Run locally

Install the locked CHARTER `charter-usage` CLI and Playwright Chromium.
Run these from this directory in a separate copy for follow-up work.
Preserve the original plan and evidence before collecting new results.

~~~sh
python run.py prepare
charter-usage freeze template.json > plan.json
python run.py run
charter-usage seal study.json plan.json --baseline observations.json --baseline target.json --baseline questions.csv > receipt.json
charter-usage verify study.json plan.json receipt.json > report.json
~~~

## Baseline results

| Measure | Result |
| --- | --- |
| Direct workbench link visible from the landing page | 0 of 4 scripted viewports |
| Historical task completed from the direct workbench URL | 4 of 4 scripted viewports |
| Correct points and games among the completed historical checks | 4 of 4 |
| Blocked assignments | 0 of 8 |

The key improvement target is a visible workbench entry point on the
landing page. Keep the 1988–89 fixture as the correctness control on
retest. A separate study can test whether visitors find that entry point
without being told its label. The fixed scoring rubric produced synthetic
NPS of −100 for discovery and +100 for the guided historical task. All
eight ratings retain a modeled reason. These values rest entirely on the
rubric.

USAGE matched the frozen plan and verified three retained artifacts:
the [observations](observations.json), [target identity](target.json) and
[question bank](questions.csv). The [report](report.json) and
[receipt](receipt.json) preserve the baseline. Retest is pending.

## All 100 questions

[Question-by-question scorecard](audit/results.csv) ·
[Frozen answer criteria](audit/rubric.csv) ·
[Search and browser evidence](audit/results.json) ·
[Verified USAGE report](audit/report.json)

The full audit ran all 100 question IDs against 162 user-facing sections
in the published search index and joined the retained browser probes where
applicable. It excluded development plans and specs. Search matches are
navigation evidence. A complete answer requires the question-specific
evidence in the rubric. The workbench currently exposes navigation,
filters and data views, so the study assessed those surfaces and the public
help index. Native CLI feature coverage and exhaustive manual navigation
are outside this score.

| Verdict | Questions |
| --- | ---: |
| Full answer verified | 0 |
| Related evidence or a partial answer verified | 3 |
| Full answer not demonstrated on the sampled surfaces | 67 |
| Outside the analytics scope of this pilot | 30 |

The 67 unresolved questions include 43 needing a definition, method or
rule explanation and 24 needing additional event-level data or historical
aggregation. Those groups express what the questions need. They are not
claims that every gap belongs on the product roadmap. The full evaluation
was a search-plus-evidence audit. The [browser follow-up](coverage/observations.json)
was a separate set of six targeted checks at two viewport widths.

- Both viewport runs found source and season metadata. This gives HK-018 a
  partial answer because the question asks for official stat-collection
  guidelines.
- Neither viewport listed the 1983–84 package needed for the chosen peak
  comparison. The earlier guided browser test verified the 1988–89 rows.
- The tested combined fantasy filter returned zero rows and the table did
  not expose the category columns. That probe does not establish that
  separate category filters fail. The product did not demonstrate
  league-specific availability during the pilot.
- The expanded visible workbench guidance did not establish complete
  answers for plus/minus, penalty-shot goalie accounting, or PDO.
- The browser follow-up passed 2 of 12 narrow checks. The 100-question
  audit uses no recommendation ratings.

### Candidate additions and acceptance checks

| Order | Product addition | Reuse this evidence |
| --- | --- | --- |
| 1 | A plainly labeled **Open hockey workbench** link on the public landing page, plus links into the comparison and rankings tasks. | Rerun the four landing-page checks and keep the guided 1988–89 numbers as a correctness control. |
| 2 | A searchable **Stats and sources** reference linked beside column headings. Start with plus/minus, goalie rate accounting, PDO, and official stat-collection links. | Give HK-004, HK-005, HK-018 and HK-023 complete, sourced answers. Check each answer separately with the frozen rubric. |
| 3 | A **historical comparison** that puts season, games played, points per game and the raw/adjusted distinction beside the result. State the earliest available season and identify missing requested seasons. | Retain 1988–89 as the positive control. For HK-001, require the 1983–84 and 1992–93 records before presenting both scoring peaks. |
| 4 | A **fantasy category finder** with inspectable hits, blocks and shots, a date range, and optional roster import. | Give HK-002 a public shortlist and check availability separately against a fixed mock roster. |
| 5 | Pilot a small **game-event explorer** before adding more history. | Test a single event-backed question, such as HK-009 on goal timing, against a pinned play-by-play sample and a known count by period. |

The coverage and audit plans and receipts are retained beside their
reports. Each command is recorded in its study packet. The scorecard records the baseline against the served build. The local
landing-page retest below is a separate result.

## Local usability fixes

The landing page and site generator now expose the existing workbench and
comparison guide. [The paired replay](landing-retest/report.json) replaced
only the landing response with the rebuilt MkDocs page and used the pinned
deployed workbench for the rest of the journey. Four discovery checks
recovered, all four historical correctness checks still passed, and the
link opened League leaders by keyboard on each viewport. The public
publication has not been run.

HK-004 now has a sourced plus/minus answer in the existing Query guide.
[Local browser evidence](plus-minus-local.json) records the definition and
power-play exception at mobile and desktop widths. This is a local answer
candidate pending public retest. [The follow-up map](FOLLOW-UP.md) assigns
all 67 baseline gaps to existing surfaces, documentation or missing inputs.

MkDocs built the landing page and Query guide, and search indexed the
plus/minus heading. The Rust site test build stopped on disk exhaustion.

## Mechanisms and current-season follow-up

The existing guides cover seven original question IDs locally: HK-004,
HK-018, HK-019, HK-023, HK-025, HK-032 and HK-037. The workbench links
to the guides from Sources and methodology. Its same-season comparison
now uses the existing season-label format shared with player history.

[Local verification](mechanisms-local.json) exercised the indexed guide
sections and both workbench links at 390 and 1440 pixels. The comparison
presentation used actual skater rows exported from the pinned published
2025–26 regular-season package. MkDocs and TypeScript compilation passed.
A full local browser build requires a matching WASM package. The cached
package lacks the metadata API required by the current source, so this
check exercised the comparison component with published projections.
Public publication and an end-to-end retest against the 100-question
baseline remain pending. Historical backfills are deferred.

## Goals by period mechanism

For HK-009, the native web report already aggregates the cached NHL
scoring events by period. The game page now links directly to **Goals
by period**. The table names its period and goals columns, explains
P1–P3 and separate event periods, and withholds summary numbers while
play-by-play is unavailable. The Data Sources guide explains how to
load one date and read the result.

The [fixture checker](check_goals_by_period.py) queried the existing
native API after loading the three October 7, 2025 games with
`icelines fetch play-by-play --date 2025-10-07`. All three reports
matched the [NHL Chicago–Florida summary](https://www.nhl.com/scores/htmlreports/20252026/GS020001.HTM),
[NHL Pittsburgh–New York summary](https://www.nhl.com/scores/htmlreports/20252026/GS020002.HTM),
and [NHL Colorado–Los Angeles summary](https://www.nhl.com/scores/htmlreports/20252026/GS020003.HTM).
The [retained evidence](goals-by-period.json) records totals of 4, 4 and
5 for P1, P2 and P3 across that slate. This verifies the period mechanism
on a bounded recent-season sample. A season-level answer still needs
documented game coverage.

The updated native web templates passed `cargo check --locked -p icelines-web`.
The numerical replay used the existing local binary.

## Scoring by strength mechanism

HK-016 exposed a classification error in the October 7 fixture. Two
Pittsburgh goals had NHL situation code `1560` (five visiting skaters,
six home skaters, home goalie absent) and were recorded by the NHL as
even-strength empty-net goals. The prior report treated the visiting
team's lower skater count as a penalty kill. The shared scorer now puts
goalie-absent events in an `empty-net` category and preserves the raw
code. It leaves shootout events outside strength classification.
[NHL Pittsburgh–New York summary](https://www.nhl.com/scores/htmlreports/20252026/GS020002.HTM)

The game page links to Scoring by strength. The table and API explain
that the cached event source supplies goal and shot counts, while
power-play opportunities and time at each strength require separate
source data. This distinction keeps HK-016 open as a rate comparison.
The [data guide](../../../docs/guides/04-data.md#compare-scoring-by-strength)
defines the denominators and the [slate checker](check_goals_by_period.py)
checks both period and strength totals.

The rebuilt native CLI passed the slate replay with the updated HTML.
It returned eight goals in the even-strength bucket, three in power play,
and two in empty net, with the same period totals. Browser checks at
390 and 1440 pixels passed for both the loaded report and an empty cache.
MkDocs indexed the new guide section.

For the same three games, the NHL Game Summary tables supply 18
power-play opportunities and the time played in each strength state.
Joining the observed three power-play goals to those external
denominators gives 16.7% conversion and 5.44 goals per 60 team-minutes
on the power play, versus 2.04 at official even strength. The
even-strength reference includes the two empty-net goals. These are
descriptive results for one slate, and the product API still lacks the
denominators. [Fixture results](goals-by-period.json)
The focused IceLines core scoring suite passed all 13 tests, including the empty-net regression.

## High-sticking frequency

Scores now links to the high-sticking section of the existing scoring
report for each date. The report gives calls, completed cached games,
and calls per game. The shared parser counts each high-sticking penalty
event once, including double minors. A payload needs a final state,
the three regulation period-end records, a game-end record, and
classifiable penalty descriptions. The loader also checks game and date.

The rebuilt native app reported **one call in three completed cached
games (0.33 per game)** on October 7, 2025. The figures agree with the
official penalty summaries; Chicago–Florida had the only call of the
three games. Mobile and desktop checks verified the result and the
unavailable message with an empty cache. MkDocs indexed the new guide
section. The denominator covers the cached sample. A full-season rate
needs verified schedule and cache coverage.
[NHL Chicago–Florida summary](https://www.nhl.com/scores/htmlreports/20252026/GS020001.HTM)
· [NHL Pittsburgh–New York summary](https://www.nhl.com/scores/htmlreports/20252026/GS020002.HTM)
· [NHL Colorado–Los Angeles summary](https://www.nhl.com/scores/htmlreports/20252026/GS020003.HTM)
· [Fixture results](goals-by-period.json)

## Three goals on three shots

Scores links to the existing date report for HK-010. IceLines reuses
the cached NHL box-score parser and checks final game state, game/date
identity, and the goals and shots-on-goal fields for both teams. The
report lists qualifying skaters and the covered game count. A date
with no eligible box scores reports unavailable, while a covered date
can legitimately finish with zero matches.

The October 23, 2025 replay checked 12 box scores and found Taylor
Raddysh as the lone match. The same game supplied a negative control:
Macklin Celebrini scored three times on five shots. October 7 supplied
a second control with zero matches across three covered games.
[NHL event summary](https://www.nhl.com/scores/htmlreports/20252026/ES020116.HTM)
· [Retained date results](goals-by-period.json)

The [guide](../../../docs/guides/04-data.md#find-three-goals-on-three-shots)
and JSON endpoint describe one date's cached box scores. An all-time
answer requires verified schedule and box-score coverage for the time
range being claimed. That wider result remains out of this slice.

The rebuilt native API and HTML passed the date replay. Browser checks at
390 and 1440 pixels covered the match, a covered zero, and missing box
scores. MkDocs indexed the guide and git diff --check passed.

## Game-winning goals in regulation

Scores now links to the date report for HK-015. The shared scorer uses
the NHL definition: the winning team's goal at one above the opponent's
final score. The loader only supplies a final score from a completed
regulation feed. The scorer reconciles each goal with the running score
and requires the sequence to reach the final score. Games with overtime,
shootouts, or unreconciled scoring stay outside this count.

The rebuilt app matched the official October 7, 2025 summaries. Pittsburgh's
winner was in the first period, Colorado's in the second, and Florida's in
the third. The cached slate therefore tied at one per period. The report
gives the sample size and its period counts. A season-wide answer still
needs verified schedule and play-by-play coverage.
[NHL definition](https://www.nhl.com/info/hockey-glossary)
· [Fixture results](goals-by-period.json)

The native API and HTML replay passed. Browser checks at 390 and 1440
pixels verified the three-way tie and the missing-cache state. A copied
cache control marked one game as overtime and removed a goal score from
another. Only the valid game's second-period winner remained. MkDocs
indexed the new guide section.

The API also matched each official winner's period when tested with
each game's cached play-by-play in isolation.

## Natural hat tricks in one period

Scores links to the dated report for HK-022. The report checks the
validated scoring sequence for three consecutive goals by the same
player within one period. Its denominator covers completed regulation
games with a scorer ID for every goal.

The local API and HTML replay found Brady Tkachuk's second-period natural
hat trick on October 13, 2026, across 13 eligible games. The October 7,
2025 fixture showed zero matches across three games. The guide is
searchable in the local MkDocs build. Broader frequency estimates need
verified coverage across dates.
[NHL recap](https://www.nhl.com/news/florida-panthers-columbus-blue-jackets-game-recap-october-13-2026)
· [Fixture results](goals-by-period.json)

## Plus/minus in a single game

The Data Sources guide documents the existing route from a dated
three-shot hat-trick match to its game box score. The October 23, 2025
replay checked the box-score link and verified that Taylor Raddysh's
three-goal line showed plus/minus of +2, matching the NHL Event Summary.
This is a recent fixture for the HK-012 workflow. The original question
asks about a different game.
[NHL event summary](https://www.nhl.com/scores/htmlreports/20252026/ES020116.HTM)
· [Fixture results](goals-by-period.json)

## Score after each goal

The game page links directly to Event detail in its scoring report.
The table displays the recorded score after each goal, away team
first. Rows without a goal score show a dash.

The HK-042 fixture uses Colorado at Vegas on May 24, 2026. Colorado
scored the first three goals. Vegas tied the game in the second
period and won 5–3. The replay compares all eight score changes
with the NHL game summary. The original question asks about a
five-goal deficit.
[NHL game summary](https://www.nhl.com/scores/htmlreports/20252026/GS030323.HTM)
· [Fixture results](goals-by-period.json)

## Gaps between shots on goal

The game scoring report uses the cached shot and goal timestamps to
show each team's largest interval between consecutive shots on goal
in regulation. The clock excludes intermissions. The measure starts
and ends on a shot, so it excludes time before the first shot and
after the last shot.

The HK-020 fixture uses Ottawa at Carolina on April 18, 2026.
Ottawa went 15:15 between shots in the second period. Carolina went
14:27 between a second-period shot and its next shot in the third.
The replay checks both endpoints and the rendered durations.
[NHL play-by-play](https://www.nhl.com/scores/htmlreports/20252026/PL030131.HTM)
· [Fixture results](goals-by-period.json)
