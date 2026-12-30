# Data Sources and History

IceLines uses the NHL public API exclusively for first-party data,
with optional MoneyPuck integration for advanced metrics.

The [NHL rules guide](08-nhl-rules.md) explains all 87 numbered rules
in the 2025–26 edition.

---

## Data architecture

```
NHL API (free, public)
├── api-web.nhle.com/v1/
│   ├── /roster/{TEAM}/{SEASON}   → headshots, positions, sweater numbers
│   ├── /schedule/now             → tonight's games + upcoming week
│   └── /player/{ID}/landing      → player landing page (bio)
└── api.nhle.com/stats/rest/en/
    ├── /skater/bios              → nationality, draft, age, height/weight
    ├── /skater/summary           → G, A, GP, PP, SH, GWG, shots, TOI, FO%
    └── /skater/realtime          → hits, blocks, giveaways, takeaways, PIM

MoneyPuck (free CSV, optional)
└── moneypuck.com/moneypuck/playerData/seasonSummary/{YEAR}/regular/skaters.csv
    → xG, Corsi For%, Fenwick For%, xGF% (5v5 situation)
```

No API keys. No authentication. No rate limits for normal use.

---

## What's in each data source

### NHL bios (`fetch stats`)

Player biographical data: full name, position, birth date, nationality,
shooting hand, draft year/round/pick, height, weight, province of birth,
first NHL season (rookie detection).

### NHL stats (`fetch stats`)

Per-season statistics: G, A, Pts, GP, PP goals/pts, SH goals/pts,
GWG, OT goals, shots, shooting%, +/-, TOI per game, faceoff win%.

Pass `--type {regular|playoff|both}` to pick which game-type to fetch.
Default is `regular`; `playoff` writes co-located `playoff-bios.json` /
`playoff-stats.json` next to the regular files; `both` runs the full
pipeline twice into one snapshot.

```bash
icelines fetch stats   --season 20242025 --type playoff
icelines fetch goalies --season 20242025 --type playoff
icelines fetch all     --season 20242025 --type both       # full season-end snapshot
```

`--type playoff` skips realtime and MoneyPuck — the NHL realtime feed
is regular-season-only, and MoneyPuck has no playoff endpoint.

### NHL realtime (`fetch realtime`)

Physical and two-way stats: hits, blocked shots, missed shots,
giveaways, takeaways, penalty minutes.

### MoneyPuck (`fetch money-puck`)

Advanced shot metrics computed from play-by-play:
- `xG` — individual expected goals (all situations)
- `CF%` — Corsi For% at 5v5 (shot attempt share while on ice)
- `FF%` — Fenwick For% at 5v5 (unblocked shot attempt share)
- `xGF%` — Expected Goals For% at 5v5 (on-ice shot quality share)

These are silo'd — stored separately, optional, gracefully absent when not fetched.

---

## How possession and PDO are calculated

### Possession by shot attempts

