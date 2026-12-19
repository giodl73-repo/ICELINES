# IceLines source normalization ownership

At 617ea522, portable normalization called core scoring and built core
identity and season-stat types. Move its implementation beside those
types in icelines-core. The native fetch loader and browser adapter call
that same module. Existing icelines-data imports re-export its functions
and error type for Rust callers.

The source contract still owns the decoded input records. Normalization
keeps its existing field mappings and bundled goalie fixture tests.

On Windows, the locked data, fetch, and WASM package checks passed.
Both normalization fixture tests and both regular-season and playoff
native/browser parity tests passed. The locked wasm32-unknown-unknown
check passed with default settings and with sparse-storage. BICK
reported 22 internal normal edges, down from 25 at the base.

## Contract consumers

On base 2f5153c0, query and fetch still resolved career-history types through core re-exports. Both crates now import the canonical types from their existing icelines-query-contract dependency. The core re-exports continue to support existing callers. Both crates still use core for other behavior, so this change does not remove their Cargo edges to core.

The locked query and fetch library test run passed 888 tests. The browser and interface docs now record the shared normalization path and the compatibility purpose of icelines-data.

## Player landing award records

The NHL source parser now returns the award rows owned by
`icelines-source-contract::player_awards`. Core retains its existing exports
and the view's sorting and presentation behavior. Both locked offline
`icelines-sources` player landing tests passed. Changed-file formatting and
`git diff --check` passed. BICK still reports eight blocking edges because
the source adapter has other uses of core.

## Draft pick and career record ownership

The draft-pick ownership CSV parser and trade views share the existing record
shape through the source contract. Core preserves the prior export paths.
The player landing adapter now imports career records directly from the query
contract, where those types already live. The 107 source library tests and
the player landing integration tests passed with locked offline Cargo.
BICK still reports eight blocked edges, with ten possible source references
from the source adapter to core.

## Rinkcraft observation input ownership

The source contract now owns the credited draw and defensive action
counts and the seasonal inputs to the achievement rules. NHL parsers
construct those records directly and core retains its public exports.
Presentation and achievement rule evaluation continue to live in core.

BICK still reports eight blocking edges. Possible source references from
the source adapter to core fell from ten files to eight. Locked offline
source tests are running locally.

## Gamecenter scoring records

On IceLines base c1fd53f7, the source contract owns Gamecenter scoring
events, shot location, team side and portable scoring interpretation.
The NHL parser imports those records directly. Core retains its public
exports and rendering labels. BICK reports eight blocking edges and
seven source adapter files referencing core, down from eight.

Changed-file formatting and diff checks passed. The locked offline
Gamecenter and scoring tests are running locally.

## Rinkcraft unit links and deployment

The source contract now owns the co-deployment records and the portable
deployment evidence builder. The parser imports those records directly.
Core keeps its existing exports and profile-specific derivation.

On the stack based on 57763268, BICK reports eight blocking edges and
five source adapter files referencing core. The locked offline
deployment and pressure exposure tests are running locally.

## Observed unit reconstruction

The Rinkcraft kit owns the shared shift reconstruction functions. Core
preserves its public imports, and the source pressure exposure adapter calls
the kit directly. All eight kit reconstruction tests and seven source
pressure exposure integration tests passed with locked offline Cargo.
The source adapter still has four files referencing core, down from five.

## Transaction records and classification

The source contract owns the persisted transaction record. The domain kit
owns the transaction kinds, classification rules, and prose normalization.
Core preserves the existing transaction exports. The ESPN converter and
bundled transaction loader consume the shared APIs directly.

The 48 domain kit transaction tests and two source contract serialization
tests passed with locked offline Cargo. The domain kit has no internal
normal dependencies. BICK still reports eight blocking edges, and two
source adapter files reference core, down from four.
The 16 source transaction tests and four bundled artifact tests also passed.

## Skater measurements and defending profile composition

The source adapter now returns measurements and provenance through the
source contract. Refresh and calibration construct the presentation records
from those measurements. The fetch crate composes the defending parser and
core profile updates, including the CLI entry point, so the source parser
no longer owns profile mutation.

BICK reports seven blocking edges, down from eight, across 14 packages and
32 internal normal edges. The source crate now lists core only as a dev
dependency for integration tests and examples.
Six source tests and four fetch integration tests passed with locked offline Cargo. The normal Cargo dependency tree for the sources package excludes core.

## Query clock ownership

The query contract owns the clock interface used to anchor evaluation.
Query imports it directly. Core continues to export it and provides the
system and test clocks, preserving the type used by existing callers.

