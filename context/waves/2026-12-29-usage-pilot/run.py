"""Prepare and run the scoped ICELINES discovery and historical-data baseline."""
import argparse
import hashlib
import json
from pathlib import Path
from urllib.request import urlopen

ROOT = "https://giodl73-repo.github.io/ICELINES/"
WORKBENCH = ROOT + "workbench/"
SEASON = "19881989-regular"
SOURCE = "https://www.reddit.com/r/nhl/comments/1s47d6s/"
EXPECTED = {"Wayne Gretzky": (168, 78), "Mario Lemieux": (199, 76)}
PROFILES = {
    "newcomer-phone": ("newcomer", "settle a scoring debate", "first visit", 390, "who scored faster"),
    "historian-desktop": ("historical-reader", "verify a season comparison", "comfortable with stats", 1440, "regular-season P/GP"),
    "fantasy-phone": ("fantasy-manager", "compare production rates", "familiar with current rankings", 430, "points pace"),
    "keyboard-desktop": ("keyboard-reader", "find a historic scoring result", "new to the workbench", 1280, "points per game"),
}


def read(url):
    with urlopen(url, timeout=30) as reply:
        return reply.read()


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def write(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def live_identity():
    build = json.loads(read(WORKBENCH + "build-info.json"))
    manifest = json.loads(read(WORKBENCH + "shell-manifest.json"))
    catalog = read(WORKBENCH + "catalog.json")
    entry = next(item for item in json.loads(catalog)["packages"] if item["id"] == SEASON)
    assets = {item["path"]: item["sha256"] for item in manifest["assets"]}
    if assets["catalog.json"] != digest(catalog) or assets["index.html"] != digest(read(WORKBENCH)):
        raise RuntimeError("Served catalog or workbench shell differs from its manifest")
    if digest(read(WORKBENCH + entry["url"])) != entry["sha256"]:
        raise RuntimeError("Season package differs from its catalog checksum")
    return {
        "commit": build["commit"], "workbench_build": manifest["build"],
        "wasm_sha256": build["wasm_sha256"], "catalog_sha256": digest(catalog),
        "landing_sha256": digest(read(ROOT)), "season": SEASON,
        "season_package_path": entry["url"], "season_package_sha256": entry["sha256"],
        "expected_points_and_games": {name: list(values) for name, values in EXPECTED.items()},
    }


def prepare(folder):
    identity = live_identity()
    write(folder / "target.json", identity)
    revision = f"{identity['commit']} / shell {identity['workbench_build']} / landing {identity['landing_sha256']} / season {identity['season_package_sha256']}"
    profiles, plan = {}, []
    for key, (cohort, goal, familiarity, width, wording) in PROFILES.items():
        profiles[key] = {"cohort": cohort, "goal": goal, "familiarity": familiarity,
                         "context": f"{width}px wide Chromium", "vocabulary": [wording]}
        for task in ("discover", "verify"):
            plan.append({"id": f"{key}-{task}", "profile": key, "cohort": cohort, "task": task,
                         "variant": f"{width}px; {'public landing' if task == 'discover' else 'guided workbench'}"})
    write(folder / "template.json", {
        "schema": "charter.usage.v1", "seed": 42, "profiles": profiles,
        "recommendation": {"target": "sampled ICELINES task", "question": "How likely are you to recommend this workflow to a fan with the same question?"},
        "rating_model": "Fixed task rubric: 9 for observed pass, 5 for observed failure, no rating for blocked. Ratings and comments are synthetic.",
        "tasks": {
            "discover": {"question": "Where can I open the tool to compare two hockey players?", "source_url": SOURCE,
                         "success": "The initially visible landing-page links include a direct workbench entry point."},
            "verify": {"question": "How did Gretzky and Lemieux score in the 1988–89 regular season?", "source_url": SOURCE,
                       "success": "The selected 1988–89 season shows correct points and games for both players, sufficient to calculate raw points per game."},
        },
        "plan": plan,
        "baseline": {"revision": revision, "command": "python run.py run", "environment": "Playwright Chromium, fresh context per assignment", "rows": []},
        "retest": None,
    })


def normalized(text):
    return " ".join(text.split())


def observe(page, task):
    if task == "discover":
        page.goto(ROOT, wait_until="domcontentloaded", timeout=25000)
        links = page.locator("a:visible").evaluate_all(
            "(links) => links.filter(a => /workbench/i.test(a.href + ' ' + a.innerText)).map(a => [a.innerText.trim(), a.href])"
        )
        return {"completed": bool(links), "correct": None, "links": links,
                "reason": "Found a direct visible workbench link." if links else "No initially visible direct workbench link."}
    page.goto(WORKBENCH, wait_until="domcontentloaded", timeout=25000)
    option = page.locator(f'#catalog option[value="{SEASON}"]')
    option.wait_for(state="attached", timeout=25000)
    season = page.locator("#catalog")
    if not season.is_visible():
        season.locator("xpath=ancestor::details[1]/summary").click()
    season.select_option(SEASON)
    page.locator("#load").click()
    table = page.locator("#rows")
    cells = {}
    for name in EXPECTED:
        row = table.get_by_role("row").filter(has_text=name).first
        row.wait_for(state="visible", timeout=30000)
        cells[name] = [normalized(cell) for cell in row.locator("td").all_inner_texts()]
    headers = [normalized(cell).lower() for cell in page.locator("#head th").all_inner_texts()]
    gp = next((i for i, label in enumerate(headers) if label in {"gp", "games played"}), None)
    pts = next((i for i, label in enumerate(headers) if label in {"p", "pts", "points"}), None)
    correct = gp is not None and pts is not None and all(
        max(gp, pts) < len(cells[name]) and (cells[name][pts], cells[name][gp]) == tuple(map(str, values))
        for name, values in EXPECTED.items()
    )
    return {"completed": True, "correct": correct, "headers": headers, "rows": cells,
            "selected_season": season.input_value(), "reason": "Points and games match the expected 1988–89 rows." if correct else "The visible rows could not be reconciled with the expected points and games."}


def run(folder):
    from playwright.sync_api import Error, sync_playwright

    if not (folder / "plan.json").is_file():
        raise RuntimeError("Freeze template.json to plan.json before running the panel")
    identity = json.loads((folder / "target.json").read_text(encoding="utf-8"))
    if live_identity() != identity:
        raise RuntimeError("Published identity changed after the panel was frozen")
    study = json.loads((folder / "template.json").read_text(encoding="utf-8"))
    raw = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        version = browser.version
        for entry in study["plan"]:
            width = PROFILES[entry["profile"]][3]
            with browser.new_context(viewport={"width": width, "height": 900}, service_workers="block") as context:
                page = context.new_page()
                try:
                    observation = observe(page, entry["task"])
                    passed = observation["completed"] and observation["correct"] is not False
                    outcome = "pass" if passed else "fail"
                except Error as error:
                    observation = {"completed": False, "correct": None, "reason": str(error).splitlines()[0],
                                   "status": page.locator("#status").all_text_contents(),
                                   "headings": page.get_by_role("heading").all_text_contents()[:4]}
                    outcome = "blocked"
                raw.append({"id": entry["id"], "task": entry["task"], "width": width, "outcome": outcome, **observation})
                rating = {"pass": 9, "fail": 5, "blocked": None}[outcome]
                study["baseline"]["rows"].append({
                    "id": entry["id"], "outcome": outcome, "evidence": f"observations.json#{entry['id']}",
                    "friction": None if outcome == "pass" else observation["reason"], "rating": rating,
                    "rating_comment": None if rating is None else {"reason": observation["reason"], "drivers": [entry["task"], outcome]},
                })
        browser.close()
    if live_identity() != identity:
        raise RuntimeError("Published identity changed during the run")
    write(folder / "observations.json", {"chromium": version, "observations": raw})
    write(folder / "study.json", study)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["prepare", "run"])
    args = parser.parse_args()
    folder = Path(__file__).resolve().parent
    {"prepare": prepare, "run": run}[args.phase](folder)
