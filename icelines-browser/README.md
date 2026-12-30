# IceLines browser workbench

Implementation follows `design/plans/2026-10-03-browser-wasm-workbench.md`.
The engine lives in `icelines-wasm`; its normalization is shared with native
loaders through the domain kit. The core and data crates retain compatibility imports. The browser owns network/file/storage adapters.

Open a player in the leaders table and choose **Compare this player**, then pick
a second player for **Head to head**. It displays the existing shared Rust query
values for two skaters or two goalies, including missing values and source context.
Filters and sorting preserve the picks within the same dataset. A changed season,
revision or player kind, unloading, engine recovery or a failed query clears them.
Selections stay in this tab; they are not saved, shared in links or included in
the leaders query export. No extra fetch or scoring formula is involved. This is
not the full native CompareView or a cross-season/career comparison.

After building the local distribution, `npm run acceptance:comparison --prefix
icelines-browser` checks actual engine-value parity, offline interaction, two-player
limits, context clearing and all three themes at 390px in isolated Chromium.

Player dialogs also show **Loaded season history** across the Session library's
resident season/type windows. Load additional seasons, then open a player from a
season containing them. Entries use the shared Rust query projection, keep regular
seasons and playoffs separate and show per-package sources/dates. A missing player
record is unavailable, not zero games. This is a partial view of loaded data, not
a full career: it never downloads more seasons, produces career totals or changes
the active window/LRU order. Refresh, unload and eviction are reflected when the
dialog is reopened. A dataset change closes any open stale dialog.

Run the local browser history check after building with
`npm --prefix icelines-browser run acceptance:player-history`.

The player dialog opens with a **Rinkcraft character card**: documentary hockey
class/fantasy analogy, specialty, source-linked features/methods, optional
multiclass and compact measured attributes. Trait evolution/statistical history
is a closed expander. The class is curated research, never inferred from bands.
Supply an authored research catalog as ignored `public/rinkcraft-characters.json`
before building to include it in the offline shell. Without a dossier, the card
says Unscouted. See `design/specs/rinkcraft-character-card.md` in the repo root.

The profile's history expander includes experimental,
player-specific descriptive attribute bands and seasonal step charts. Each band
shows its observed value, layer, positional peer group, exposure, reference
coverage and versioned rule. These are unadjusted all-strength measurements,
not skill or class levels; missing data and insufficient references stay unranked.
The profile also has latest/loaded-season
and loaded-window summary views, searchable catalog evidence, explicit gaps,
six job-family descriptions and arithmetic season differences. Its calculations
come from the shared Rust builder through the WASM worker, including the opt-in
sparse backend. Only resident packages are included; optional native reports
absent from package v1 stay unavailable. Classes, directional styles and causal
assignment responsibility are not inferred from these aggregate statistics.

For the opt-in sparse prepared-season backend, use
`node scripts/build-browser.mjs --sparse-storage` from the repository root.
The generated build-info records the selected WASM features. Ordinary builds use
the existing StatsRepository backend. Browser memory acceptance remains a separate
measurement; see `design/specs/browser-sparse-season.md` for the scope.

The Session library retains up to eight prepared season/type windows in this
tab. Rust applies LRU eviction and a 64 MiB package-input budget; a larger
active package runs alone. Switch resident seasons without another download.
Unloading removes the selected window while others remain available. Refresh
replaces the same window only after validation. Residency never enables saving
and ends on application reload or worker failure. These input limits are not a
total browser memory guarantee.

[Pulse 31](../context/waves/2026-10-03-browser-wasm/pulses/pulse-31.md) records
actual playoff import of the downloaded 2024–25 GitHub release through the file
picker: 332 skaters and 27 goalies, memory-only. Twelve regular/playoff worker
conversions of those verified bytes passed; the slowest conversion was 12 ms
and the initial regular load was 20.7 ms. These measurements exclude file-picker
latency, total peak memory and mobile hardware.

