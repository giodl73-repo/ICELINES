"""Evaluate all 100 sourced questions against published IceLines answer surfaces."""
import argparse
from collections import Counter
import csv
import html
import json
import math
from pathlib import Path
import re
import sys
from urllib.parse import urljoin

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from run import ROOT, digest, live_identity, read, write

INDEX_URL = ROOT + "search/search_index.json"
STOP = set("a an and are at both by can did do does ever for from had has have hockey how i ice in is it its nhl of on or that the their there these this times to up used was way were what when where which who why will with would".split())
PARTIAL = {
    "HK-001": "The verified 1988–89 comparison is a usable same-season answer. The peak-season probe found the 1983–84 package absent.",
    "HK-002": "The landing page exposes fantasy rankings. The category probe did not return inspectable hits, blocks and shots columns, and no league-availability input was verified.",
    "HK-018": "The workbench shows the selected season, repository source and data caveats. The pilot did not establish a link to official NHL stat-collector instructions.",
}


def inputs():
    with (HERE.parent / "questions.csv").open(encoding="utf-8", newline="") as file:
        questions = {row["id"]: row for row in csv.DictReader(file)}
    with (HERE / "rubric.csv").open(encoding="utf-8", newline="") as file:
        rubric = {row["id"]: row for row in csv.DictReader(file)}
    if len(questions) != 100 or questions.keys() != rubric.keys():
        raise RuntimeError("Expected the same 100 question IDs in the bank and rubric")
    return questions, rubric


def prepare():
    questions, rubric = inputs()
    identity = live_identity()
    identity["search_index_sha256"] = digest(read(INDEX_URL))
    identity["question_bank_sha256"] = digest((HERE.parent / "questions.csv").read_bytes())
    identity["browser_probe_sha256"] = digest((HERE.parent / "coverage/observations.json").read_bytes())
    identity["rubric_sha256"] = digest((HERE / "rubric.csv").read_bytes())
    write(HERE / "target.json", identity)
    tasks = {key: {"question": question["question"], "source_url": question["source_url"],
                   "success": rubric[key]["required_answer"]} for key, question in questions.items()}
    plan = [{"id": key, "profile": f"reader-{row['topic']}", "cohort": row["topic"], "task": key,
             "variant": "Published search corpus plus matching retained workbench probes"}
            for key, row in questions.items()]
    write(HERE / "template.json", {
        "schema": "charter.usage.v1", "seed": 44, "tasks": tasks, "plan": plan, "retest": None,
        "baseline": {"revision": f"{identity['commit']} / shell {identity['workbench_build']} / docs {identity['search_index_sha256']}",
                     "command": "python -B evaluate.py run",
                     "environment": "Published ICELINES documentation search plus retained browser probes", "rows": []},
    })


def tokens(value):
    return {word for word in re.findall(r"[a-z0-9]+", html.unescape(value.lower())) if len(word) > 1 and word not in STOP}


def build_index(source):
    docs = []
    for doc in json.loads(source)["docs"]:
        if doc["location"].startswith(("plans/", "specs/")):
            continue
        title = re.sub("<[^>]+>", "", doc["title"])
        docs.append((urljoin(ROOT, doc["location"]), title, tokens(title), tokens(doc["text"])))
    counts = Counter(term for _, _, title, body in docs for term in title | body)
    return docs, counts


def search(docs, counts, question, requirement):
    query = tokens(question)
    context = tokens(requirement)
    hits = []
    for url, title, title_terms, body_terms in docs:
        matches = (query | context) & (title_terms | body_terms)
        if not matches:
            continue
        score = sum((3 if term in title_terms else 1) * (2 if term in query else 1) / math.log2(2 + counts[term])
                    for term in matches)
        hits.append((score, url, title, sorted(matches)))
    return [{"url": url, "title": title, "matched_terms": matches}
            for _, url, title, matches in sorted(hits, key=lambda hit: (-hit[0], hit[1]))[:2]]


def run():
    if not (HERE / "plan.json").is_file():
        raise RuntimeError("Freeze template.json to plan.json before evaluation")
    questions, rubric = inputs()
    target = json.loads((HERE / "target.json").read_text(encoding="utf-8"))
    source = read(INDEX_URL)
    raw_probes = (HERE.parent / "coverage/observations.json").read_bytes()
    if (digest(raw_probes) != target["browser_probe_sha256"]
            or digest(source) != target["search_index_sha256"]
            or digest((HERE.parent / "questions.csv").read_bytes()) != target["question_bank_sha256"]
            or digest((HERE / "rubric.csv").read_bytes()) != target["rubric_sha256"]):
        raise RuntimeError("The published search index or frozen input changed")
    if any(live_value != target[key] for key, live_value in live_identity().items()):
        raise RuntimeError("The published workbench changed")
    docs, counts = build_index(source)
    probes = json.loads(raw_probes)["viewports"]
    reviews = json.loads((HERE / "review.json").read_text(encoding="utf-8"))
    if set(reviews) != set(questions):
        raise RuntimeError("Question-level review must cover every question")
    study = json.loads((HERE / "template.json").read_text(encoding="utf-8"))
    rows = []
    for key, question in questions.items():
        rule = rubric[key]
        review = reviews[key]
        probe = rule["probe"]
        hits = search(docs, counts, question["question"], rule["required_answer"])
        browser = {viewport: tasks[probe]["outcome"] for viewport, tasks in probes.items()} if probe else {}
        verdict = review["verdict"]
        reason = review["reason"]
        if verdict == "partial":
            reason = PARTIAL.get(key, reason)
        outcome = {"answered": "pass", "partial": "fail", "not_demonstrated": "fail", "outside_scope": "blocked"}[verdict]
        rows.append({"id": key, "question": question["question"], "topic": question["topic"], "source_url": question["source_url"],
                     "verdict": verdict, "required_answer": rule["required_answer"], "reason": reason,
                     "gap": rule["capability"], "search_candidates": hits, "browser_probe": probe, "browser_outcomes": browser})
        study["baseline"]["rows"].append({"id": key, "outcome": outcome, "evidence": f"results.json#{key}", "friction": reason if outcome != "pass" else None})
    write(HERE / "results.json", {"search_sections": len(docs), "verdict_counts": dict(Counter(row["verdict"] for row in rows)), "questions": rows})
    with (HERE / "results.csv").open("w", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["id", "question", "topic", "verdict", "required_answer", "reason", "candidate_page", "question_source"])
        for row in rows:
            writer.writerow([row["id"], row["question"], row["topic"], row["verdict"], row["required_answer"], row["reason"],
                             row["search_candidates"][0]["url"] if row["search_candidates"] else "", row["source_url"]])
    write(HERE / "study.json", study)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["prepare", "run"])
    {"prepare": prepare, "run": run}[parser.parse_args().phase]()
