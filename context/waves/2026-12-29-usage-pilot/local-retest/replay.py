"""Replay the original 100 tasks against a locally staged ICELINES site."""
import argparse
from collections import Counter
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import csv
import html
import json
from pathlib import Path
import re
import runpy
import shutil
import sys
from threading import Thread
from urllib.parse import unquote, urlsplit

from bs4 import BeautifulSoup
from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
WAVE = HERE.parent
AUDIT = WAVE / "audit"
sys.path.insert(0, str(AUDIT))
from evaluate import inputs, digest, write

OUTCOME = {"answered": "pass", "partial": "fail", "not_demonstrated": "fail", "outside_scope": "blocked"}
PHONE_TOPICS = {"rules_and_officiating", "equipment_and_play"}
PROFILE_NEEDS = {
    "stats": ("Check a number and its denominator", "Reads box scores and compares rates", ["sample", "rate", "shots"]),
    "fantasy": ("Find an available category pickup", "Manages a league and tracks weekly needs", ["waivers", "hits", "blocks"]),
    "history_and_league": ("Verify a record or playoff format", "Knows league structure and wants sources", ["playoff series", "era", "record"]),
    "rules_and_officiating": ("Settle a call while watching a game", "Understands play but rarely opens a rulebook", ["whistle", "tag up", "penalty"]),
    "equipment_and_play": ("Resolve a gear or playing question", "Recreational player looking for practical help", ["stick", "skate", "equipment"]),
}


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def copyfile(self, source, output):
        try:
            super().copyfile(source, output)
        except (BrokenPipeError, ConnectionAbortedError, ConnectionResetError):
            pass


def local_identity(site):
    files = {
        "landing": site / "index.html",
        "search_index": site / "search/search_index.json",
        "workbench": site / "workbench/shell-manifest.json",
        "games": WAVE / "goals-by-period.json",
        "questions": WAVE / "questions.csv",
        "rubric": AUDIT / "rubric.csv",
        "adjudications": HERE / "review.txt",
        "published_results": AUDIT / "results.json",
        "browser_replay": Path(__file__),
        "workbench_probe": WAVE / "coverage/coverage.py",
    }
    return {label: digest(path.read_bytes()) for label, path in files.items()}


def prepare(site):
    identity = local_identity(site)
    write(HERE / "target.json", identity)
    shutil.copyfile(AUDIT / "results.json", HERE / "baseline-results.json")
    study = json.loads((AUDIT / "study.json").read_text(encoding="utf-8"))
    for row in study["baseline"]["rows"]:
        row["evidence"] = row["evidence"].replace("results.json#", "baseline-results.json#", 1)
    study["rating_model"] = (
        "Synthetic diagnostic ratings: 9 for a complete answer in the top five, "
        "8 for a complete answer reached with a known route, 7 for a partial answer, "
        "4 for an in-scope answer not demonstrated, and unrated outside scope."
    )
    study["recommendation"] = {
        "target": "local IceLines question workflow",
        "question": "Would you recommend this workflow to someone asking the same question?",
    }
    study["profiles"] = {
        f"reader-{topic}": {
            "cohort": topic, "goal": goal, "familiarity": familiarity,
            "context": f"{390 if topic in PHONE_TOPICS else 1440}px Chromium, starting at the landing page",
            "vocabulary": words,
        }
        for topic, (goal, familiarity, words) in PROFILE_NEEDS.items()
    }
    study["retest"] = {
        "revision": f"local search {identity['search_index']} / native fixture {identity['games']}",
        "command": "python -B replay.py run STAGED_SITE",
        "environment": "Local MkDocs and staged workbench, Chromium site search, reviewed answers, native fixture, synthetic recommendation ratings",
        "rows": [],
    }
    write(HERE / "template.json", study)


def collect_search(site, questions):
    found = {}
    workbench_results = {}
    probe_workbench = runpy.run_path(str(WAVE / "coverage/coverage.py"))["collect"]
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHandler, directory=str(site))) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            origin = f"http://127.0.0.1:{server.server_port}"
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch()
                version = browser.version
                for width in (390, 1440):
                    page = browser.new_page(viewport={"width": width, "height": 900})
                    page.route("**/*", lambda route: route.continue_() if route.request.url.startswith(origin) else route.abort())
                    page.goto(origin, wait_until="domcontentloaded")
                    if width == 390:
                        page.locator("header label.md-header__button[for=__search]").click()
                    search = page.locator("[data-md-component=search-query]")
                    links = page.locator(".md-search-result__link")
                    search.click()
                    search.fill("hockey rules")
                    search.press("End")
                    links.first.wait_for(state="attached", timeout=8000)
                    for key, question in questions.items():
                        if (question["topic"] in PHONE_TOPICS) != (width == 390):
                            continue
                        search.fill("")
                        search.press("End")
                        page.wait_for_function("""() =>
                            document.querySelector('.md-search-result__meta')?.textContent.includes("start searching")
                        """)
                        search.fill(question["question"])
                        search.press("End")
                        page.wait_for_function(r"""() => {
                            const meta = document.querySelector('.md-search-result__meta');
                            return meta && /\b(?:matching|match|no matching|no results)\b/i.test(meta.textContent);
                        }""", timeout=8000)
                        results = links.evaluate_all(
                            "nodes => nodes.slice(0, 5).map(a => [a.href, a.querySelector('h1,h2,h3')?.textContent ?? a.textContent])"
                        )
                        found[key] = {"width": width, "results": [
                            {"route": route(href), "title": title.strip()} for href, title in results
                        ]}
                    workbench_results[str(width)] = probe_workbench(page, origin + "/workbench/")
                    print(f"Completed {width}px search and workbench replay.", flush=True)
                    page.close()
                browser.close()
        finally:
            server.shutdown()
            thread.join()
    return version, found, workbench_results


