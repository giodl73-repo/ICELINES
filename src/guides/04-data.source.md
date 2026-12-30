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

## NHL scoring rules and data sources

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

## Bundled data

All 38 supported seasons are compiled into the `icelines` binary using Rust's `include_bytes!()`.
Zero network access required:

```
data/seasons/20252026/bios.json                  ~449 KB
data/seasons/20252026/stats.json                 ~417 KB
data/seasons/20252026/goalie-stats.json          ~22 KB
data/seasons/20252026/playoff-bios.json
data/seasons/20252026/playoff-stats.json
data/seasons/20252026/playoff-goalie-stats.json
(× 38 seasons, excluding the 2004-05 lockout)
```

Bundled data is refreshed during release/data-prep work and published with each release.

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

MoneyPuck publishes free season CSVs. Fetch once per season:

```bash
icelines fetch money-puck
```

After fetching, these metrics appear in `query leaders`:

```bash
icelines query leaders --sort xgf-pct --gp-min 40 --top 15   # possession leaders
icelines query leaders --sort cf-pct --pos D --top 20         # defensive possession D
icelines query leaders --sort xg-per-60 --pos F --top 10      # shot quality creators
```

If MoneyPuck data hasn't been fetched, these metrics return "—" gracefully.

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
