"""Compare Material search against the verified 100-question replay."""
import argparse
import json
from pathlib import Path

from bs4 import BeautifulSoup

from replay import HERE, collect_search, digest, route, write


CONTROLS = {
    "team": ("Boston Bruins", "teams/BOS/"),
    "rules": ("hand passes", "guides/08-nhl-rules/#rule-79-hand-pass"),
    "metric": ("hockey possession corsi", "guides/04-data/#possession-by-shot-attempts"),
    "technical": (
        "VER-BROWSER-RENDERER-OWNER-INVENTORY-001",
        "vtrace/VERIFICATION/#ver-browser-renderer-owner-inventory-001-alias-aware-moduleisolate-diagnostics",
    ),
}

RULE_CASES = {
    "HK-065": ("rule-10-sticks", ("63 inches", "¾ inch", "one request per stoppage"), 27),
    "HK-075": ("rule-63-delaying-the-game", ("no fixed distance", "make a save", "loose puck"), 105),
    "HK-086": ("rule-85-puck-out-of-bounds", ("same spot", "regardless of who last touched", "separate play"), 143),
}


def check_rule_cases(site):
    path = site / "guides/08-nhl-rules/index.html"
    page = BeautifulSoup(path.read_bytes(), "html.parser")
    cases = {}
    for question, (anchor, phrases, source_page) in RULE_CASES.items():
        heading = page.find("h3", id=anchor)
        if heading is None:
            raise ValueError(f"Missing guide anchor for {question}")
        section = []
        for node in heading.next_siblings:
            if node.name in {"h2", "h3"}:
                break
            if node.name:
                section.append(node)
        text = " ".join(" ".join(node.get_text(" ", strip=True).split()) for node in section)
        source = f"https://media.nhl.com/site/asset/public/ext/2025-26/2025-26Rules.pdf#page={source_page}"
        links = [link["href"] for node in section for link in node.find_all("a", href=True)]
        if not all(phrase in text for phrase in phrases) or source not in links:
            raise ValueError(f"Missing rule details or NHL source for {question}")
        cases[question] = {"route": f"guides/08-nhl-rules/#{anchor}", "official_source": source}
    return cases


def compare(site):
    baseline_path = HERE / "results.json"
    source = baseline_path.read_bytes()
    original = json.loads(source)["questions"]
    rule_cases = check_rule_cases(site)
    questions = {row["id"]: {"question": row["question"], "topic": row["topic"]} for row in original}
    questions.update({key: {"question": query, "topic": "stats"} for key, (query, _) in CONTROLS.items()})
    version, browser, workbench = collect_search(site, questions)
    comparisons = []
    for row in original:
        evidence = row["evidence_route"]
        observed = browser[row["id"]]
        matches = [hit["route"] for hit in observed["results"]]
        rank = matches.index(route(evidence)) + 1 if evidence and route(evidence) in matches else None
        comparisons.append({
            "id": row["id"], "question": row["question"], "verdict": row["verdict"],
            "evidence_route": evidence, "before_rank": row["question_search_top_five_rank"],
            "after_rank": rank, "after_search": observed,
        })
    counts = {}
    for label, subset in (
        ("complete_answers", [row for row in comparisons if row["verdict"] == "answered"]),
        ("all_evidence_routes", [row for row in comparisons if row["evidence_route"]]),
    ):
        counts[label] = {
            "questions": len(subset),
            "before_top_five": sum(row["before_rank"] is not None for row in subset),
            "after_top_five": sum(row["after_rank"] is not None for row in subset),
            "gained": [row["id"] for row in subset if row["after_rank"] and not row["before_rank"]],
            "lost": [row["id"] for row in subset if row["before_rank"] and not row["after_rank"]],
        }
    index = (site / "search/search_index.json").read_bytes()
    published = {
        "baseline_sha256": digest(source), "candidate_index_sha256": digest(index),
        "search_config": json.loads(index)["config"], "chromium": version,
        "counts": counts, "workbench_probes": workbench, "questions": comparisons,
        "rendered_rule_cases": rule_cases,
        "controls": {
            key: {"query": query, "expected": expected, "observed": browser[key]["results"]}
            for key, (query, expected) in CONTROLS.items()
        },
    }
    write(HERE / "search-comparison.json", published)
    print(json.dumps(counts, indent=2))
    for key, (_, expected) in CONTROLS.items():
        if not any(hit["route"] == expected for hit in browser[key]["results"]):
            raise SystemExit(f"Search control missing from the top five: {key}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("site", type=Path)
    args = parser.parse_args()
    compare(args.site.resolve())