def route(url):
    parts = urlsplit(url)
    return unquote(parts.path.lstrip("/") + ("#" + parts.fragment if parts.fragment else ""))


def review_index(site):
    by_title = {}
    for item in json.loads((site / "search/search_index.json").read_bytes())["docs"]:
        title = html.unescape(re.sub(r"<[^>]*>", "", item["title"]))
        by_title[title] = item["location"]
        if item["location"].startswith("guides/08-nhl-rules/#rule-"):
            by_title[re.match(r"Rule (\d+)", title)[1]] = item["location"]
    return by_title


def verified_page(site, location):
    path, _, fragment = location.partition("#")
    page = BeautifulSoup((site / path / "index.html").read_bytes(), "html.parser")
    if fragment and not page.find(id=fragment):
        raise RuntimeError(f"Missing evidence anchor: {location}")


def run(site):
    if not (HERE / "plan.json").is_file():
        raise RuntimeError("Extend the frozen audit plan before running the replay")
    identity = json.loads((HERE / "target.json").read_bytes())
    if identity != local_identity(site):
        raise RuntimeError("Local inputs changed after preparation")
    questions, rubric = inputs()
    baseline_copy = (HERE / "baseline-results.json").read_bytes()
    if digest(baseline_copy) != identity["published_results"]:
        raise RuntimeError("Copied baseline does not match the published audit scorecard")
    baseline = {row["id"]: row for row in json.loads(baseline_copy)["questions"]}
    by_title = review_index(site)
    overrides = {}
    for line in (HERE / "review.txt").read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            number, verdict, title, reason = line.split("|", 3)
            location = by_title[title] if title else None
            if location:
                verified_page(site, location)
            overrides[f"HK-{number}"] = (verdict, location, reason)
    version, search, workbench = collect_search(site, questions)
    study = json.loads((HERE / "template.json").read_bytes())
    rows = []
    for key, question in questions.items():
        old = baseline[key]
        verdict, evidence, reason = overrides.get(key, (old["verdict"], None, old["reason"]))
        hits = search[key]["results"]
        results = [hit["route"] for hit in hits]
        hit_rank = results.index(route(evidence)) + 1 if evidence and route(evidence) in results else None
        assisted = bool(evidence and hit_rank is None)
        capability = rubric[key]["capability"]
        if verdict == "outside_scope":
            obstacle = "outside_scope"
        elif assisted:
            obstacle = "answer_missing_from_top_five"
        elif verdict == "answered":
            obstacle = "none"
        elif capability in {"event-data", "partial"}:
            obstacle = "data_or_required_scope"
        else:
            obstacle = "answer_detail"
        rows.append({
            "id": key, "question": question["question"], "topic": question["topic"],
            "source_url": question["source_url"], "required_answer": rubric[key]["required_answer"],
            "published_verdict": old["verdict"], "verdict": verdict, "reason": reason,
            "evidence_route": evidence, "question_search_top_five_rank": hit_rank,
            "first_observed_obstacle": obstacle, "search": search[key],
            "workbench_probe": rubric[key]["probe"] or None,
        })
        row = {"id": key, "outcome": OUTCOME[verdict], "evidence": f"results.json#{key}",
               "friction": reason if verdict != "answered" or assisted else None}
        if verdict != "outside_scope":
            rating = {"answered": 8 if assisted else 9, "partial": 7, "not_demonstrated": 4}[verdict]
            discovery = "I needed a direct route to reach the relevant section. " if assisted else ""
            row.update(rating=rating, rating_comment={
                "reason": f"Synthetic replay comment. {discovery}{reason}",
                "drivers": [question["topic"], obstacle, verdict],
            })
        study["retest"]["rows"].append(row)
    if identity != local_identity(site):
        raise RuntimeError("Local inputs changed during the replay")
    report = {
        "chromium": version,
        "verdict_counts": dict(Counter(row["verdict"] for row in rows)),
        "first_obstacles": dict(Counter(row["first_observed_obstacle"] for row in rows)),
        "workbench_probes": workbench,
        "questions": rows,
    }
    write(HERE / "results.json", report)
    with (HERE / "results.csv").open("w", encoding="utf-8", newline="") as file:
        columns = [key for key in rows[0] if key != "search"]
        writer = csv.DictWriter(file, fieldnames=columns, extrasaction="ignore", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    write(HERE / "study.json", study)
    print(report["verdict_counts"], report["first_obstacles"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("prepare", "run"))
    parser.add_argument("site", type=Path)
    arguments = parser.parse_args()
    {"prepare": prepare, "run": run}[arguments.phase](arguments.site.resolve())
