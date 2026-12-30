# ICELINES follow-up for the 67 coverage gaps

Use the original [scorecard](audit/results.csv) as the baseline. Try the
existing UI, documented command and data source before designing a new
feature. If a capability exists, expose it with a link, example or label.
The workbench landing-page link is a discovery fix outside this answer
count. Several definition answers now have local guide evidence. HK-009
and HK-015 have verified one-date samples through the existing scoring
report. Their season-wide coverage remains open. The public score remains the original
baseline until publication and retest.

## Implementation order

Use the 2025–26 regular season for the next validation fixtures. The older
questions remain in the bank as coverage examples. Historical imports and
full-era comparisons are deferred.

- **Presentation.** Use the existing workbench controls and query projections.
  Label the season and game type clearly, and put related methodology links
  next to the workbench source notes.
- **Product documentation.** Maintain sourced explanations in the existing
  Query, Data Sources, and Compare and History guides. Use real field names and
  explain which source and game state a metric uses.
- **Query and data.** For a mechanism the current views cannot demonstrate,
  exercise one current-season slice through the existing parser, cache, and
  query path. Identify the missing filter, aggregation, or exposure before
  introducing code. A missing bracket or event file belongs in data coverage,
  with the supported window visible in the product.
- **Evidence.** Reuse the original question IDs and criteria. Check both that
  people can reach the right view and that its data or explanation answers the
  question.

## Quick wins using current data

| Question | Existing capability | Smallest useful change |
| --- | --- | --- |
| HK-002, fantasy category pickups | Native Waiver Wire already uses hits, blocks, shots, and imported roster availability. `query leaders` can shortlist using public player stats. | Route users to the existing board and make the import requirement explicit. Add observable category values where the current view shows only a fit score. |
| HK-021, high-sticking frequency | The play-by-play parser already preserves penalty descriptions, durations and game IDs. | Count high-sticking calls for a selected set of completed games and report calls per covered game. Treat a double minor as one call for that measure and report cache coverage. |
| HK-010, three goals on three shots | Game-center box scores already carry each skater's goals and shots on goal. | Filter cached game rows for exactly three goals and three shots. Report matches for the selected cache window and retain its covered-game count. |

High-sticking now has a local date-scoped implementation in the existing
scoring report. It counts just completed cached games with classifiable
penalties, and the scorecard still needs a public-surface retest.

The three-shot hat-trick report now has a local date-scoped implementation
using the existing box-score cache. The October 23 validation found one
match across twelve box scores. The original all-time question remains open.

The Fantasy guide now points to the existing Waiver Wire filters. The
native 2025–26 category query returned ten rows, and the existing
mock-roster test excluded its rostered player and returned its free agent.
Those checks exercise different paths. The public workbench result and
a paired end-to-end waiver-board retest remain open.

