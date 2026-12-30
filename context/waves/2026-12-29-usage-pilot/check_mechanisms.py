"""Validate the current-season UI and sourced guide answers in a local composition."""
import argparse
from collections import Counter
import json
import mimetypes
from pathlib import Path
from urllib.parse import urljoin, urlsplit

from playwright.sync_api import sync_playwright

REPO = Path(__file__).resolve().parents[3]
HOME = "http://localhost:18761/ICELINES/"
CHECKS = {
    "HK-004": ("guides/01-query/", "How plus/minus is calculated", ("even-strength", "shorthanded", "power play")),
    "HK-019": ("guides/01-query/", "Why a goal can have two assists", ("two teammates", "primary assist", "secondary assist")),
    "HK-025": ("guides/04-data/", "Possession by shot attempts", ("attempts for plus attempts against", "blocked", "52.3%")),
    "HK-023": ("guides/04-data/", "What PDO says about puck luck", ("shooting percentage", "save percentage", "sample")),
    "HK-018": ("guides/04-data/", "NHL scoring rules and data sources", ("stat glossary", "official rulebook", "Sources and methodology")),
    "HK-032": ("guides/05-comps-history/", "NHL wild cards and standings tiebreakers", ("two highest-ranked", "wild-card view", "same division")),
    "HK-037": ("guides/05-comps-history/", "NHL wild cards and standings tiebreakers", ("regulation wins", "head-to-head", "goal differential")),
}


def serve(route, docs, compiled):
    path = urlsplit(route.request.url).path.removeprefix("/ICELINES/")
    if path == "component-fixture.html":
        route.fulfill(content_type="text/html; charset=utf-8", body='<section id="player-comparison"></section>')
        return
    if path == "workbench/":
        file = REPO / "icelines-browser/index.html"
    elif path.startswith("workbench/src/"):
        file = compiled / path.removeprefix("workbench/src/")
    elif path.startswith("workbench/"):
        file = REPO / "icelines-browser/dist" / path.removeprefix("workbench/")
    else:
        file = docs / (path + "index.html" if not path or path.endswith("/") else path)
    if not file.is_file():
        route.fulfill(status=404, body="")
        return
    mime = {".js": "application/javascript", ".wasm": "application/wasm", ".json": "application/json", ".html": "text/html; charset=utf-8"}
    route.fulfill(path=file, content_type=mime.get(file.suffix) or mimetypes.guess_type(file.name)[0] or "application/octet-stream")


def guide_check(page, key):
    relative, heading, terms = CHECKS[key]
    page.goto(HOME + relative, wait_until="domcontentloaded")
    title = page.get_by_role("heading", name=heading)
    assert title.is_visible(), (key, page.title(), page.url)
    body = title.evaluate("""heading => {
        const text = [];
        for (let node = heading.nextElementSibling; node && !/^H[1-6]$/.test(node.tagName); node = node.nextElementSibling) text.push(node.innerText);
        return text.join(' ');
    }""")
    assert all(term in body for term in terms), (key, body)
    return {"question": key, "page": relative, "heading": heading, "confirmed_terms": terms}


def load_published_projection(browser):
    from run import WORKBENCH, live_identity

    pinned = json.loads(Path(__file__).with_name("target.json").read_text(encoding="utf-8"))
    assert live_identity() == pinned
    with browser.new_context(accept_downloads=True, service_workers="block") as context:
        page = context.new_page()
        page.goto(WORKBENCH, wait_until="domcontentloaded")
        page.locator('#catalog option[value="20252026-regular"]').wait_for(state="attached", timeout=25000)
        if not page.locator("#catalog").is_visible():
            page.locator("#catalog").locator("xpath=ancestor::details[1]/summary").click()
        page.locator("#catalog").select_option("20252026-regular")
        page.locator("#load").click()
        page.locator("#rows tr").first.wait_for(timeout=25000)
        with page.expect_download() as download:
            page.locator("#export-json").click()
        data = json.loads(Path(download.value.path()).read_text(encoding="utf-8"))
    rows = data["rows"]
    assert len(rows) >= 2 and rows[0]["player_id"] != rows[1]["player_id"]
    return rows[:2]


def workbench_check(page, rows):
    page.goto(HOME + "component-fixture.html")
    page.evaluate("""async rows => {
        const { PlayerComparison, renderComparison } = await import('./workbench/src/comparison.js');
        const context = { revision: 'fixture', season: 20252026, season_type: 'regular', goalies: false };
        const selection = new PlayerComparison();
        selection.setContext(context);
        rows.forEach(row => selection.add(row, context));
        renderComparison(document.querySelector('#player-comparison'), selection, context, 'Published workbench rows', () => {});
    }""", rows)
    note = page.locator("#comparison-context").inner_text()
    assert "2025–26 · Regular season · Skaters" in note, note
    names = [row["name"] for row in rows]
    assert all(name in page.locator("#player-comparison").inner_text() for name in names)
    page.goto(HOME + "workbench/", wait_until="domcontentloaded")
    page.get_by_text("Sources and methodology", exact=True).click()
    links = []
    for label, heading in (
        ("Plus/minus and scoring definitions", "How plus/minus is calculated"),
        ("Possession, PDO and NHL sources", "How possession and PDO are calculated"),
    ):
        link = page.get_by_role("link", name=label, exact=True)
        assert link.is_visible()
        links.append((label, heading, urljoin(page.url, link.get_attribute("href"))))
    for label, heading, destination in links:
        page.goto(destination, wait_until="domcontentloaded")
        assert page.get_by_role("heading", name=heading).is_visible(), (label, destination)
    return {"comparison_context": note, "players": names,
            "comparison_scope": "Local presentation component using actual rows exported by the pinned deployed workbench",
            "methodology_links": [{"link": label, "heading": heading} for label, heading, _ in links]}


def run(docs, compiled):
    index = json.loads((docs / "search/search_index.json").read_text(encoding="utf-8"))["docs"]
    counts = Counter(section["title"] for section in index)
    assert all(counts[heading] == 1 for _, heading, _ in CHECKS.values())
    runs = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        rows = load_published_projection(browser)
        for width in (390, 1440):
            with browser.new_context(viewport={"width": width, "height": 900}, service_workers="block") as context:
                context.route(HOME + "**", lambda route: serve(route, docs, compiled))
                page = context.new_page()
                runs.append({"width": width, "guide_checks": [guide_check(page, key) for key in CHECKS],
                             "workbench": workbench_check(page, rows)})
        report = {"chromium": browser.version, "dataset": "20252026-regular", "runs": runs}
        browser.close()
    Path(__file__).with_name("mechanisms-local.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("Seven indexed answers, both Workbench reference links, and the current-season comparison passed on both viewports")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("docs", type=Path)
    parser.add_argument("compiled", type=Path)
    args = parser.parse_args()
    run(args.docs, args.compiled)
