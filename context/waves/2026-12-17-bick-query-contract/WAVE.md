# IceLines query provider contract

Base c1033ed7 exposed a provider interface shared by the planner and
snapshot adapters through icelines-core. Move the interface and its career
history and season records to a BICK contract with zero internal normal
dependencies. Query and fetch import the provider interface directly.

The existing core module paths re-export the same types. The query planner
and adapters retain their other core dependencies for behavior and data
outside this interface. The BICK report identifies the new package as a
declared contract with zero internal normal dependencies.

On Windows, cargo test --locked -p icelines-query-contract passed all nine
tests. cargo check --locked -p icelines-core -p icelines-query -p icelines-fetch
also passed.

## Career leaderboard projection

The web career handler and dashboard consume the career leaderboard view,
rows, and sort keys directly from the query contract. The existing core
paths re-export these types. Filtering, ordering, and recovery text are
shared across the existing CLI and web entry points.

## Poach watch-rule contract

The query contract now owns the persisted watch-rule record, trigger and
mutation intent used by the SQLite store and web adapters. Core continues
to own Poach scoring and report assembly, and re-exports the shared types.
The BICK scan clears the SQLite Poach store from the fetch-to-core
production references.

## Favorites nightly line interface

The portable entity reference now lives in the domain kit. Favorites
nightly rows and their stat helpers live alongside the query interface.
Fetch and web use those shared records directly. Core re-exports the
original public types and retains the dashboard projection.

## Report filters and sort chains

Date-window report rows, filters, and sorting now live in the query
contract. The web presentation helpers use that contract and read
portable identifiers directly from the domain kit. Core retains
game-level scoring aggregation and re-exports the existing report API.

## Records and streaks projections

The query contract owns the player and team records and streaks projections.
Web uses the contract types directly, and core re-exports the existing public
API. Both player routes share career hydration and cache-team selection in
web state, preserving exact-season selection and the prior-season fallback.

## Depth report rows

The query contract owns the league depth team-strength row consumed by the
depth page, its JSON route, and the dashboard preview. Web state supplies
the ranked rows through one repository read path. Core retains the league
depth calculation and re-exports the existing row type. BICK identifies 25
possible production files on the web-to-core dependency, down from 26.

## Date-window scoring

The domain kit owns the per-game scoring record and the scope and reconciliation
checks shared by capture validation and reports. The query contract aggregates
those validated records into ranked rows. CLI and web use the same projection.
Core and the source contract re-export their existing public paths. BICK reports
24 possible production files on the web-to-core dependency, down from 25.

## Playoff bracket projection

The domain kit owns portable bracket and game records. The source contract
retains the NHL parser and re-exports its existing record paths. The query
contract owns the shared bracket conversion and report projection used by
web, CLI, and TUI. Core re-exports the existing public view API. BICK now
reports 23 possible production files on the web-to-core dependency.

## Home and dashboard leader previews

The query contract owns the skater and goalie preview rows. Home and the
dashboard get both lists through one web-state reader, using each surface's
existing preview limit. Core keeps repository ranking and re-exports the
existing row types. BICK now reports 22 possible production files on the
web-to-core dependency, down from 23.

## Published card document contract

The query contract owns the card grammar, schema, parser, and validation.
The publication store and team card renderer consume it directly. Core
continues to build domain-specific cards and re-exports the existing
document API. Serialized fields and fingerprint calculation are unchanged.
The BICK scan reports 44 possible fetch-to-core production files and 21
web-to-core files, down from 45 and 22 respectively.

## Draft-pick value calculation

The domain kit owns the draft-pick outcome and valuation records and their
deterministic calculations. Historical fetch supplies observations directly
through that boundary. Core still assembles trade-market views and
re-exports the existing valuation API. BICK reports 43 possible
fetch-to-core production references, down from 44.

## Rinkcraft character catalog

The query contract owns the character catalog, its evidence records and
validation, and the descriptive attribute definitions used for both
catalog links and measured bands. Fetch and web use the shared character
records. Core retains repository-backed attribute measurement and
re-exports the prior catalog and attribute-key APIs. BICK reports 42
possible fetch-to-core production references, down from 43.

## Line chemistry and identity review records

The query contract owns the line-chemistry evidence inputs shared by the
ingestion adapter and matchup evaluator. Core still owns matchup scoring.
The source contract owns the identity review workboard projection and its
source-evidence records. Historical fetch supplies the source observations
and core preserves both public import paths. BICK reports 40 possible
fetch-to-core production references, down from 42.

## Team season scenario registry

The query contract owns the registry scope, reference and scenario input
records, including the opening roster and adaptive lineup policy shapes.
Fetch retains filesystem persistence and uses that contract directly.
Core retains scenario evaluation and re-exports the original public API.
The serialized fields and existing content fingerprint calculation are
preserved. BICK reports 39 possible fetch-to-core production references,
down from 40.