BICK still reports seven blocking edges. The query edge also carries
catalog and season read APIs. The data crate retains its documented
normalization compatibility exports.
Ten core freshness tests and six query provider tests passed with locked offline Cargo.

## Season records and borrowed reads

The query contract owns the normalized season row, optional typed payloads,
pace projections, and borrowed season-read interface. Query uses the shared
trait directly. Core retains its public imports, row builder, sparse and
repository adapters, and catalog computations.

BICK reports seven blocking edges across 14 packages and 32 normal
workspace dependencies. The query edge still includes the stat catalog
and concrete player view and identity APIs.
Core and query compiled, and 12 season-read, sparse-season, and player-read integration tests passed with locked offline Cargo.

## Borrowed player facts

The query contract owns normalized player identity and contract records
and the borrowed player view used by query evaluation. Core and query
preserve their public import paths. Identity merge behavior and serialized
field shapes move with the records.

The query contract library passed all 16 tests. BICK still reports seven
blocking edges across 14 packages and 32 normal workspace dependencies.
All four player-read integration tests passed with locked offline Cargo.

## Shared stat catalog

The query contract owns stat identifiers, catalog reads, filters, and
timeframes. Catalog evaluation takes the borrowed season-read interface
directly. Core keeps the catalog imports and its source-specific Tier 1
row export. Query uses the contract directly for parsing and evaluation.

Core and query compiled, and 27 query-contract tests passed.
All 88 core stat catalog tests and 219 query library tests passed. BICK reports seven blockers across 14 packages and 32 normal edges.

## Query production dependency on core

Query accepts the shared borrowed player view at its compatibility entry
points. Core implements the conversion for its repository view, so
existing callers still pass the same borrowed view. Query uses core only
in tests and doctests.

Cargo's normal query dependency tree excludes core. BICK now reports six
blocking edges across 14 packages and 31 internal normal dependencies.
All 655 query unit, integration, and documentation tests passed.

## Web query filter ownership

The query contract owns bio constraints and applies them to the borrowed
player view. The query implementation owns filter routing between its
parser and the legacy stat syntax. The web leaderboard uses both shared
APIs. Existing query imports and legacy fallback behavior are preserved.

The query contract and query library passed 246 focused tests. The web
still depends on query for parse and evaluation at the leaderboard boundary.

## Leaderboard query composition

The CLI server supplies the query implementation through the leaderboard
contract. Web prepares filters, retains legacy fallbacks, and evaluates
the returned filters against borrowed player records. Direct router users
can supply the same preparer through WebState. Without a preparer, the
router accepts legacy stat filters.

Cargo's normal web dependency tree excludes the query implementation.
BICK reports five blockers across 14 packages and 30 normal workspace
dependencies. The web and CLI compile checks passed.

## Portable normalization ownership

The domain kit owns the pure source-to-season normalization, its input
and output values, and the season builder. The source and query contracts
continue to export their shared record names. Core and data retain the
existing normalization imports, so native fetch and WASM still invoke
the same functions.

Cargo's normal data dependency tree excludes core. BICK reports four
blocking edges across 14 packages and 30 internal normal dependencies.
The domain kit has no internal normal dependencies.

## Schedule and playoff record ownership

The source contract owns NHL schedule games, playoff brackets, and their
portable interpretation methods. NHL parsers construct those records, and
web handlers consume the contract types directly. Sources and fetch
preserve their existing record imports.

Fetch still supplies the schedule requests and playoff bundle fallback.
The record move leaves the four blocking BICK edges in place.
All 38 focused NHL source tests passed with locked offline Cargo.

## Calendar provider composition

The source contract now defines the calendar provider for schedule games,
standings, and historical or live playoff brackets. The CLI server supplies
the NHL adapter. Schedule, scores, playoff, team-season, and dashboard
handlers consume the provider. Embedded routers retain the existing NHL
fallback and can inject their own provider.

Locked offline CLI and web compile checks passed. BICK still reports four
blockers, including the web dependency on fetch for the default provider
and other routes.

## Date-range capture composition

The source contract owns shared historical scoring and current-roster
records, capture validation, and the date-range provider. The NHL adapter
retains the existing read, refresh, timeout, and atomic cache write
implementation. The CLI supplies the adapter, while the date-range,
leaderboard, and biography handlers consume the provider through web
state. The existing fetch and core imports remain available.

Scoring aggregation remains in core. It uses the same per-row validation
as the capture reader, so the reader no longer aggregates or sorts rows
just to validate the captured inputs. BICK still reports four blockers.
The locked offline core, fetch, and web date-range unit suites passed 14 tests. The CLI and web test-target compile checks passed.

