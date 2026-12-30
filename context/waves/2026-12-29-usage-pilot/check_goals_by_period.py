"""Verify IceLines period and strength splits against NHL game summaries."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import time
from urllib.error import URLError
from urllib.request import urlopen

DATE = "2025-10-07"
EXPECTED = {
    2025020001: {"P1": 3, "P2": 1, "P3": 1},
    2025020002: {"P1": 1, "P2": 0, "P3": 2},
    2025020003: {"P1": 0, "P2": 3, "P3": 2},
}


EXPECTED_STRENGTH = {
    2025020001: {"even strength": 4, "power play": 1},
    2025020002: {"even strength": 1, "empty net": 2},
    2025020003: {"even strength": 3, "power play": 2},
}


# NHL Game Summary, Power Plays and Even Strength tables. Strength time is
# pooled in team-seconds, so shared even-strength clock time counts twice.
NHL_SUMMARY = {
    2025020001: {"power_play_opportunities": 5, "power_play_team_seconds": 582, "even_strength_team_seconds": 6036, "even_strength_goals": 4},
    2025020002: {"power_play_opportunities": 3, "power_play_team_seconds": 360, "even_strength_team_seconds": 6480, "even_strength_goals": 3},
    2025020003: {"power_play_opportunities": 10, "power_play_team_seconds": 1043, "even_strength_team_seconds": 5114, "even_strength_goals": 3},
}


def request_report(port, route, process):
    for attempt in range(35):
        try:
            with urlopen(f"http://127.0.0.1:{port}{route}", timeout=4) as response:
                return json.load(response)
        except URLError as error:
            if process.poll() is not None or attempt == 34 or getattr(error, "code", None):
                raise
            time.sleep(0.2)


def run(executable, data_root, check_html):
    observations = []
    slate = Counter()
    strength_totals = Counter()
    with socket.socket() as reserved:
        reserved.bind(("127.0.0.1", 0))
        port = reserved.getsockname()[1]
    options = {"creationflags": subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {}
    env = dict(os.environ, ICELINES_DATA_ROOT=str(data_root))
    command = [str(executable), "serve", "--port", str(port), "--no-open", "--no-live"]
    with subprocess.Popen(command, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **options) as child:
        try:
            for game_id, expected in EXPECTED.items():
                report = request_report(port, f"/api/v1/game/{game_id}/scoring", child)
                data = report["data"]
                authority = report["meta"]["source_authority"]
                assert data["game_id"] == game_id, report["route"]
                assert authority["coverage_state"] == "covered", authority
                periods = {row["label"]: row["summary"]["goals"] for row in data["period_summaries"]}
                assert periods == expected, (game_id, periods, expected)
                assert data["summary"]["goals"] == sum(expected.values()), game_id
                strength = {
                    row["label"]: row["summary"]["goals"]
                    for row in data["strength_summaries"]
                    if row["summary"]["goals"]
                }
                assert strength == EXPECTED_STRENGTH[game_id], (game_id, strength)
                if check_html:
                    assert "does_not_include_strength_state_time" in authority["limitations"]
                    assert "does_not_include_power_play_opportunities" in authority["limitations"]
                    with urlopen(f"http://127.0.0.1:{port}/game/{game_id}/scoring", timeout=6) as response:
                        page = response.read().decode("utf-8")
                    assert 'id="by-period">Goals by period<' in page
                    assert 'id="by-strength">Scoring by strength<' in page
                    assert "Power-play conversion requires opportunities" in page
                raw = data_root / "play_by_play" / DATE / f"{game_id}.json"
                observations.append({
                    "game_id": game_id,
                    "period_goals": periods,
                    "strength_goals": strength,
                    "source_authority": authority["source"],
                    "coverage_state": authority["coverage_state"],
                    "play_by_play_sha256": hashlib.sha256(raw.read_bytes()).hexdigest(),
                    "reference": f"https://www.nhl.com/scores/htmlreports/20252026/GS{game_id % 1000000:06}.HTM",
                })
                slate.update(periods)
                strength_totals.update(strength)
            tonight = request_report(port, f"/api/v1/tonight/intel?date={DATE}", child)["data"]
            regulation_winners = tonight["regulation_winners"]
            assert regulation_winners == {"completed_games": 3, "goals_by_period": [1, 1, 1]}, regulation_winners
            assert tonight["natural_hat_tricks"] == {"completed_games": 3, "matches": []}
            natural_date = "2026-10-13"
            response = request_report(port, f"/api/v1/tonight/intel?date={natural_date}", child)
            natural_hat_tricks = response["data"]["natural_hat_tricks"]
            assert natural_hat_tricks["completed_games"] == 13, natural_hat_tricks
            assert [(row["game_id"], row["player_id"], row["period"]) for row in natural_hat_tricks["matches"]] == [(2026020091, 8480801, 2)], natural_hat_tricks
            if check_html:
                with urlopen(f"http://127.0.0.1:{port}/tonight/intel?date={natural_date}", timeout=6) as response:
                    page = response.read().decode("utf-8")
                assert 'id="natural-hat-tricks">Natural hat tricks in one period<' in page
                assert "Games checked: 13. Matches: 1." in page
                assert "Brady Tkachuk" in page
            high_sticking = tonight["high_sticking"]
            assert high_sticking == {"calls": 1, "completed_games": 3}, high_sticking
            if check_html:
                with urlopen(f"http://127.0.0.1:{port}/tonight/intel?date={DATE}", timeout=6) as response:
                    page = response.read().decode("utf-8")
                assert 'id="winning-goals">Game-winning goals by period<' in page
                assert all(f'<tr><th scope="row">{period}</th><td>1</td></tr>' in page for period in (1, 2, 3))
                assert 'id="high-sticking">High-sticking penalties<' in page
                assert "1 call across 3 completed cached games (0.33 per game)" in page
            games_without_matches = tonight["three_shot_hat_tricks"]
            assert games_without_matches == {"completed_boxscores": 3, "matches": []}, games_without_matches
            hat_trick_date = "2025-10-23"
            response = request_report(port, f"/api/v1/tonight/intel?date={hat_trick_date}", child)
            hat_tricks = response["data"]["three_shot_hat_tricks"]
            assert hat_tricks["completed_boxscores"] == 12, hat_tricks
            assert [(match["game_id"], match["player_id"]) for match in hat_tricks["matches"]] == [(2025020116, 8479390)], hat_tricks
            match = hat_tricks["matches"][0]
            game_href = f"/game/{match['game_id']}"
            box_score = request_report(port, f"/api/v1{game_href}", child)["data"]
            skater = next(row for row in box_score["home_top_skaters"] if row["player_id"] == match["player_id"])
            assert (skater["goals"], skater["plus_minus"]) == (3, 2), skater
            if check_html:
                with urlopen(f"http://127.0.0.1:{port}/tonight/intel?date={hat_trick_date}", timeout=6) as response:
                    page = response.read().decode("utf-8")
                assert 'id="three-shot-hat-tricks">Three goals on three shots<' in page
                assert "Games checked: 12. Matches: 1." in page
                assert "/player/8479390" in page
                assert f'href="{game_href}">game box score</a>' in page
                with urlopen(f"http://127.0.0.1:{port}{game_href}", timeout=6) as response:
                    page = response.read().decode("utf-8")
                assert f'href="/player/8479390">{skater["player_name"]}</a> (R) - 3G 0A 3P - 2' in page
            comeback_date = "2026-05-24"
            comeback_href = "/game/2025030323"
            comeback_report = request_report(port, f"/api/v1{comeback_href}/scoring", child)["data"]
            goals = [
                (row["period"], row["time_in_period"], row["away_score"], row["home_score"])
                for row in comeback_report["events"] if row["kind"] == "goal"
            ]
            assert goals == [
                (1, "03:21", 1, 0), (1, "07:03", 2, 0), (1, "13:15", 3, 0),
                (2, "00:19", 3, 1), (2, "04:05", 3, 2), (2, "12:46", 3, 3),
                (3, "08:21", 3, 4), (3, "19:01", 3, 5),
            ], goals
            if check_html:
                with urlopen(f"http://127.0.0.1:{port}{comeback_href}", timeout=6) as response:
                    page = response.read().decode("utf-8")
                assert f'href="{comeback_href}/scoring#event-detail">Score after each goal<' in page
                with urlopen(f"http://127.0.0.1:{port}{comeback_href}/scoring", timeout=6) as response:
                    page = response.read().decode("utf-8")
                assert "Score after goal (away–home)" in page
                displayed_scores = re.findall(r"<td>Goal</td>\s*<td>\w+</td>\s*<td>(\d+–\d+)</td>", page)
                assert displayed_scores == [f"{away}–{home}" for _, _, away, home in goals], displayed_scores
                assert re.search(r"<td>Shot on goal</td>\s*<td>\w+</td>\s*<td>—</td>", page)
            playoff_shots = []
            for game_id, away, home, away_goals, home_goals, away_shots, home_shots in (
                (2025030131, "OTT", "CAR", 0, 2, 22, 29),
                (2025030141, "PHI", "PIT", 3, 2, 20, 18),
                (2025030161, "MIN", "DAL", 6, 1, 29, 28),
            ):
                game_href = f"/game/{game_id}"
                game = request_report(port, f"/api/v1{game_href}", child)["data"]
                assert (game["away_abbrev"], game["home_abbrev"], game["away_score"], game["home_score"]) == (
                    away, home, away_goals, home_goals
                ), game
                scoring = request_report(port, f"/api/v1{game_href}/scoring", child)
                assert scoring["meta"]["source_authority"]["coverage_state"] == "covered"
                team_shots = {
                    row["label"]: row["summary"]["shots_on_goal"]
                    for row in scoring["data"]["team_summaries"]
                }
                assert team_shots == {away: away_shots, home: home_shots}, team_shots
                if game_id == 2025030131:
                    shot_gaps = scoring["data"]["regulation_shot_gaps"]
                    assert shot_gaps == [
                        {"team": "CAR", "from_elapsed_seconds": 1852, "to_elapsed_seconds": 2719},
                        {"team": "OTT", "from_elapsed_seconds": 1421, "to_elapsed_seconds": 2336},
                    ], shot_gaps
                winner = away if game["away_score"] > game["home_score"] else home
                playoff_shots.append({
                    "game_id": game_id, "winner": winner, "winner_shots": team_shots[winner],
                    "team_shots": team_shots,
                    "official_reference": f"https://www.nhl.com/scores/htmlreports/20252026/GS{game_id % 1000000:06}.HTM",
                })
                if check_html:
                    with urlopen(f"http://127.0.0.1:{port}{game_href}", timeout=6) as response:
                        game_page = response.read().decode("utf-8")
                    assert f'href="{game_href}/scoring#by-team">Shots on goal by team<' in game_page
                    with urlopen(f"http://127.0.0.1:{port}{game_href}/scoring", timeout=6) as response:
                        page = response.read().decode("utf-8")
                    assert 'id="by-team">By team<' in page
                    if game_id == 2025030131:
                        assert 'id="shot-gaps">Longest gaps between shots on goal<' in page
                        assert '<th scope="row">OTT</th><td>23:41</td><td>38:56</td><td>15:15</td>' in page
                        assert '<th scope="row">CAR</th><td>30:52</td><td>45:19</td><td>14:27</td>' in page
                        assert f'href="{game_href}/scoring#shot-gaps">Gaps between shots on goal<' in game_page
                    for team, goals_scored, shots in ((away, away_goals, away_shots), (home, home_goals, home_shots)):
                        assert f'<td>{team}</td><td class="numeric">{goals_scored}</td><td class="numeric">{shots}</td>' in page
            minimum_shots = min(row["winner_shots"] for row in playoff_shots)
            assert minimum_shots == 20
            assert [row["winner"] for row in playoff_shots if row["winner_shots"] == minimum_shots] == ["PHI"]
        finally:
            child.terminate()
    with executable.open("rb") as stream:
        binary_digest = hashlib.file_digest(stream, "sha256").hexdigest()
    reference = Counter()
    for summary in NHL_SUMMARY.values():
        reference.update(summary)
    power_play_goals = strength_totals["power play"]
    reference_sample = {
        **reference,
        "power_play_goals": power_play_goals,
        "power_play_conversion": power_play_goals / reference["power_play_opportunities"],
        "power_play_goals_per_60_team_minutes": power_play_goals * 3600 / reference["power_play_team_seconds"],
        "even_strength_goals_per_60_team_minutes": reference["even_strength_goals"] * 3600 / reference["even_strength_team_seconds"],
        "source": "NHL Game Summary denominators transcribed for this fixture; the IceLines API does not supply them",
    }
    output = {
        "questions": ["HK-009", "HK-010", "HK-015", "HK-016", "HK-021", "HK-022"],
        "scope": "Regulation periods across the three NHL games on 2025-10-07",
        "version": subprocess.check_output([str(executable), "--version"], text=True).strip(),
        "executable_sha256": binary_digest,
        "observations": observations,
        "slate_goal_counts": dict(slate),
        "slate_strength_goal_counts": dict(strength_totals),
        "regulation_winners": regulation_winners,
        "natural_hat_tricks": {
            "date": natural_date,
            "official_reference": "https://www.nhl.com/news/florida-panthers-columbus-blue-jackets-game-recap-october-13-2026",
            **natural_hat_tricks,
        },
        "high_sticking": high_sticking,
        "three_shot_hat_trick_control": {"date": DATE, **games_without_matches},
        "three_shot_hat_tricks": {
            "date": hat_trick_date,
            "official_reference": "https://www.nhl.com/scores/htmlreports/20252026/ES020116.HTM",
            **hat_tricks,
        },
        "updated_html_checked": check_html,
        "regulation_shot_gaps": {
            "related_question": "HK-020",
            "date": "2026-04-18",
            "game_id": 2025030131,
            "official_reference": "https://www.nhl.com/scores/htmlreports/20252026/PL030131.HTM",
            "gaps": shot_gaps,
        },
        "playoff_winner_shots": {
            "related_question": "HK-054",
            "date": "2026-04-18",
            "games": playoff_shots,
            "minimum_winner_shots": minimum_shots,
        },
        "comeback_scoring": {
            "related_question": "HK-042",
            "date": comeback_date,
            "game": comeback_href,
            "away_team": "COL",
            "home_team": "VGK",
            "official_reference": "https://www.nhl.com/scores/htmlreports/20252026/GS030323.HTM",
            "goals": [
                {"period": period, "time": time_in_period, "away_score": away, "home_score": home}
                for period, time_in_period, away, home in goals
            ],
        },
        "single_game_plus_minus": {
            "related_question": "HK-012",
            "date": hat_trick_date,
            "game": game_href,
            "official_reference": "https://www.nhl.com/scores/htmlreports/20252026/ES020116.HTM",
            "player_id": skater["player_id"],
            "goals": skater["goals"],
            "plus_minus": skater["plus_minus"],
        },
        "official_summary_rate_example": reference_sample,
    }
    evidence = Path(__file__).with_name("goals-by-period.json")
    evidence.write_text(json.dumps(output, indent=2) + "\n", encoding="utf-8")
    print(f"All {len(observations)} reports matched the NHL summaries. Periods: {dict(slate)}. Strength: {dict(strength_totals)}. Regulation winners: {regulation_winners}. High-sticking: {high_sticking}. Three-shot matches: {hat_tricks}. Natural matches: {natural_hat_tricks}.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--data-root", type=Path, default=Path.home() / ".icelines/data")
    parser.add_argument("--check-html", action="store_true", help="Also verify the updated templates using a rebuilt executable")
    args = parser.parse_args()
    run(args.executable.resolve(), args.data_root.resolve(), args.check_html)