Catalog failure is separate from engine and saved-library startup. The UI shows
an unavailable catalog and a retry action, restores saved data, and keeps imports
available. Retry replaces catalog choices without reloading or replacing the
active dataset/query. Public links needing an unavailable catalog still require
explicit dataset selection; saved private data is not substituted into a public
view. Until a catalog identifies a package, its saved-data links are local-only.
Catalog reads use a 20-second total deadline and 2 MiB response limit. Entries
must have unique IDs and season/type contexts, valid bounded metadata, and an
exact `data/<sha256>.json` path. Package reads refuse redirects and verify byte
size, digest, source, and season/type before shared Rust activation.
[Catalog recovery evidence](../context/waves/2026-10-03-browser-wasm/pulses/pulse-20.md).

Query JSON/CSV exports include the completed query, revision, season/type,
timestamps, missing sources, effective sample floors and methodology. Unsubmitted
control edits do not alter exported result context. CSV has single-field metadata
comment records before the table; readers should skip those records. Potential
spreadsheet formulas in text receive a leading apostrophe, disclosed in metadata;
JSON preserves the original strings. Numbers retain engine precision, null CSV
cells are empty, and row order is shared Rust order. Use package exports for
importable dataset backups. [Export evidence](../context/waves/2026-10-03-browser-wasm/pulses/pulse-17.md).

Tables have named keyboard-focusable scroll regions; the skip link focuses
analysis. Player dialogs are named, start at Close and restore focus on Escape.
Long metadata wraps, context stays visible, and tables scroll within the page.
Selected 360px embedded-layout and desktop keyboard checks are recorded in
[accessibility evidence](../context/waves/2026-10-03-browser-wasm/pulses/pulse-18.md).
Physical mobile and broader assistive-technology acceptance remain open.

Offline readiness checks the actual cached shell assets against their sizes and
SHA-256 digests. An active service worker alone does not establish readiness.
When a cached file is missing or damaged, **Repair offline files** downloads the
exact current build with a 120-second deadline. It stages and verifies all files
before copying replacements into the active cache; a failed download or different
published build leaves existing files untouched. Concurrent tabs share one repair.
Repair never loads or persists datasets, activates an update, or reloads the page.
Cache writes themselves are not atomic; a write failure reports repair failure,
and a later readiness check must verify completeness before an offline claim.

Prepare a disposable localhost recovery fixture with
`node scripts/prepare-browser-offline-preview.mjs`, then serve
`target/browser-offline-preview` on a separate port and open `offline-test.html`.
The fixture removes only its test build's cached stylesheet. Production assets
remain unchanged and the fixture is excluded from publication.
[Recovery evidence](../context/waves/2026-10-03-browser-wasm/pulses/pulse-19.md)
proves missing-file detection and browser repair. Its initial local reopen failure
was superseded by successful server-stopped reopening in pulse 27. Actual deployed
HTTPS reopening with browser networking disabled remains an unpassed gate.

Generate content-addressed public packages:

```powershell
python scripts/build-browser-catalog.py
```

To convert downloaded GitHub data releases, pass `--release-dir <directory>`.
Archives are inspected in memory without extracting arbitrary paths. The catalog
records source-file hashes and package hashes. Legacy observation timestamps
remain unknown; package conversion time does not establish source freshness.

Build from the repository root using the versions in `toolchain.json` (install
the Rust WASM target first). The shared entry point installs the matching
wasm-bindgen CLI into workspace output, generates packages, builds a clean
distribution, and verifies every public package with the actual WASM engine:

```powershell
npm ci --ignore-scripts --prefix icelines-browser
node scripts/build-browser.mjs --check
python -m http.server 8047 --bind 127.0.0.1 --directory icelines-browser/dist
```