## Official identity acquisition and fantasy matchups

Official identity acquisition now uses the source contract for candidate
boards and unresolved identity workboards. The query contract owns the
fantasy matchup week inputs and projections used by fetch and web. Core
re-exports the existing matchup API. BICK reports 37 possible fetch-to-core
production references, down from 39.

## AHL organizational prospect eligibility

The query contract owns organizational prospect policy and evaluation.
The AHL ledger uses it and the shared career history records directly.
Core retains its public imports. Eligibility rules and the ledger
format are preserved. BICK reports 36 possible fetch-to-core production
references, down from 37.

## AHL affiliation and roster projection inputs

The AHL adapter now imports affiliation records and roster projection
inputs directly from the existing domain kit. The source adapter retains
roster acquisition and provenance checks. BICK reports 35 possible
fetch-to-core production references, down from 36.

## Daily fantasy scoring

The domain kit owns fantasy scoring schemes and the query contract owns
the daily scoring projection. Fetch still supplies cached observations and
web still renders the daily view. Both consume the shared records.
Core re-exports the prior API. BICK reports 34 possible fetch-to-core
production references, down from 35.

## Fantasy readiness evaluation

The query contract owns readiness workflow evaluations and the daily
evidence, acquisition, and goalie records they consume. Fetch continues
to assemble database and daily evidence. The supplemental checks accept
the fields they need from the daily view. Core re-exports the original
types and operations. BICK reports 33 possible fetch-to-core production
references, down from 34.

## Shared workbench catalog

The query contract owns the workbench IDs, fields, pane bindings, and
experience catalog used by web and TUI. Both adapters import it directly
and keep their own route and screen mappings. Core re-exports the same
catalog for existing callers and continues to own layout storage.

## Team game forecast and historical prediction evidence

The query contract owns the game forecast, rolling replay, and prediction
evidence records. Fetch still assembles source evidence and seals packages.
Core retains prediction model weights and re-exports the original forecast
and evidence API. BICK reports 29 possible fetch-to-core production files,
down from 33, and the same three manifest blockers.

## Goalie translation and sealed ledger

The query contract owns the AHL-to-NHL goalie calibration and ledger records
used by fetch and reporting. Fetch still reads the career store and
assembles and validates the ledger. Core retains the training-camp lineup
solver and re-exports the original calibration API. The fetch-to-core
manifest dependency remains for the training-camp completion adapter.

## Direct transaction and snapshot imports

Fetch uses the domain kit classifier to upgrade stale transaction snapshots
and the query contract clock for snapshot loading. BICK reports 27 possible
fetch-to-core production files, down from 29. The fetch-to-core manifest
dependency remains.

## Team scoring outlook

The query contract owns scoring outlook records and the schedule-only
projection. Fetch continues to load cached schedules. The web adapter
renders the shared projection, and core re-exports its prior paths.

## Shared scoring projections

The domain kit owns normalized shot-event records and strength
interpretation. The query contract builds scoring reports, player and team
profiles, and tonight views from those observations. Fetch and web now
consume the shared types directly. The original core and source contract
paths still export the same public API.

## Fantasy import and roster validation

The domain kit owns the player first-name aliases used during fantasy
import. The query contract owns roster slot validation and import preview
records. Fetch retains CSV decoding and database writes and imports the
shared logic directly. Existing core paths continue to expose the same API.

## Fantasy planning and decision review

The query contract owns the shared lineup, goalie, competition, matchup,
pickup-sequence, and decision-review calculations. Week-plan and
decision-review services import the contract directly. Fetch still loads
live and stored evidence, and core keeps its public import paths.
The optimizer and its existing property tests move together.

## Fantasy platform snapshot ownership

The query contract owns platform snapshots and their validation. The
fantasy database imports the snapshot, roster, and decision contracts
directly and continues to own SQLite persistence. The reader still
uses the core Today view. BICK reports 21 possible fetch-to-core files,
down from 22.

## Shared Today projection

The query contract owns the Today cockpit and the schedule, category
matchup, provider capability, bench coverage, and daily decision
projections it composes. Fetch supplies cached and stored evidence, and
the web reader uses the common Today type. Core keeps the old import
paths. The versioned Today goldens remain byte-identical.

## Prospect projection ownership

The query contract owns prospect development and program studies and the
provider-neutral census projection. Fetch retains career and league
acquisition, reviewed facts, and replay composition. Core re-exports
its original paths. Census and league discovery now import their
projection data and logic directly.

## Organization Window contract ownership

