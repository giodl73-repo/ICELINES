"""Run follow-up USAGE checks on the deployed IceLines workbench."""
import argparse
import csv
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from run import WORKBENCH, digest, live_identity, normalized, read, write

TASKS = {
    "peak-coverage": ("HK-001", "Find both regular-season packages needed for the peak comparison (1983–84 and 1992–93)."),
    "fantasy-categories": ("HK-002", "Return a public shortlist using hits, blocks and shots, with those values available for checking."),
    "plus-minus": ("HK-004", "Find an explanation of plus/minus that covers goals for and against while on the ice and excludes ordinary power-play goals."),
    "goalie-accounting": ("HK-005", "Find a statement of how penalty shots affect save percentage and goals-against average."),
    "source-trace": ("HK-018", "Find the loaded season, upstream source, and a visible methodology or evidence section."),
    "pdo": ("HK-023", "Find the shooting-plus-save-percentage definition of PDO and a caveat about treating it as pure luck."),
}
CURRENT = "20252026-regular"
VIEWPORTS = {"phone": 390, "desktop": 1440}
CATEGORY_FILTER = "hits>=100 AND blocks>=100 AND shots>=100"


def target():
    identity = live_identity()
    catalog = json.loads(read(WORKBENCH + "catalog.json"))
    item = next(item for item in catalog["packages"] if item["id"] == CURRENT)
    if digest(read(WORKBENCH + item["url"])) != item["sha256"]:
        raise RuntimeError("Current-season package checksum mismatch")
    return {**identity, "current_package": item["url"], "current_sha256": item["sha256"]}


def prepare():
    identity = target()
    write(HERE / "target.json", identity)
    with (HERE.parent / "questions.csv").open(encoding="utf-8", newline="") as source:
        questions = {row["id"]: row for row in csv.DictReader(source)}
    tasks = {key: {"question": questions[qid]["question"], "source_url": questions[qid]["source_url"], "success": success}
             for key, (qid, success) in TASKS.items()}
    profiles = {key: {"cohort": key, "goal": "Use the public workbench to answer hockey questions",
                      "familiarity": "Guided workbench visit", "context": f"{width}px Chromium",
                      "vocabulary": ["rates", "season", "where did this number come from"]}
                for key, width in VIEWPORTS.items()}
    plan = [{"id": f"{profile}-{task}", "profile": profile, "cohort": profile, "task": task,
             "variant": f"{width}px, guided, 2025–26 regular season for current queries"}
            for profile, width in VIEWPORTS.items() for task in TASKS]
    write(HERE / "template.json", {
        "schema": "charter.usage.v1", "seed": 43, "profiles": profiles,
        "tasks": tasks, "plan": plan, "retest": None,
        "rating_model": "Fixed diagnostic rubric: 9 for a passed criterion, 5 for a failed criterion, missing for a blocked run.",
        "recommendation": {"target": "the sampled IceLines question workflow", "question": "Would you recommend this workflow to a reader with the same question?"},
        "baseline": {"revision": f"{identity['commit']} / shell {identity['workbench_build']} / current {identity['current_sha256']}",
                     "command": "python -B coverage.py run", "environment": "Playwright Chromium, one fresh context per viewport", "rows": []},
    })


def result(passed, reason, **details):
    return {"outcome": "pass" if passed else "fail", "reason": reason, **details}