Separately, the official Gamecenter right rail reported power-play
goals and opportunities for all three October 7 fixture games, summing
to 3/18. The cached boxscore payload did not expose that split, and the
sampled right-rail stats did not expose time at strength. The right
rail is a candidate for opportunity counts if that work resumes.
[NHL right-rail sample](https://api-web.nhle.com/v1/gamecenter/2025020001/right-rail)

## Stat definitions (10)

Extend the existing Query guide and link from the relevant columns or methodology panel. Cite the NHL definition and show one worked example when the question needs it.

Questions: HK-004, HK-005, HK-007, HK-011, HK-019, HK-023, HK-025, HK-026, HK-027, HK-028.

## Standings and playoff format (4)

Expose the existing standings and playoff bracket views. Explain wild-card qualification, tiebreakers and series format beside the relevant view. Link the league's current wording.

Questions: HK-032, HK-037, HK-041, HK-051.

## Rules reference (29)

Add targeted pointers to the governing rule and edition in existing help. For scenario questions, explain which rule applies and what facts decide the call. Keep league-specific rulings explicit.

Questions: HK-055, HK-058, HK-059, HK-060, HK-061, HK-062, HK-063, HK-064, HK-065, HK-066, HK-067, HK-068, HK-069, HK-070, HK-071, HK-072, HK-073, HK-074, HK-075, HK-076, HK-077, HK-078, HK-079, HK-081, HK-082, HK-083, HK-084, HK-085, HK-086.

HK-076 and HK-084 now have answers in the local Data Sources guide.
It uses the 2025–26 NHL rulebook to explain penalty expiration,
coincidental minors, queued penalties, and how a goal affects a
delayed call. The original public scorecard awaits a published retest.

HK-067, HK-081, and HK-083 now have local guide answers for the
accidental deflection during delayed offside, the playable-puck icing
exception during a line change, and the blue-line tag-up.

The [NHL rules guide](../../../docs/guides/08-nhl-rules.md) gives
all 87 rules in the 2025–26 edition a searchable explanation linked
to the official page. The local build verified all 87 entries in site
search and all 87 page links against the NHL PDF.
The [role review](../../../signals/roles/check/nhl-rules-guide-roles-check-2026-12-29.md)
records the navigation fixes and the local Pages staging check.

Rules 17, 68, and 74 cover HK-079 and HK-085 directly. Rule 74
also addresses the legal overlap in HK-064 and links the official
reports for time on ice and goal credit. The published reports show
the credits for a game. A general scoring convention for every
legal overlap remains unverified.

## Game events and box scores (14)

Expose existing game-center parsing, box scores and cached play-by-play through focused queries or saved views. Start with goal counts by period for one season. Verify event types, denominators and data completeness before claiming historical totals.

Questions: HK-003, HK-008, HK-009, HK-010, HK-012, HK-014, HK-015, HK-016, HK-020, HK-021, HK-022, HK-042, HK-052, HK-054.

HK-022 now has a verified positive date and a covered zero in the local
Scores report. A broader frequency estimate remains a coverage task.

For HK-012, the Data Sources guide now shows how to read a skater's
single-game plus/minus from the existing game box score. The local
replay verifies the workflow on Taylor Raddysh's October 23, 2025 hat
trick. The original Ovechkin game remains outside this fixture.

For HK-042, the game scoring report now displays the score after
each goal using the existing NHL event fields. The recent Vegas
playoff comeback exercises the chronological scoring workflow.
The original 0–5 question still requires a qualifying game.

For HK-054, the game page links to the existing team shot totals.
The April 18, 2026 fixture compares the winners of all three games
on that playoff slate. The historical minimum remains open.

For HK-020, the scoring report shows the longest interval between
two recorded regulation shots by each team. The Ottawa–Carolina
fixture exercises a 15:15 gap and a gap spanning two periods.
The historical playoff maximum remains open.

## Series history (5)

Reuse playoff-bracket and standings readers. Verify bracket and seed coverage before exposing joins for sweeps, comebacks and finalists.

Questions: HK-040, HK-043, HK-044, HK-048, HK-050.

## New or incomplete source coverage (5)

Check whether the existing feeds provide enough first-star, shot-contact, cross-league, debut or player-tracking data. Record missing years or fields. Add a verified source only for questions worth supporting.

Questions: HK-006, HK-017, HK-046, HK-049, HK-095.

## Retest

Score against the frozen answer criteria. For a full pass, follow the
published route and retain the displayed answer, inputs, revision and
supporting source. A helpful search hit or a route to external material
can improve discovery while the answer remains partial. Record event-data
coverage by season and separate unknown values from zero. Reuse the existing
game ingestion and deterministic fixtures before extending any history.

The [local 100-question replay](local-retest/README.md) verified 23
complete answers and 27 partial answers. Original question wording put
only seven complete-answer sections in the first five search results.
Search relevance is the next improvement to test. The published
scorecard remains the baseline until a public retest.

The search follow-up uses NHL wording for the direct-from-faceoff
restart (HK-086) and the goalkeeper freezing scenarios (HK-075).
It also adds stick measurement and enforcement for HK-065. The
question about the latest excessive-curvature call still needs a
verified game record. The original 100-question scorecard remains
the comparison baseline for retrieval.