Open `http://127.0.0.1:8047/`. The module worker runs the shared Rust engine.
Use `--offline` with the build entry point when Cargo dependencies and the CLI
are already cached. Tests use `target/browser-test-tmp` for temporary files.
`build-info.json` records actual tool versions, the HEAD commit, whether the
working tree differs from it, and the WASM digest. A dirty build's commit alone
does not identify all its source inputs.

`.github/workflows/browser-pages.yml` runs the same checks on relevant pull
requests and master changes, checking out LFS objects when present. It retains
the distribution as a preview artifact for 30 days. Publication requires a
manual dispatch with `publish` enabled on master, after release gates are met;
the `github-pages` environment can enforce repository-configured review.
The workflow has executed on GitHub; publication run 37854895167 (attempt 2)
deployed source 696c656b on 2026-10-08. Retained artifacts support recovery;
a verified remote rollback rehearsal remains a gate.
Publication preserves the existing documentation site and adds `/workbench/`.
Pages now uses Actions publishing. The workflow composes the current `gh-pages`
documentation with the workbench; documentation-only branch changes require
a new composed publication to appear on the site.
See [Pages rollout](PAGES.md).
Load a published package or import a browser-format JSON package or local release
`.tar.gz` archive, query skaters
or goalies, inspect details, and export results or the original package. Data
starts in memory. **Save locally** writes it to the IndexedDB library; **Unload**
only unloads memory; **Remove saved copy** only removes local persistence.
Local saves can be deleted by browser settings; exported packages are portable
backups. No imported personal dataset is uploaded.

Scores and schedule use the shared Rust NHL game-week projection. Refresh a
chosen date into memory, then use **Save schedule locally** to persist it.
**Keep refreshed schedule saved locally** opts that saved date into complete
replacement saves after explicit refresh. New dates remain session-only.
Schedule unload/removal and active pointers are independent from season stats.
Export/import schedule packages for backup; importing never enables the refresh
save policy. Startup restores the saved active schedule without network access
and revalidates its raw payload through Rust. Live CORS access remains unproven.

The deployment-path namespace remains `icelines-v1:`. IndexedDB schema version 2
adds `schedules` alongside the existing `datasets` and `settings` stores.
Its additive transaction preserves version-one season records and pointers;
an interrupted upgrade rolls back. Schedule interchange schema 1 fingerprints
its context, timestamps and raw NHL payload. Unsupported future database/package
versions are refused without deletion. Older builds cannot open the upgraded
database; use the current build or exported backups when rolling back the app.

On worker failure, the app terminates the failed engine, invalidates outstanding
requests and results, and attempts one restart. It restores the same dataset's
saved revision when available. Session-only data needs loading/importing again;
its original bytes remain exportable as a recovery copy in the current tab.
Closing or reloading the tab discards that unsaved recovery copy. A repeated
failure stops automatic recovery and exposes **Restart engine** for manual retry.
Worker construction, message decoding, malformed responses, initialization,
WASM traps and a two-minute response watchdog enter this recovery path.

For local failure acceptance, `node scripts/prepare-browser-recovery-preview.mjs`
copies the built app into `target/browser-recovery-preview` and adds test-only
fault controls. Serve that directory on a fresh localhost port. The harness
terminates a real WASM worker and dispatches a synthetic error signal, and can
block worker construction to verify retry behavior. It is excluded from the
publication distribution. Its modified index intentionally fails offline asset
integrity verification; use the normal distribution for offline acceptance.

Minimum GP can be left blank for the default: all skaters, goalies with at least
5 regular-season games or 1 playoff game. An explicit 0 includes all players.
The query evidence reports the applied floor. Pace is unavailable below the
shared 10-GP guard; qualifying players sort by the shared pace score, including
its goals-per-82 tie-breaker and final player ID tie-breaker. Goalie ordering uses
the same comparator as native goalie views. Count sorts use descending values
and player ID, consistent with CLI queries; the native web skater route currently
uses additional points/name tie-breakers. Cross-surface reconciliation remains
open rather than claiming complete ordering parity with every native surface.

