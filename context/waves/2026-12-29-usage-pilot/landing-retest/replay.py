"""Replay frozen landing and historical tasks with a rebuilt landing page."""
import argparse
import json
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from run import PROFILES, ROOT, WORKBENCH, digest, live_identity, observe, write


def prepare(html):
    if not html.is_file():
        raise RuntimeError("Supply the built MkDocs index.html")
    identity = json.loads((HERE.parent / "target.json").read_text(encoding="utf-8"))
    if live_identity() != identity:
        raise RuntimeError("The baseline's deployed workbench or landing page changed")
    study = json.loads((HERE.parent / "study.json").read_text(encoding="utf-8"))
    study["retest"] = {
        "revision": f"local MkDocs landing {digest(html.read_bytes())} / live workbench {identity['workbench_build']}",
        "command": "python -B replay.py run BUILT_INDEX",
        "environment": "Playwright Chromium, rebuilt landing response and deployed workbench",
        "rows": [],
    }
    write(HERE / "template.json", study)


def run(html):
    from playwright.sync_api import sync_playwright

    plan = HERE / "plan.json"
    if not plan.is_file():
        raise RuntimeError("Extend the frozen baseline plan before the retest")
    study = json.loads((HERE / "template.json").read_text(encoding="utf-8"))
    identity = json.loads((HERE.parent / "target.json").read_text(encoding="utf-8"))
    if live_identity() != identity or digest(html.read_bytes()) not in study["retest"]["revision"]:
        raise RuntimeError("Retest inputs changed after preparation")
    results = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        for entry in study["plan"]:
            width = PROFILES[entry["profile"]][3]
            with browser.new_context(viewport={"width": width, "height": 900}, service_workers="block") as context:
                page = context.new_page()
                page.route(ROOT, lambda route: route.fulfill(path=html, content_type="text/html; charset=utf-8"))
                outcome = observe(page, entry["task"])
                if entry["task"] == "discover" and outcome["completed"]:
                    page.get_by_role("link", name="Open the hockey workbench").press("Enter")
                    page.wait_for_url(WORKBENCH, timeout=25000)
                    page.get_by_role("heading", name="League leaders", exact=True).wait_for(timeout=25000)
                    outcome["activated_url"] = page.url
                    outcome["reason"] = "The rebuilt landing page exposes the direct workbench link; keyboard activation opened League leaders."
                passed = outcome["completed"] and outcome["correct"] is not False
                results.append({"id":entry["id"], "width":width, **outcome})
                study["retest"]["rows"].append({
                    "id": entry["id"], "outcome": "pass" if passed else "fail",
                    "evidence": f"observations.json#{entry['id']}",
                    "friction": None if passed else outcome["reason"], "rating": 9 if passed else 5,
                    "rating_comment": {"reason": outcome["reason"], "drivers": [entry["task"], "pass" if passed else "fail"]},
                })
        version = browser.version
        browser.close()
    if live_identity() != identity:
        raise RuntimeError("The deployed workbench changed during the retest")
    write(HERE / "observations.json", {"chromium": version, "rendered_landing_sha256": digest(html.read_bytes()), "observations": results})
    shutil.copyfile(HERE.parent / "observations.json", HERE / "baseline-observations.json")
    write(HERE / "study.json", study)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["prepare", "run"])
    parser.add_argument("html", type=Path)
    args = parser.parse_args()
    {"prepare": prepare, "run": run}[args.phase](args.html.resolve())
