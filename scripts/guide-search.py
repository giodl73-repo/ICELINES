"""Add hockey vocabulary to sections in Material's generated search index."""
import json
from pathlib import Path

from mkdocs.plugins import event_priority


# Section links stay stable even when a display heading changes.
GUIDE_TERMS = {
    "01-query/#how-plusminus-is-calculated": ["plus minus", "plusminus", "goal differential"],
    "01-query/#why-a-goal-can-have-two-assists": ["assists", "secondary assist", "primary assist"],
    "03-fantasy/#finding-waiver-wire-pickups": ["waiver wire", "category pickups"],
    "04-data/#what-pdo-says-about-puck-luck": ["PDO", "puck luck"],
    "04-data/#possession-by-shot-attempts": ["Corsi", "Fenwick", "puck possession"],
    "04-data/#how-frequent-is-high-sticking": ["high sticking", "high stick penalties"],
    "04-data/#find-goals-by-period": ["goals by period", "scoring by period"],
    "04-data/#find-three-goals-on-three-shots": ["three goals three shots", "hat trick three shots"],
    "04-data/#find-the-longest-gap-between-shots-on-goal": ["shot drought", "without a shot", "shotless"],
    "04-data/#compare-shots-on-goal-by-team": ["fewest shots", "winning team shots"],
    "04-data/#follow-a-games-score-after-each-goal": ["comeback", "running score", "five goal deficit"],
    "04-data/#which-period-has-the-most-game-winning-goals": ["game winning goals", "game winner period"],
    "04-data/#find-natural-hat-tricks-in-one-period": ["natural hat trick", "natural hat tricks"],
    "04-data/#who-comes-out-of-the-penalty-box-after-a-goal": [
        "comes out penalty box", "penalty ends after goal", "double minor",
    ],
    "04-data/#what-clears-a-delayed-offside": ["delayed offside", "offsides", "tag up", "tagging up"],
    "04-data/#can-a-line-change-wave-off-icing": ["icing", "ice the puck", "waive icing"],
    "04-data/#can-a-team-decline-an-nhl-penalty": ["decline penalty", "declined penalty", "refuse penalty"],
    "05-comps-history/#nhl-wild-cards-and-standings-tiebreakers": [
        "wild card", "wild cards", "tie breaking", "tiebreaker", "tiebreaking",
    ],
    "08-nhl-rules/#rule-5-team": ["two goaltenders", "two goalies"],
    "08-nhl-rules/#rule-6-captain-and-alternate-captains": [
        "captain", "captains", "captain duties", "captain roles", "alternate captain",
    ],
    "08-nhl-rules/#rule-9-uniforms": ["white jersey", "colored jersey", "coloured jersey", "sweater colours"],
    "08-nhl-rules/#rule-10-sticks": ["illegal stick", "stick measurement", "stick dimensions"],
    "08-nhl-rules/#rule-17-bench-minor-penalties": ["serve bench minor", "serve too many men penalty"],
    "08-nhl-rules/#rule-38-coachs-challenge": ["challenges", "coach challenge", "unlimited challenges"],
    "08-nhl-rules/#rule-59-cross-checking": ["cross checking", "crosscheck"],
    "08-nhl-rules/#rule-61-slashing": ["slashing", "slash"],
    "08-nhl-rules/#rule-63-delaying-the-game": ["goalie freeze puck", "cover the puck", "goalie freezing"],
    "08-nhl-rules/#rule-68-illegal-substitution": ["illegal substitution", "illegal substitutions"],
    "08-nhl-rules/#rule-74-too-many-players-on-the-ice": [
        "on the fly changes", "too many men", "five foot rule",
    ],
    "08-nhl-rules/#rule-76-faceoffs": ["face off circle", "faceoff circle", "thrown out of faceoff"],
    "08-nhl-rules/#rule-79-hand-pass": ["hand pass", "hand passes"],
    "08-nhl-rules/#rule-85-puck-out-of-bounds": [
        "puck going out of bounds", "directly off faceoff", "retake the draw",
    ],
}


@event_priority(-100)
def on_post_build(config):
    path = Path(config.site_dir) / "search/search_index.json"
    index = json.loads(path.read_text(encoding="utf-8"))
    pending = {f"guides/{key}": terms for key, terms in GUIDE_TERMS.items()}
    for entry in index["docs"]:
        location = entry["location"]
        if location.startswith("vtrace/"):
            entry.setdefault("boost", 0.2)
        terms = pending.pop(location, None)
        if terms:
            entry["tags"] = list(dict.fromkeys([*entry.get("tags", []), *terms]))
    if pending:
        raise ValueError("Guide search terms reference missing sections: " + ", ".join(sorted(pending)))
    path.write_text(json.dumps(index, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