def collect(page, workbench=WORKBENCH):
    page.goto(workbench, wait_until="domcontentloaded", timeout=25000)
    catalog = page.locator("#catalog")
    page.locator(f'#catalog option[value="{CURRENT}"]').wait_for(state="attached", timeout=25000)
    packages = catalog.locator("option").evaluate_all("(items) => items.map(item => item.value)")
    missing = sorted({"19831984-regular", "19921993-regular"} - set(packages))
    results = {"peak-coverage": result(not missing, "Both season packages are listed." if not missing else "The catalog omits a required season.", missing=missing)}
    if not catalog.is_visible():
        catalog.locator("xpath=ancestor::details[1]/summary").click()
    catalog.select_option(CURRENT)
    page.locator("#load").click()
    page.locator("#rows tr").first.wait_for(state="visible", timeout=25000)
    for label in ("Query guidance", "Sources and methodology"):
        summary = page.get_by_text(label, exact=True)
        if summary.count():
            summary.first.click()
    evidence = normalized(page.locator("#evidence").inner_text())
    data_state = normalized(page.locator("#data-state").inner_text())
    body = normalized(page.locator("main").inner_text()).lower()
    has_season = bool(re.search(r"2025[–-]26|2025[–-]2026|20252026", evidence + " " + data_state))
    has_source = bool(re.search(r"repository|nhl\.com|nhl api", evidence + " " + data_state, re.I))
    has_section = page.get_by_text("Sources and methodology", exact=True).count() > 0
    provenance = has_season and has_source and has_section
    results["source-trace"] = result(provenance, "Source footprint is visible." if provenance else "The loaded season and upstream source were not both identified in the workbench evidence.",
                                     evidence=evidence, data_state=data_state)
    plus_minus = ("plus/minus" in body or "plus-minus" in body) and "on the ice" in body and "power play" in body and "against" in body
    results["plus-minus"] = result(plus_minus, "Found the required elements in the visible guide." if plus_minus else "The visible workbench guide lacked one or more required elements of the plus/minus definition.")
    goalie = "penalty shot" in body and "save percentage" in body and "goals against average" in body
    results["goalie-accounting"] = result(goalie, "Found the penalty-shot accounting terms in the visible guide." if goalie else "The visible workbench guide did not explain penalty-shot accounting for both goalie metrics.")
    pdo = bool(re.search(r"\bpdo\b", body)) and "shooting percentage" in body and "save percentage" in body and ("luck" in body or "regression" in body)
    results["pdo"] = result(pdo, "Found the definition and caveat terms in the visible guide." if pdo else "The visible workbench guide did not show the PDO definition and interpretation caveat together.")
    from playwright.sync_api import TimeoutError

    before_query = {key: page.locator(f"#{selector}").text_content() for key, selector in (("summary", "query-summary"), ("status", "status"))}
    page.locator("#filter").fill(CATEGORY_FILTER)
    page.get_by_role("button", name="Run query").click()
    try:
        page.wait_for_function(
            """(previous) => document.querySelector('#query-summary')?.textContent !== previous.summary || document.querySelector('#status')?.textContent !== previous.status""",
            arg=before_query, timeout=6000,
        )
    except TimeoutError:
        pass
    headers = [normalized(text).lower() for text in page.locator("#head th").all_inner_texts()]
    summary = normalized(page.locator("#query-summary").inner_text())
    status = normalized(page.locator("#status").inner_text())
    visible_rows = page.locator("#rows tr").all_inner_texts()
    category_headers = {"hits", "blocks", "shots"}.issubset(set(headers))
    valid = category_headers and bool(visible_rows) and not re.search(r"failed|unknown|invalid|unsupported|error|unexpected|parse", summary + " " + status, re.I)
    results["fantasy-categories"] = result(
        valid, "The public query returned independently checkable category columns." if valid else "The workbench did not expose a checkable hits, blocks and shots shortlist.",
        filter=CATEGORY_FILTER, status=status, summary=summary, headers=headers, sample_rows=visible_rows[:3])
    return results


def run():
    from playwright.sync_api import sync_playwright

    identity = json.loads((HERE / "target.json").read_text(encoding="utf-8"))
    if not (HERE / "plan.json").is_file() or target() != identity:
        raise RuntimeError("Freeze the study and confirm the deployed identity first")
    study = json.loads((HERE / "template.json").read_text(encoding="utf-8"))
    observations = {}
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        version = browser.version
        for profile, width in VIEWPORTS.items():
            with browser.new_context(viewport={"width": width, "height": 900}, service_workers="block") as context:
                page = context.new_page()
                observations[profile] = collect(page)
        browser.close()
    if target() != identity:
        raise RuntimeError("Deployed identity changed during the pilot")
    for entry in study["plan"]:
        task = entry["task"]
        observation = observations[entry["profile"]][task]
        outcome = observation["outcome"]
        rating = {"pass": 9, "fail": 5, "blocked": None}[outcome]
        study["baseline"]["rows"].append({"id": entry["id"], "outcome": outcome, "evidence": f"observations.json#{entry['profile']}/{task}",
                                          "friction": None if outcome == "pass" else observation["reason"], "rating": rating,
                                          "rating_comment": None if rating is None else {"reason": observation["reason"], "drivers": [task, outcome]}})
    write(HERE / "observations.json", {"chromium": version, "viewports": observations})
    write(HERE / "study.json", study)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["prepare", "run"])
    {"prepare": prepare, "run": run}[parser.parse_args().phase]()