## Career leaderboard provider

The query contract defines the career cohort inputs and provider. The
fetch adapter reads the existing local history store and resolves bundled
player names. The CLI supplies the adapter to the web server, and the
HTML, JSON, and dashboard routes use it through web state. Embedded
routers retain the local-store default.

Ten career-related HTTP tests passed, including injected provider and
local-store parity coverage. The CLI and web test targets compiled with
the locked dependencies offline. BICK still reports four implementation
edges. The career handler no longer reads fetch directly, and other
handlers and the default web adapters still require that dependency.

## Transaction read provider

The source contract defines transaction reads. The CLI provides the
snapshot-backed adapter to the server, and the HTML, JSON, and dashboard
routes share it. Embedded routers still use their configured snapshot
root or the existing default. The adapter delegates bundle fallback and
stale-row reclassification to the existing loader.

Four transaction HTTP tests passed, including an injected provider,
historical source errors, and the current-season cold start. Locked
offline CLI and web test-target compilation passed. BICK reports four
blocking production edges. Its web-to-fetch reference list no longer
includes the transaction handler.

## Fetch imports from owning crates

Fetch now imports shared identity, season, name, and normalization types
and helpers from the domain kit, catalog types from the query contract,
and evidence records and the raw row interface from the source contract.
Seven fewer fetch source files reference core. The existing repository
and product behavior still require the core edge, and four BICK blockers
remain.

The fetch module inventory now covers the calendar, career cohort, and
RinkCraft stat refresh modules. The locked offline inventory and stats
loader suites passed 45 tests. Fetch, CLI, and web test targets compiled.

## Player directory composition

The query contract owns player lookup results and operations. The CLI
supplies the bundled directory to web, and embedded routers retain
their bundled default. Player redirects, favorites and watchlist
links, scoring, and admin cache loading call the directory through
web state. The adapter preserves exact ID lookup, name disambiguation,
and the legacy first-match search as distinct operations.

Locked offline CLI, web, and fetch test targets compiled. The focused
player redirect, favorites, watchlist, and tonight-intel HTTP suites
passed, including the injected directory case. BICK still reports four
blocking production edges. Web handlers no longer call the fetch
name and ID lookup functions directly.

## Shared view context

The query contract owns view windows, source completeness and
provenance, filters, sort state, and recovery records. Core re-exports
those types through the existing paths. Web handlers import the
contract types directly, and their projections still use core.

The locked offline query-contract suite passed 28 tests. CLI, web,
and fetch test targets compiled. BICK still reports four blocking
production edges.

## Shared player career reads

Player HTML, player JSON, and scouting read historical stints through
the career provider. The local adapter reads the same career store by
player ID. The query contract owns the shared regular-season pre-NHL
filter, and fetch retains its existing filter import.

Eleven career-related HTTP tests passed. The injected provider case
covers both player views and scouting, including filtering out the NHL
stint. Locked offline CLI, web, and fetch test targets compiled. BICK
still reports the four blocking production edges.

## Shared streak input provider

The query contract owns streak input records and a read interface for
player and team streaks. The fetch adapter opens the existing cache
and preserves game and shot coverage. Core still builds the streak
views and retains its existing input type imports. The CLI supplies
the adapter, and embedded routers retain the same default.

Locked offline CLI, web, and fetch test targets compiled. The team
handler no longer references fetch directly. BICK still reports four
blocking production edges.

## Game boxscore provider

The source contract owns boxscore inputs for game detail. The web
HTML, JSON, and dashboard paths call the NHL adapter through web
state. The TUI uses the same conversion for its cached boxscores.
The core game projection and its previous input imports are retained.

Locked offline CLI, web, and fetch test targets compiled. The shared
conversion matches the previous TUI converter. BICK still reports
four blocking production edges. The game handler has no direct
fetch references.

## Cached player and team records

The query contract owns the goal and fight records and the interface
for reading them. The CLI wires the existing local cache adapter into
the player and team records routes. Embedded routers provide their
own adapter to enable those routes. Core retains its previous type
imports and still owns the record projections.

BICK still reports four blocking production edges. The player records
route still uses fetch for career hydration, which is separate from
reading cached match evidence.

## Career stats writes

Career hydration writes normalized player identities and season rows
through the query contract. `StatsRepository` implements the contract
using its existing upsert operations, which retain validation, ordering,
and error propagation. Existing callers can still pass the repository
directly. Other fetch loaders still use `StatsRepository` directly.

## Career stats provider