The query contract owns organization scoreboards, profile history, calibration,
registry lifecycle, the balanced manifest, and source coverage validation.
Core retains the original import paths and composes upstream source packages.
Fetch history and completion import the contract directly. The existing
schema and example fixtures stay at their published paths.
BICK reports 16 possible fetch-to-core files, down from 18. The manifest edge still has production consumers.

## Prospect publication authority

The query contract owns census publication readiness, authority closure, and
authority progress. The web census page reads those contracts directly. Core
preserves its public import paths, and the card store retains core card
composition. BICK reports 19 possible web-to-core files, down from 20.

## Game detail contract ownership

The domain kit owns normalized box-score records. The source contract retains
the provider interface and existing input import paths. The query contract owns
the game detail projection, including status and top-skater rows. The web
handler imports the projection directly, and core keeps its public re-exports.
BICK reports 18 possible web-to-core source files, down from 19.

## Player scoring pace

The query contract owns the scoring pace projection and consumes normalized
season totals through a typed input. Core adapts its repository player type
and re-exports the original pace types and confidence helper. The domain kit
owns the shared games-played eligibility rule. The web scoring handler imports
the query contract directly. BICK reports 17 possible web-to-core files, down
from 18. The manifest dependency remains.

## Favorites and watchlist

The query contract owns favorites and watchlist views and favorite mutation
intent. Web handlers import those projections directly and use the existing
domain primitives and evidence contract. Core retains its public import paths.
BICK reports 15 possible web-to-core files, down from 17. The default fetch
source compatibility feature still needs four concrete provider imports.

## Team schedule and season projections

The domain kit owns normalized standings inputs. The source contract still
parses provider standings and re-exports the input type. The query contract
owns the season, team schedule and matchup projections. Web team and dashboard
routes and CLI schedule consumers use the contract directly. Core preserves
the old import paths and still supplies repository-backed depth projections.

## Statistics loader destination

The query contract defines the statistics write boundary. The fetch loader
writes normalized identities, season totals, contracts, and current roster
membership to a caller-supplied destination. The legacy loader composes the
same repository with its existing capacity. BICK now locates the concrete
repository reference only in that compatibility module for the loader. The
fetch-to-core manifest dependency remains.

## Comparable-player projection

The query contract owns the comparable-player record and cohort scoring.
The existing repository view supplies borrowed identity and season records.
Web templates read comparison and career data directly from their contracts,
and core preserves the comparison imports. The compare handler still uses
the core player card builder. BICK reports 14 possible web-to-core source
files, down from 15.

## Goalie leaderboard projection

The query contract owns goalie ranking, qualification, and metric rows. It
uses borrowed player data and a small repository read interface. Core preserves
its original imports and adapts its repository, while the web lower-level
projection imports the contract directly. The domain kit shares the evidence
enum with the site contract. BICK reports 13 possible web-to-core source
files, down from 14.

## Skater leaderboard projection

The query contract owns skater leaderboard rows, catalog metrics, and pace
presentation. It reads the existing borrowed player facts and accepts a
repository window for the default pace board. Core preserves existing import
paths and adapts its repository. The web leaders handler now imports the
contract directly. BICK reports 12 possible web-to-core source files, down
from 13.

## Web leaderboard player reads

The web leaderboard's point-mode renderer now reads borrowed player facts
and point totals through the query contracts. It keeps the same formatting
and authority for even-strength points, missing rates, and headshots. BICK
reports 11 possible web-to-core source files, down from 12.

## Player cards, comparison, and scouting reports

The query contract owns player card, comparison, and scouting report
projections. The repository supplies borrowed statistics and retains the
temporary per-player snapshot used for career hydration. The card reuses the
shared leaderboard catalog metrics rendering. Player, comparison, and
scouting handlers now import the contracts directly. BICK reports eight
possible web-to-core source files, down from 11.

## Signals projection ownership

The query contract owns the Signals metrics, evidence rules, and player and
team projections over borrowed season statistics. Web routes use those
contracts and reuse the repository's player snapshot for career hydration.
Core preserves the original import paths. BICK reports seven possible
web-to-core source files, down from eight.

## Poach scoring and report ownership

The query contract owns Poach scoring, evidence disclosures, watch alerts,
and report projections. Poach and the skater leaderboard use the same
repository read interface and borrowed player data. Web uses the contract
directly, and core preserves public imports. BICK reports six possible
web-to-core source files, down from seven.

## Organization Window and prospect arrival cards

The query contract owns sealed Organization Window card projection, historical
prospect conversion, and prospect arrival calibration, league summaries, and
cards. The web card store reads these contracts directly. Core retains the
previous module and card exports. BICK reports five possible production
web-to-core source files, down from six. The three manifest findings remain.

## Team depth and league strength

The query contract owns borrowed player views, depth chart assignment,
team depth projections, and league strength calculations. The repository
supplies roster and skater reads, retaining the current-roster overlay and
historical last-stint fallback. The web team routes call the shared projection,
and core and the static site retain their previous public imports. BICK reports
four possible production web-to-core source files, down from five, with the
same three manifest findings.

