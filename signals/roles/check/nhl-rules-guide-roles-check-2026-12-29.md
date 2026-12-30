---
skill: roles-check
topic: nhl-rules-guide
date: 2026-12-29
roles_used: 7
p1_count: 0
verdict: approved-with-conditions
---

# NHL rules guide role review

SCOUT checked hockey rulings, TAPE checked editions and source authority,
KEEL checked ownership and build paths, BENCH checked reproducibility,
EDGE checked boundary cases, GLASS checked scanability, and broadcast
checked routes, search and Pages behavior. The remaining roles primarily
cover runtime data models, APIs, scoring formulas, Rust internals, or
visual identity. This change uses the existing docs theme and output
structure.

| Role | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| SCOUT | P2 | The 2025–26 guide can be mistaken for the rules of a current game. | Put the scope and the direct 2026–27 edition link at the start. |
| SCOUT | P3 | A numbered summary alone cannot settle conditional cases such as icing during changes. | Added prominent links to the worked penalty, substitution, icing and offside cases. |
| SCOUT | P3 | Rule 74 controls a legal change, while shift credit and goal credit come from official records. | Preserved the caveat and linked the NHL shift and scoring reports. |
| TAPE | P2 | The latest-edition link previously went to a general FAQ. | Verified the official 2026–27 PDF and linked it directly. |
| TAPE | P3 | An accidental PDF page offset would send readers to the wrong rule. | The prior source check confirmed all 87 headings against the official 2025–26 PDF. |
| TAPE | P3 | The guide covers one rulebook edition and the game examples use matching season records. | Kept the edition visible before individual rules. |
| KEEL | P2 | The Rust site generator could erase the Rules nav entry when regenerating MkDocs configuration. | Added the guide to the shared navigation list. |
| KEEL | P2 | The Data link and worked rules scenarios existed only in the rendered Markdown. | Synchronized the link and scenario section with the Data guide source. |
| KEEL | P3 | Native command help is embedded from COMMANDS.md. A second rules copy there would have a separate lifecycle. | Kept the rule explanations in the site guide. |
| BENCH | P2 | Rendering the guide alone leaves landing links, fragment links and staging untested. | Checked a fresh MkDocs build and composed it with the built workbench. |
| BENCH | P3 | Search needs to preserve individual rule entries. | Verified all 87 indexed rule headings in the staged search index. |
| BENCH | P3 | The docs schema expects Usage and Examples sections. | Added both with working in-page links. |
| EDGE | P2 | The workbench-only deployment can publish successfully while retaining an older guide. | Recorded that release behavior and kept publication an explicit separate action. |
| EDGE | P3 | A later change to an auto-generated heading can break an examples link. | Checked every local guide fragment against the rendered IDs. |
| EDGE | P3 | Future rule changes could make an undated scenario misleading. | Retained the edition on the guide and the age of the game examples. |
| GLASS | P3 | An 87-rule reference benefits from entry points based on plays. | Added a short Examples section. |
| GLASS | P3 | Readers need a way to start from general team and player research. | Added a landing-page link. |
| GLASS | P3 | Data and rules are related help topics. | Added the Rules nav item next to Data and linked the source guide. |
| broadcast | P2 | Primary navigation and regenerated landing pages must use the same path. | Linked both to the existing MkDocs route and checked the rendered pages. |
| broadcast | P3 | Rules must be individually addressable for bookmarks and search. | Verified generated anchors and search locations, plus browser navigation to Rule 74 at 390 and 1440 pixels. |
| broadcast | P3 | The composed site must preserve both the guide and the workbench. | Ran the existing stage script against the newly built guide site and the browser distribution. |

The review found no content or integration blocker for local use.
The three amendments were to expose the edition boundary, keep the
landing and navigation generators in sync, and exercise the composed
site. For public use, the guide needs a docs build included in a
publication. The workbench-only workflow preserves the existing docs
baseline. The public USAGE scorecard still requires a published retest.

All four Rust navigation tests passed. The local MkDocs build,
Pages staging check and source synchronization check also passed.