Corsi For percentage (CF%) estimates territorial control from shot
attempts. For the selected game state, divide attempts for by attempts
for plus attempts against. Count goals, saved shots, misses, and blocked
attempts. If a team has 34 attempts for and 31 against at five-on-five,
its CF% is 34 ÷ 65, or 52.3%. Fenwick For percentage (FF%) uses the
same calculation with blocked attempts excluded. These are possession
proxies. Puck-possession time is a separate tracking measurement.
[NHL team analytics explainer](https://www.nhl.com/kraken/news/beyond-box-score-intro-to-hockey-analytics-335471754)

### What PDO says about puck luck

PDO adds a team's shooting percentage and save percentage over the same
game state, commonly five-on-five. For example, 9% shooting plus 92% saves
is 101 on the 100-point scale. The shot-weighted league benchmark is 100
when both rates use the same pool of shots on goal. Short samples can
swing with a few goals or saves, so extreme results often move toward
typical levels as the sample grows. Shooting skill, goaltending and shot
quality can also sustain differences. Use PDO as a prompt to inspect both
rates and their samples.
[PDO analytics primer](https://dobberhockey.com/2023/11/16/analytics-advantage-demystifying-and-using-pdo-to-find-fantasy-value/)

### NHL scoring rules and data sources

The NHL [stat glossary](https://www.nhl.com/info/hockey-glossary)
explains how official stats such as assists, shots on goal and game-winning
goals are credited. For scorer responsibilities and playing rules, open
the season-specific official rulebook from [NHL Rules and FAQs](https://www.nhl.com/info/frequently-asked-questions).
The [NHL video rulebook](https://www.nhl.com/info/video-rulebook) illustrates
how selected rules are applied. In the IceLines workbench, expand
**Sources and methodology** after loading a dataset to see the season's
source and coverage limits.

### Can a team decline an NHL penalty?

No. Under the 2025–26 NHL rules, the referee imposes the penalty.
If the offending team controls the puck, the referee stops play
immediately. Otherwise the referee signals a delayed call and stops
play when that team gains control.
[NHL Rule 15.1](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=38)

If the non-offending team scores during the delay, the rule determines
which penalty is served. At equal strength, a single delayed minor is
washed out. A delayed double minor ordinarily leaves two minutes to
serve. If the offending team was already short-handed on an eligible
minor, the goal ends the eligible minor with the least time remaining
and the newly signaled penalty is assessed.
[NHL Rules 15.2–15.3](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=38)
· [NHL Rule 15.4](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=39)
· [NHL Rule 18.2](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=40)

### Who comes out of the penalty box after a goal?

Under NHL Rule 16.2, check whether the team scored against was
short-handed and serving a minor or bench minor that was reducing
its on-ice strength. If both conditions hold, the eligible minor
segment with the least time remaining expires. A major keeps running,
and a penalty-shot goal releases nobody. A team playing 4-on-4 on
coincidental minors is at equal strength.
[NHL Rule 16.2](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=39)
· [NHL Rule 24.6](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=52)

| Situation | Result |
| --- | --- |
| A 5-on-3 goal while one skater is serving the first half of a double minor and that segment has less time left than the other skater's minor | The first half ends. The second half starts immediately, both skaters stay in the box, and the 5-on-3 continues. |
| A 5-on-3 goal while a major and an ordinary minor are running | The minor ends and the major continues. |
| A goal at 4-on-4 before the whistle for a newly signaled single minor | The two coincidental minors continue, and the newly signaled minor is washed out. |

When a third skater takes a penalty while two clocks are running,
the third clock waits for one of the running penalties to end.
With three successive minors and continuous play, the first clock's
expiration starts the third clock while the team stays at three
skaters. At the next expiration the first skater can return as the
fourth skater, and at the last expiration the second can return as
the fifth. The remaining skater waits for a stoppage. The same
clock-order rule applies to a major, which runs for its full time
through goals. If a major and minor begin at the same stoppage for
different skaters on one team, the timekeeper records the minor first.
[NHL Rule 26](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=53)
· [NHL Table 12 examples](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=155)

For a game example, Colorado's Brock Nelson took a minor at 19:19
of the first period on May 24, 2026. Mark Stone scored for Vegas on
the power play at 0:19 of the second, ending the minor with one
minute left on the clock.
[NHL game summary](https://www.nhl.com/scores/htmlreports/20252026/GS030323.HTM)

### What clears a delayed offside?

Under the 2025–26 NHL rules, the linesperson waves off a delayed
offside when all attackers are clear of the attacking zone at the
same time, or when the defending team moves the puck out to neutral
ice. An attacker tagging up from inside the zone can clear by touching
the blue line with a skate blade. The puck can stay in the attacking
zone while the attackers tag up. Wait for the linesperson to lower
their arm before re-entering.
[NHL Rule 83.3](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=138)

The puck's position and the skater's tag-up have separate tests.
For entry, the whole puck must cross the attacking edge of the
blue line. For a tag-up, the rule specifies skate contact with the
line itself, even while the puck remains inside.
[NHL Rules 83.1 and 83.3](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=137)

If a defender's clearing pass accidentally hits an attacker still
inside the zone while delayed offside is active, play stops for
offside. Rule 83.3 uses contact with the puck, so intent is irrelevant.
It also calls for a whistle if an attacker goes for a loose puck,
forces the defending puck carrier deeper into the zone, or is about
to make physical contact with that carrier during the delay.
[NHL Rule 83.3](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=138)

### Can a line change wave off icing?

A line change by itself leaves the icing test in place. If a player
at even strength releases the puck three feet short of the center
red line, the team has yet to gain the line. The puck on the stick
must reach the red line. There is no distance allowance for a
release near the line.
[NHL Rule 81.1](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=133)

If the puck continues past the far goal line, hybrid icing depends
on who the linesperson judges would reach it first. If a receiving
skater could have played it before the goal line, the linesperson
waves it off. This includes a skater who lets the puck go by during
a change to avoid a too-many-players call. If fresh defenders can
only retrieve it beyond the goal line, that playable-puck exception
does not apply. The goalie's attempt to play it can independently
wave off icing. After an icing call, the offending team generally
cannot change before the faceoff.
[NHL Rules 81.1, 81.3 and 81.4](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=134)
· [NHL Rule 81.5](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=135)

---

## Find goals by period

In the local web dashboard, open a game from **Scores** and select
**Goals by period**. Read the Goals column across
P1, P2 and P3 to compare regulation periods. Overtime and shootout
events have their own rows when present.

If the report says play-by-play is missing, use its cache-load control
or fetch a specific date before reopening the report:

~~~bash
icelines fetch play-by-play --date 2025-10-07
icelines serve
~~~

The game report describes one game. Team and player scoring reports
use their selected window and cached games. Check the source coverage
before drawing conclusions about a full season.

## Compare scoring by strength

Open **Scoring by strength** on a game page. This uses the same cached
play-by-play as the period report. The strength label uses the team credited with the event. A shorthanded goal appears under penalty kill. **By situation**
keeps the exact skater count visible, such as 5-on-4 versus 5-on-3. Events
with a goalie absent appear under **Empty net** and retain the raw NHL
situation code. The code alone cannot distinguish a pulled-goalie extra
attacker from a penalty advantage.

Choose the denominator that answers your question:

| Question | Calculation |
| --- | --- |
| How often did shots on goal score? | Goals divided by shots on goal at the same strength. The report shows this as Shot %. |
| What share of power-play chances converted? | Power-play goals divided by official power-play opportunities. |
| How quickly did teams score at each strength? | Goals divided by the time played at that strength, scaled to a common number of minutes. |

Use the official strength designation for goalie-absent goals when
calculating official power-play conversion or even-strength rates. A
rate comparison also needs time played in both states. A count of goals or penalties alone cannot supply
that denominator. [NHL glossary](https://www.nhl.com/info/hockey-glossary)

## How frequent is high-sticking?

In the local dashboard, choose a date under **Scores** and open
**High-sticking counts**. The report divides high-sticking
calls by completed cached games with classifiable penalty records. A
double minor counts as one call. A date with no qualifying cache shows
that the data is unavailable.

Use `icelines fetch play-by-play --date YYYY-MM-DD` to populate the cache
for the selected date. This describes the games in that cache. A
league-wide frequency needs verified game coverage across the period
being compared. [NHL Rule 60](https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page=103)

## Find three goals on three shots

From **Scores**, choose **Three goals on three shots** for a date.
IceLines searches the NHL skater box scores for exactly three goals and
exactly three shots on goal. The report shows the number of final box
scores covered and links each match to its game. Missed and blocked
attempts are outside the shots-on-goal count.

If no box scores qualify, populate the cache for the selected date:

~~~bash
icelines fetch boxscore --date 2025-10-23
icelines serve
~~~

The October 23 example includes Taylor Raddysh, who scored three times
on three shots. Macklin Celebrini scored three on five in the same game.
The report's count applies to the selected date and covered box scores.
[NHL event summary](https://www.nhl.com/scores/htmlreports/20252026/ES020116.HTM)

## Find the longest gap between shots on goal

Open a game from **Scores**, then select **Gaps between shots on goal**.
The report compares consecutive recorded shots on goal for each team
in regulation. Goals count as shots on goal. The gap uses elapsed game
time, including gaps across periods and excluding intermissions.
Time before a team's first shot and after its last shot is outside
this measure.

On April 18, 2026, Ottawa went **15:15** between shots against
Carolina, from 3:41 to 18:56 of the second period. The report displays
those endpoints as 23:41 and 38:56 elapsed.
[NHL play-by-play](https://www.nhl.com/scores/htmlreports/20252026/PL030131.HTM)

## Compare shots on goal by team

Open a finished game from **Scores**, then select **Shots on goal by
team**. Use the final score on the game page to identify the winner
and read that team's **Shots on goal** total in the scoring report.
The total includes goals and saved shots. Missed and blocked shots
appear separately.

On April 18, 2026, Philadelphia won with 20 shots on goal, the fewest
among that day's three playoff winners. Carolina and Minnesota each
won with 29. To load the same slate, run
`icelines fetch boxscore --date 2026-04-18` and
`icelines fetch play-by-play --date 2026-04-18`.
[Philadelphia](https://www.nhl.com/scores/htmlreports/20252026/GS030141.HTM)
· [Carolina](https://www.nhl.com/scores/htmlreports/20252026/GS030131.HTM)
· [Minnesota](https://www.nhl.com/scores/htmlreports/20252026/GS030161.HTM)

## Follow a game's score after each goal

Open the game from **Scores** and select **Score after each goal**.
In the scoring report's **Event detail** table, the score is always
away team first, home team second. A dash indicates that the row has
no goal score.

On May 24, 2026, Colorado led Vegas 3–0 after the first period.
The table shows Vegas tying it 3–3 in the second and winning 5–3.
Use `icelines fetch play-by-play --date 2026-05-24` if the scoring
report needs the game's events.
[NHL game summary](https://www.nhl.com/scores/htmlreports/20252026/GS030323.HTM)

## Find a skater's plus/minus for one game

Open the game from **Scores** and find the skater under **Away skaters**
or **Home skaters**. The number after the goals, assists, and points
line is the skater's plus/minus for that game. The game view lists five
skaters per team by points. Use the NHL Event Summary's **+/−** column
for the full lineup.

For the October 23, 2025 example above, follow Taylor Raddysh's
**game box score** link in **Three goals on three shots**. His line is
`3G 0A 3P - 2`, meaning three goals and a plus/minus of **+2**.
The dash before the 2 separates the fields.
[NHL event summary](https://www.nhl.com/scores/htmlreports/20252026/ES020116.HTM)

## Which period has the most game-winning goals?

In **Scores**, select **Game-winning goals by period** for a date.
IceLines reads completed, cached regulation games and reconciles their
goal events with the final score. For a 4–2 finish, the winning team's
third goal counts, even if the other team scored its second goal later.
The report lists the count in each period and how many games qualified.
Overtime, shootouts, and incomplete scoring feeds are excluded.

Use `icelines fetch play-by-play --date YYYY-MM-DD` to load the selected
date. The count describes the cached sample. A season-wide comparison
requires complete schedule and play-by-play coverage.
[NHL game-winning goal definition](https://www.nhl.com/info/hockey-glossary)

## Find natural hat tricks in one period

In **Scores**, select **Natural hat tricks** for a date. A natural hat
trick is three consecutive goals by one player with no goal by anyone
else in between. This report requires all three in the same period
and lists a player once per game. The current sample covers completed
cached games decided in regulation with all scorers identified.

Use `icelines fetch play-by-play --date YYYY-MM-DD` to cache the day.
On October 13, 2026, Brady Tkachuk scored three straight goals in
the second period against Columbus. Use the games-checked count to
interpret the report's scope.
[NHL definition](https://www.nhl.com/news/hat-trick-traces-its-history-back-to-19th-century-291661800)
· [NHL game recap](https://www.nhl.com/news/florida-panthers-columbus-blue-jackets-game-recap-october-13-2026)

## Bundled data

All 38 supported seasons are compiled into the `icelines` binary using Rust's `include_bytes!()`.
Zero network access required:

```
data/seasons/20252026/bios.json                  ~449 KB
data/seasons/20252026/stats.json                 ~417 KB
data/seasons/20252026/goalie-stats.json          ~22 KB
data/seasons/20252026/playoff-bios.json          (Hart.6.3 — 2026-05-02)
data/seasons/20252026/playoff-stats.json
data/seasons/20252026/playoff-goalie-stats.json
(× 38 seasons, excluding the 2004-05 lockout)
```

Bundled data is refreshed during release/data-prep work and published with each release.

The 2025-26 playoff files ship as `[]` until the Stanley Cup is contested;
the loader surfaces a clean `MissingBundle{Playoff}` error in that state.

---

## Historical seasons

The same 38 seasons can be refreshed from GitHub Releases, back to 1987-88:

```bash
icelines data install --seasons 38      # full history
icelines data install --season 19931994 # Gretzky's last great LA season
icelines data list                      # show what's installed
```

Installed data lives in `~/.icelines/seasons/YYYYZZZZ/`.

### Era guide

```
`````proof:tree kind=taxonomy indent-width=2
root: NHL Eras
- Gretzky-trade era (1987–1999)
  - Gretzky to LA (1988), Lemieux peak, 1994-95 lockout
- Pre-cap era (2000–2004)
  - Salary explosion, 30-team league, classic rivalries
- Lockout & cap era (2005–present)
  - Salary cap introduced, analytics revolution
  - Ovechkin + Crosby rookies (2005-06)
  - McDavid + Eichel rookies (2015-16)
  - Analytics mainstream (2018+)
```
```

### Why historical data matters

- **Contract comps**: Find what comparable players earned at age 24 in 2015
- **Generational comparison**: McDavid vs Gretzky pace at same age
- **Draft class analysis**: How does 2022 stack up against 2015?
- **Multi-season aggregation**: 10-year totals reveal true sustained excellence

---

## MoneyPuck integration

MoneyPuck publishes free regular-season CSVs. Fetch one season, or fetch a
bounded historical window ending at the selected season:

```bash
icelines fetch money-puck
icelines fetch money-puck --season 20252026 --seasons 5
```

After fetching, these metrics appear in `query leaders`:

```bash
icelines query leaders --sort xgf-pct --gp-min 40 --top 15   # possession leaders
icelines query leaders --sort cf-pct --pos D --top 20         # defensive possession D
icelines query leaders --sort xg-per-60 --pos F --top 10      # shot quality creators
```

If MoneyPuck data hasn't been fetched, these metrics return "—" gracefully.
Historical season queries read the sealed MoneyPuck snapshot matching the
requested season when one exists; they do not reuse the active season's xG rows.

---

## Snapshot store

`icelines fetch` creates named, sealed snapshots in `~/.icelines/snapshots/`:

```bash
icelines snapshot list        # all snapshots with tier, date, sealed status
icelines snapshot verify      # re-verify SHA-256 integrity hashes
icelines snapshot show <name> # full detail (files, hashes, parent chain)
icelines snapshot use <name>  # switch to a different snapshot
```

Snapshots are immutable after sealing. Each snapshot has:
- SHA-256 integrity hash per file
- Parent chain (stats snapshot links to its rosters snapshot)
- Tier classification (Rosters → Stats → Realtime → Contracts → MoneyPuck)

If a snapshot exists, it takes precedence over bundled data automatically.

---

## Refresh cadence

```
`````proof:tree kind=org indent-width=2
root: Data freshness
- Current season (bundled)
  - refreshed: release/data-prep workflow before publishing
  - use case: cold start, no fetch required
- Current season (snapshot)
  - refreshed: whenever you run icelines fetch stats
  - use case: latest stats mid-week
- Historical seasons (bundled or installed)
  - refreshed: only when a corrected bundle is intentionally published
  - use case: multi-season queries, comps research
```
```