The server supplies the local career hydrator through the query contract.
Player, scouting, awards, compare, records, streaks, and signals routes
consume that interface. Embedded routers keep the existing local default.
Rinkcraft retains its explicit snapshot-store selection and profile hydration.

## Cache freshness contract

The query contract owns cache provenance, TTL serialization, and the
staleness check against an injected clock. Core retains the original
import paths and clock implementations. Fetch manifests and game-cache
records consume the contract directly.

## Analytics cache contract

The query contract owns the analytics cache records, versioned consumer
envelopes, validation, and read disposition. The domain kit supplies
the portable metric and semantic token values shared by the query and
site contracts. Core and the site contract retain their existing
import paths. The fetch store still owns disk reads and writes.

The server supplies the cache reader through the query contract. All
analytics HTML and JSON routes use the same reader and error mapping.
Embedded routers retain the existing local data-root lookup.

## Boxscore position profiles

The domain kit owns the deterministic position-eligibility rules and
the `PositionProfile` record. Fetch aggregates boxscore appearances
using the kit. Core retains its previous `PositionProfile` imports.

## Fetch game and roster inputs

The source contract owns the sealed game outcome input and playoff
series state. Official outcome capture and series assembly use those
types directly. AHL game classification uses the query career enums
and domain position type. Prospect source audits use the domain team's
canonical abbreviation table. Core retains its public type exports.

## Career and awards records

The domain kit owns the season-line calculations and the decoded
award rows. The query contract owns the player awards view and keeps
its sorting and source evidence. Fetch career and player-landing
modules use those shared APIs directly. Core and the source contract
retain their existing import paths.

## AHL domain models

The domain kit owns deterministic AHL affiliation, player valuation,
cross-league calibration, and recall-readiness logic. Fetch uses those
models directly and core keeps its existing public imports. The fetch
recall adapter still consumes the core training-camp forecast.

The forecast now validates and projects its recall evidence through
the query contract. Fetch consumes that interface and retains the
existing validation messages and fingerprint of the full forecast.

## Leaderboard query data

The server supplies a request-scoped query provider factory through web
state. Both leaderboard paths construct their provider once for advanced
filters. Requests without a prepared query plan skip provider construction.
Embedded routers keep the previous local cache path and lookup order.

## Published matchup reader

The server supplies the published matchup reader to the card routes.
Missing catalog entries keep the bundled fallback. Invalid publications
still fail before rendering. The disk adapter retains the catalog and
document fingerprint validation, and existing data-root callers remain usable.

## Team behavior rankings

The query contract owns behavior evidence, profiles, calibration, and
rankings. The fetch adapter prepares input counts and the web handler
decodes the sealed ranking artifact through the contract. Existing
core and fetch import paths remain available.

## Goal analysis provider

The source contract owns goal selectors and discovered goal records.
The server supplies the goal evidence provider for both web routes.
The fetch adapter still enforces the configured live-feed policy and
owns the local cache. Embedded routers retain their previous defaults.

## Favorites evidence

The server supplies the favorites evidence adapter for cached game
lines and background career enrichment. Fetch reads and parses the
boxscores. Web resolves the favorite names and formats the selected
lines. The cache lookup and first-matching-game behavior are retained.

## CapWages normalization contract

The source contract owns CapWages response records and the deterministic
conversion to a normalized player contract. Fetch owns credentials, HTTP
requests, pagination, and batching. The original sources module re-exports
the shared records and functions for existing callers.

## Bundled season artifact contract

The source contract owns the wire envelopes and decoding for bundled
season reports, transactions, and historical playoff brackets. Fetch
continues to own bundle selection, local storage, and season fences.
Existing source and fetch imports of the playoff artifact types and
existing source decoding functions remain available.

## Shared NHL shift-chart records

The official shift-chart response and row now live in the source
contract. Source and fetch compatibility paths continue to expose the
same types, including nullable duration. The MoneyPuck goalie and team
projection modules also consume their normalized row types from the
contract. Their parser and error compatibility exports remain.

## MoneyPuck game error contract

The team and goalie error enums are shared by the CSV parsers and
point-in-time projections, together with the row records. The source
contract retains the existing csv::Error payload and conversion. The
parsers remain in sources and their compatibility exports are available.

## Public NHL read decoders

The source contract owns the response shapes and deterministic decoders
for schedules, standings, playoff brackets, gamecenter, and player landing
contract hints. The NHL HTTP client now imports those functions directly.
The sources modules retain their public import paths, and the browser
schedule golden fixture still exercises its existing entry point.

## Shared CSV import contracts