Hash links restore season/type, skaters or goalies, sort and the default/explicit
minimum GP. An explicit public link takes precedence over a previously active
saved dataset. The public package is checksum-verified before activation.
Ordinary bookmarks omit filter text; **Share this view** can include an applied
filter only after explicitly marking it public. Incoming public filters survive
reload; subsequent ordinary queries return to filter-free bookmarks. Links use
only the current deployment base and allowlisted view parameters.

Imported or live revisions use `data=local` rather than package names, IDs, hashes,
contents or filters. A local link restores a compatible local saved copy, or
shows a load/import recovery message if missing or ambiguous. It never silently
substitutes a public catalog package. For goalie filters use `goalie-games`; the
shared engine treats skater-specific stat atoms as inapplicable to goalie rows.
The Minimum GP control qualifies either player type.

For archives, choose **Archive season type** before selecting the file. Standard
tar regular files/directories are accepted; links, extended tar metadata, unsafe
paths, duplicate basenames and unknown files are refused. Limits are 25 MiB
compressed, 100 MiB expanded including tar overhead, 32 MiB per file and 128
entries. Decompression runs in the engine worker, and shared Rust validates the
result before replacing the active dataset. Archive publication/bundle timestamps
do not establish observation freshness. Older missing goalie reports remain absent.

For manual real-release verification after a build, download a public archive
and obtain its published SHA-256 digest, then run:

```powershell
node scripts/verify-browser-release.mjs <archive-path> <published-sha256>
```

This checks the archive digest, converts regular/playoff packages through the
browser importer and loads/queries them using actual generated WASM bindings.
It contacts no network itself and does not replace fixture-based CI.

Live season refresh uses fixed public NHL endpoints, a shared 120-second deadline,
20-second requests, at most three retries and two concurrent requests. Required
report failure leaves the prior active package intact. The saved-copy policy
is explicit, and failed saving leaves fresh data usable in memory. Direct live
access failed in the local browser preview; deployed-origin access or a hosted
constrained relay is still required before claiming a working live capability.

Automatic refresh is opt-in and tab-only: season stats every 24 hours, scores
and schedule every minute, with positive jitter and completion-based intervals.
Hidden/offline tabs pause and cancel automatic acquisition; context changes
stop it. Checks never enable local saving. Deployment-scoped Web Locks serialize
live acquisition across tabs; the refresh deadline includes waiting. Browsers
without Web Locks support manual refresh only. Coordination shares no response
data or preferences, and saved revision conflicts still require explicit choice.
See [polling evidence](../context/waves/2026-10-03-browser-wasm/pulses/pulse-16.md).