## Fantasy roster gaps and simulation

The query contract owns the roster gap analysis and simulation projections.
Roster gaps borrow skater facts through the existing read interface. Web
consumes these projections directly, and daily fantasy assembly shares the
simulation scoring adapters. Core preserves previous imports. BICK reports
three possible production web-to-core files and 15 fetch-to-core files,
each down by one. The three manifest findings remain.

## Dashboard workbench layout

Web and terminal workbenches share the layout records, JSON store format, and
surface validation with the existing workbench catalog. Web imports the layout,
Poach, favorites, and depth contracts directly. Core retains the previous layout
exports. BICK reports two possible production web-to-core files, down from
three. The remaining references are web state and the Rinkcraft handler.

## Rinkcraft game and replay ownership

The Rinkcraft kit owns game character creation, possession, contest rules,
unit scenes, readiness branches, replay comparison, and plan experiments.
Web and WASM call the same kit and core retains the previous imports. Frozen
gameplay fixtures moved with the kit, retaining their exact contents. The
Rinkcraft handler replaced 13 core call sites. BICK still reports two possible
production web-to-core files because profile, history, and web state remain.

## Training camp and lineup forecasts

The query contract owns team ceilings, lineup projection, line combinations,
and seeded training-camp forecasts. It reuses the existing scenario policy and
card types. Core preserves prior imports. AHL rollover, NHL goalie completion,
and prospect career assembly consume the forecast contracts directly.
BICK reports 12 possible production fetch-to-core files, down from 15.
The manifest dependency remains.

## Bench plans and player-line matchup evidence

The query contract owns bench game plans, matchup roles, and player-line
forecasts. Team roster membership and the league comparison window still
come from the repository through the existing depth read interface.
Fetch assembles and validates game-prediction evidence through the shared
contract. Core preserves previous imports. BICK reports 10 possible
production fetch-to-core files and 35 locations, down from 12 and 37.
The three manifest findings remain.

## Rinkcraft evidence and profile projections

The query contract owns Rinkcraft profiles, numerical history, comparisons,
attributes, and evidence projections. Profile assembly uses resident player
and league reads through a repository interface. Feed parsers retain source
admission, while the Rinkcraft and domain kits own the shared observation and
deployment records. Previous core and source-contract imports are preserved.

BICK reports five possible production fetch-to-core files and nine locations,
down from 10 files and 35 locations. The two remaining web-to-core files have
four locations, down from 55. Repository construction and refresh still use
core, and the three manifest findings remain.

## Season forecasts and Organization Window evidence

The query contract owns team-season forecasts, paired scenario isolation,
organization lineups, and the sealed sources and comparisons used by the
Organization Window. AHL preseason facts now consume those contracts and the
domain affiliate projection directly. Core retains the previous import paths.
BICK reports four possible production fetch-to-core files and seven reference
locations, down from five files and nine locations. Those files use concrete
stats repository composition or refresh. The three manifest findings remain.

## Repository composition for season loads and Rinkcraft

The CLI owns its repository factory for season loads, multi-season aggregates,
and Rinkcraft hydration. Rinkcraft web requests pass owned resident player
facts to the reader, which hydrates those facts with its supplied repository.
Fetch retains its previous callable defaults in one compatibility module.
BICK reports one possible production fetch-to-core file and one web-to-core
file. The manifest findings remain, and fantasy assembly still uses the
compatibility loader internally.

## Fantasy repository composition and fetch features

The CLI and local web provider supply the daily fantasy repository factory.
Daily, readiness, and week-plan assembly use the same league read boundary and
the existing season-load sink. Existing standalone fetch entry points remain
available under the default repository-compat feature.

The locked normal dependency tree for fetch with no default features contains
neither core nor sources. The normal CLI already disables fetch defaults.
BICK still reports both declared optional edges under standalone defaults and
the web-to-core edge. The fetch-to-core activation path is default,
repository-compat, and dep:icelines-core.

## Homepage projection

The query contract owns the homepage player rows and builds them from
LeaguePlayerRepository. Core re-exports the existing public types. Web uses
the contract projection and error directly. BICK now identifies one possible
production web-to-core reference, the concrete StatsRepository import in web
state. The three manifest findings remain.

Local validation covered the homepage projection, the root route, 24 dashboard
routes, and the locked CLI dependency graph.

## Request-local player hydration

Web state owns the player snapshot and career hydration used by HTML player
cards, their JSON endpoint, and player signals. The shared repository read
guard ends after capturing the snapshot, before career hydration. Handlers
consume the owned player-card and signals views through state methods.
The concrete StatsRepository and its manifest edge remain in web state.