The source contract now owns the contract-overlay and Yahoo eligibility
CSV records, validation errors, and byte decoders. Fetch continues to
own file reads and player identity joins. Existing sources import paths
continue to expose the same decoders and records.

## ESPN transactions and draft ownership decoding

The source contract now decodes ESPN transaction pages and provider
season windows alongside the draft-pick ownership CSV. The HTTP client
continues to own request pacing and retries. Existing source and fetch
imports remain available, and the official NHL draft adapter stays with
the sources implementation.

## AHL HockeyTech and transaction wire contracts

The source contract now owns the provider page decoders, roster and
transaction records, and snapshot validation. The fetch crate retains
network requests, retry policy, and page assembly. Both roster and
transaction snapshots share the same provider identifier. Existing
source and fetch imports remain available.

## Draft and identity evidence records

The source contract owns the official landing record, staged draft output,
and finalized identity-review ledger document and output. The fetch layer
constructs the ledger document directly through the shared contract.
Source adapters continue to own evidence validation and release the same
public types through their existing import paths. The fetch dependency
still includes concrete draft and landing adapters.

## Rinkcraft event decoding boundary

NHL EDGE observations, credited goalie actions, faceoff and pressure counts,
and shot-method decoding now live alongside their source records. Refresh
continues to own game capture and aggregation. The browser and existing
sources callers retain their parser import paths.

## Rinkcraft refresh and calibration source inputs

The shared source contract decodes NHL and MoneyPuck statistics into the
existing Rinkcraft kit records. Refresh and calibration use those decoders
directly. Their capture, archive handling, aggregation, and calibration
remain in fetch. The source contract depends on the existing Rinkcraft kit,
and the sources crate retains its decoder import paths.

## Player landing career, awards, and organization decoders

The query contract owns decoding for career history, and the source
contract owns NHL award rows and current organization hints. The
existing decode error is shared through the domain kit. The concrete
draft evidence adapter stays in sources, and the career store stays
in fetch. Existing parser paths remain available.

## Prospect census replay injection

The census composes sealed source facts through the player-state replay
interface, and the CLI wires in the canonical implementation from sources.
The selected policy version is recorded in census evidence. Existing public
fetch entry points still select canonical replay through a compatibility
module. That module retains the Cargo edge until direct callers migrate.

## Historical draft decoder composition

The CLI supplies the official draft-class decoder, and fetch assembles
the historical curve through the shared decoder signature. The sources
adapter retains payload normalization and source evidence. Direct library
callers can still use the original canonical acquisition entry point.

## Official identity landing decoder composition

The CLI selects the official landing decoder through the shared source
contract. Fetch continues to own search requests, verified cache reads,
replay cutoffs, and candidate matching. The original acquisition function
selects the same decoder through a library compatibility wrapper.

## Reviewed source audit adapter composition

The CLI supplies the contract-control, camp-participation, and identity-review
ledger adapters through the source contract. Fetch retains evidence storage,
coverage checks, replay cutoff handling, and sealing. Original audit entry
points remain available with the same canonical adapters. The audit still
uses concrete adapters for the remaining live source families.

## Official NHL live-source audit adapter composition

The CLI selects the draft-class, roster, player landing, and trade
tracker adapter factories. The audit supplies the same capture times,
source IDs, payload bytes, and verified hashes. Trade adapter outputs
and their fragment conversion are shared source contracts. The AHL
roster and historical review adapters still need separate composition.

## AHL prospect audit adapter composition

The CLI now also selects the AHL roster snapshot adapter and the reviewed
historical identity adapter. The audit consumes only shared adapter
interfaces for all source families. Its original entry points still
select the canonical adapters via a compatibility module.

## AHL identity candidate wire contract

The AHL client now takes name normalization, search and landing candidate
decoding, and catalog merging from the source contract. The original
sources module still exports the same names. The remaining direct
fetch-to-sources production references supply canonical defaults for public
library entry points or re-export existing parser names.

## Parser compatibility exports

MoneyPuck CSV decoders, season-aware provider team mapping, and raw
transaction normalization now live in the source contract. Fetch and
sources preserve the existing public parser paths with shared exports.
The remaining fetch-to-sources edge supplies canonical adapter selection
for the historic public acquisition functions.

## Optional canonical source compatibility

The canonical default adapters for direct fetch callers are behind
`canonical-source-compat`. The feature stays enabled by default for
library compatibility. The CLI and web test dependency disable it and
use the common data and adapter interfaces. Cargo's normal dependency
tree for fetch omits sources with default features disabled. BICK still
reports the optional edge during a full manifest audit.