The build generates `sw.js` and `shell-manifest.json` from the exact UI, worker,
WASM and public catalog assets. The cache identity also includes the worker
template, so worker-only changes create a new cache. Installation verifies each
SHA-256 before caching.
Dataset and live routes are excluded. The cache is namespaced by deployment path.
Updates wait for consent from each open app tab before activating and reloading;
save/export in-memory work first. Tests cover these rules. The embedded browser
installed the shell and retained a saved dataset across an update, but failed
the earlier server-off reload test. Pulse 27 below records a corrected worker
and successful local offline reopening; deployed offline/update coverage remains open.
Service-worker lifecycle follows the [MDN guidance](https://developer.mozilla.org/en-US/docs/Web/API/Service_Worker_API/Using_Service_Workers).

The first slice remains under construction: deployed live access and offline/update proof,
comprehensive browser lifecycle
tests and Pages deployment are pending. Node tests use fixture responses and
an IndexedDB test implementation; they do not establish deployed reachability or
browser quota/migration behavior. Generated packages/bindings are build artifacts,
not committed data.

Published package downloads use bounded safe reads: 20-second attempts including
response bodies, three retries within a 120-second total deadline, advertised
size limits, and explicit cancellation. [Pulse 21](../context/waves/2026-10-03-browser-wasm/pulses/pulse-21.md)
records browser retention of saved data after cancellation and recovery from two
HTTP 503 responses without automatically saving the new season.

[Pulse 22](../context/waves/2026-10-03-browser-wasm/pulses/pulse-22.md) verifies
actual 2023-24 package and query downloads, byte-identical package reimport through
the file picker after unload, and JSON/CSV field agreement. This is evidence for
one regular-season slice; broader file-picker and release acceptance remain open.

`node scripts/verify-browser-native-parity.mjs --offline` compares the actual
distributed WASM with full native-loader results for 270 regular/playoff sort,
floor and filter cases. It also runs in the checked build pipeline.
[Pulse 23](../context/waves/2026-10-03-browser-wasm/pulses/pulse-23.md) records
33,613 row comparisons and 90 empty results; broader route/corpus parity remains open.

[Pulse 25](../context/waves/2026-10-03-browser-wasm/pulses/pulse-25.md) records a
passing full local checked build and actual `/ICELINES/workbench/` loading,
public-filter bookmark reload and saved-season restoration alongside preserved
root documentation. Server-stopped reopening still failed in the in-app browser;
offline and deployed HTTPS acceptance remain open.

[Pulse 26](../context/waves/2026-10-03-browser-wasm/pulses/pulse-26.md) adds a
manual retained-artifact rollback workflow and seven integrity/source tests.
It restores selected clean master-build bytes under workbench/ while preserving
docs; actual remote rollback and saved-data compatibility remain unverified.

[Pulse 27](../context/waves/2026-10-03-browser-wasm/pulses/pulse-27.md) fixes
fragment-bearing bookmarks missing the shell cache allowlist. All 119 browser
tests passed. With the local server stopped and connection refusal confirmed,
the application reopened under `/ICELINES/workbench/`, restored 905 saved skaters,
and ran a fresh six-row WASM query. This supersedes the earlier local offline
failure; deployed HTTPS, other devices and upgrade/rollback acceptance remain open.

[Pulse 28](../context/waves/2026-10-03-browser-wasm/pulses/pulse-28.md) fixes
the original installer tab skipping later application-update reloads. All 121
browser tests passed. Both tabs required consent and restored their saved season
when switching to retained prior bytes and back to the current build; offline
reopening and a new WASM query passed afterward. These builds share schema 2;
remote rollback, browser migration and broader device acceptance remain open.

[Pulse 29](../context/waves/2026-10-03-browser-wasm/pulses/pulse-29.md) verifies
the actual browser's schema-one to schema-two library migration. A held legacy
connection blocked migration with a recovery message; closing it and retrying
preserved original season bytes and the active pointer. An older schema-one
open was refused without changing records. Reload restored 905 skaters and a
fresh six-row WASM query passed. Other browser/device and migration-fault
acceptance remain open.

[Pulse 32](../context/waves/2026-10-03-browser-wasm/pulses/pulse-32.md) fixes
long source names overflowing the session library. With eight windows in a
measured 360px iframe, document client/scroll widths both stayed 345px. Table
arrow scrolling and player-dialog Enter/Escape focus passed; all 121 browser
tests and distribution verification passed. Physical mobile, screen-reader,
deployed live access and remote rollback acceptance remain open.

[Pulse 33](../context/waves/2026-10-03-browser-wasm/pulses/pulse-33.md) fixes
cross-tab removal/policy revocation leaving refresh saving enabled. Library
notifications revoke consent without granting it to session-only tabs. Actual
two-tab removal kept the season queryable in memory, and an in-flight schedule
fixture preserved the old saved revision. All 124 browser tests passed.

[Pulse 34](../context/waves/2026-10-03-browser-wasm/pulses/pulse-34.md) adds
transaction-level consent checks to refresh saves, so missed notifications
cannot recreate removed copies or overwrite revoked consent. Two regressions
failed before correction; all 126 tests then passed. Real browser IndexedDB and
production controller/WASM verified these cases with local fixtures.

[Pulse 35](../context/waves/2026-10-03-browser-wasm/pulses/pulse-35.md) adds
revision checks to saved-copy removal. A stale action preserves another tab's
replacement and active pointer; reload/select the current version to remove it.
All 128 tests passed, with actual IndexedDB fixture evidence for both families.

[Pulse 37](../context/waves/2026-10-03-browser-wasm/pulses/pulse-37.md) makes
analysis primary with expandable Data Library, application options and methodology.
Memory/source state remains visible; season loading closes the library and moves
focus to analysis. Desktop and measured 360px keyboard/layout checks passed;
physical mobile and the complete state-composition matrix remain open.

## Browser package resource validation

Before decoding a new season package into owned hockey records, the Rust binding
checks the JSON with a streaming resource visitor. It accepts at most 1,024 UTF-8
bytes per decoded string (including keys), 8 MiB of aggregate decoded text,
10,000 items per array, and 500,000 JSON nodes (keys included). An allocation-free
lexical pass also limits encoded string tokens to 6,144 bytes: six encoded bytes
can represent one decoded ASCII byte with a Unicode escape. The existing 100 MiB
package-byte limit and schema/context validation still apply. Inputs exceeding a
limit are rejected, never truncated; the active query and resident order remain
available. Exactly cached validated revisions reuse their prepared repository.

These limits address normalization amplification; they are not a total-browser
memory guarantee. Across the 75 published packages, measured maxima were 29 bytes
per string, 637,984 aggregate text bytes, 1,004 array items and 106,012 nodes.
Custom imports and old saved packages must meet the new browser transport limits.
Native loaders keep their existing policies and shared hockey normalization.

A local browser reproduction accepted a synthetic 60 MiB player name before this
change and allocated 372.625 MiB of WASM memory. The guarded build rejected the
same package, kept its previous 905-player query, and allocated 67 MiB. These are
single desktop lower-bound observations, not full peak-memory or mobile results.
See the dated resource-validation pulse for build identities and limitations.

Owned staging buffers are explicitly transferred to the worker for season loads,
schedule projections and archive input. Raw season/schedule backup bytes remain
owned by the session; callers transfer a staging copy. Archive conversion returns
its new package buffer by transfer. The client still clones borrowed inputs when
no transfer list is supplied. Session and restored dataset metadata now retain
only six header fields; complete package bytes remain available for save/export.
Legacy saved envelopes with duplicate report arrays still validate against their
raw bytes; those arrays are discarded from display metadata without rewriting
or deleting the saved package. Storage policy and package schema are unchanged.

Activation now takes its six metadata fields from the validated Rust package in
its worker load response, avoiding a second full raw JSON decode in the UI.
Catalog/saved-envelope integrity checks remain in place. This removes one decode,
not all input staging allocations or a proof of full browser peak memory.
## Local browser acceptance from VS Code

The terminal can run a dedicated Chromium browser without the ChatGPT desktop
browser controller. Install the locked development dependencies and browser once:

```powershell
cd icelines-browser
npm ci
npx playwright install chromium
```

Run against a retained, verified CI distribution (the artifact path is relative
to the repository root), or explicitly select the public deployment:

```powershell
npm run acceptance:offline -- --artifact target/wasm-acceptance-6016f77b
npm run acceptance:offline -- --url https://giodl73-repo.github.io/ICELINES/workbench/
```

The runner uses a new temporary browser profile. It saves one public season,
loads another without saving, verifies shell readiness, closes the browser
process, then launches a new process with networking disabled. For local runs
it also stops the HTTP server. It checks saved-season restoration, absence of
the unsaved season from the saved library, a newly applied filter, player detail,
and failure of an uncached network probe. Results and screenshots go to
`target/browser-acceptance-*/`; the report identifies the browser and build.
Profiles are retained in the OS temporary directory for inspection and contain
only the public packages selected by this test.

This is an opt-in acceptance command, separate from mocked/unit CI tests. It
requests public Pages assets when `--url` is selected, never live NHL endpoints.
It does not publish, change the everyday browser profile, measure total process
memory, substitute for a physical phone, or prove remote rollback. Browser
viewport emulation remains distinct from real-device acceptance.

### Windows whole-browser memory measurement

Use the retained distribution and an original public release archive:

```powershell
npm run measure:memory -- --artifact target/wasm-acceptance-6016f77b --archive C:/src/icelines/target/browser-releases/data-20242025.tar.gz
```

This launches an isolated headless Chromium process and samples only that
process tree with Windows OS counters. It records hardware, a blank-browser
baseline, all catalog packages and the eight-window residency limit, regular
and playoff archive imports, warm query/render timings, and engine restart.
Each package phase must have samples; actual sample intervals are reported.
The report and raw samples are saved to `target/browser-memory-*/`.

Private bytes measure private allocations, including nonresident allocations.
Summed working sets can count shared pages more than once. Sample maxima can
miss short spikes, and the sum of per-process lifetime peaks is not a concurrent
group peak. Node, the local HTTP server and the sampler are excluded. The
sampler's own overhead affects timings. These workstation measurements do not
establish physical-phone behavior or an exact instantaneous memory bound.

The command succeeds when measurement completes. The separate
`provisional_250_mib_target` fields state whether the observed counters meet the
plan's provisional target; `completed: true` is not a release-acceptance claim.

Append `--diagnose-gc` to inspect the benchmark's page and engine worker via
Chromium's debugging protocol. This records JS heaps, DOM counters, WASM linear
memory and browser process types, then forces page and worker garbage collection
separately. These interventions help attribute retained allocations; they are
not normal app behavior. Target comparisons exclude all diagnostic phases and
the subsequent engine restart because it follows forced collection. Run without
this flag for normal-workload acceptance. Inspector overhead is also present in
diagnostic runs; compare normal runs when assessing an optimization.

### Team season navigation

Open **Explore a team** and enter a code (for example MTL), or use a team's
shortcut in player details. This replaces the filter with `team.any=CODE`, sets
Minimum GP to 0, and keeps the loaded season/type, skater/goalie selection and
sort. Unknown codes yield an empty result. No additional package is downloaded.
Rust matches any season team, including aggregate traded-skater codes such as
`STL/NYI`. Rows retain full-season totals; this is not a current roster or a
team-only statistical split. The `team=` predicate keeps its existing semantics.
Exports record the actual filter and floor; sharing filter text remains opt-in.
Run `npm run acceptance:team-focus` after a local browser build for the real
Chromium offline/trade/goalie/export/narrow-theme check.

## Seasonal research records in the worker

`seasonalRecords` is a stateless byte-input operation backed by
`BrowserEngine.seasonal_record_catalog`. It uses the same
`icelines_core::view_model::rinkcraft_seasonal_records` evaluator as native Rust.
The caller supplies a verified cohort of official exposure/counts and optional
source-bound EDGE observations. The engine does not acquire tracking data or
certify that a supplied cohort is the NHL population.

```js
const owned = sourceBytes.slice(); // retain original evidence bytes
const catalog = await client.request('seasonalRecords', owned.buffer, [owned.buffer]);
```

Input schema: `icelines.seasonal-record-input.v1`; output schema:
`icelines.seasonal-record-catalog.v1`. Both families remain research candidates.
The input specifies regular-season/all-strength scope, cohort label, exposure
settings and record sources. Limits are 32 MiB and 10,000 skater records. Separate
season/position/metric references and their hashes are returned. No resident
package, capability grade, class or simulation input is changed. This API does
not automatically insert the result into an existing player-profile response.

See [the shared-engine specification](../design/specs/rinkcraft-shared-seasonal-engine.md)
for the protocol, reproduction and actual native/WASM/worker acceptance.
