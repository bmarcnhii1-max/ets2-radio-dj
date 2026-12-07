import json

import server


def _profile(monkeypatch, name, artists, tags=None):
    monkeypatch.setitem(
        server.taste_store["profiles"],
        name,
        {"artists": artists, "tags": tags or {}, "updated": 0},
    )


def test_liked_artist_scores_above_neutral_and_disliked_artist(monkeypatch):
    _profile(monkeypatch, "p", {"loved": 8.0, "skipped": -5.0})
    monkeypatch.setattr(server, "get_artist_tags", lambda artist, fetch=True: [])

    loved, _ = server.score_candidate_pick("p", {"artist": "Loved"})
    neutral, _ = server.score_candidate_pick("p", {"artist": "Unknown"})
    skipped, _ = server.score_candidate_pick("p", {"artist": "Skipped"})

    assert loved > neutral > skipped


def test_genre_match_raises_unknown_artist_with_truthful_reason(monkeypatch):
    _profile(monkeypatch, "p", {}, {"shoegaze": 1.0})
    monkeypatch.setattr(server, "get_artist_tags", lambda artist, fetch=True: ["shoegaze"] if artist == "New Artist" else [])

    score, reason = server.score_candidate_pick("p", {"artist": "New Artist"})
    baseline, _ = server.score_candidate_pick("p", {"artist": "No Tags"})

    assert score > baseline
    assert reason == "Знакомый звук: shoegaze"


def test_recent_artist_penalty_changes_rank_and_reason(monkeypatch):
    _profile(monkeypatch, "p", {"recent": 2.0})
    monkeypatch.setattr(server, "get_artist_tags", lambda artist, fetch=True: [])

    recent, reason = server.score_candidate_pick("p", {"artist": "Recent"}, {"recent": 3})
    other, _ = server.score_candidate_pick("p", {"artist": "Other"}, {})

    assert recent < other
    assert reason == "Недавно звучал этот артист"


def test_recent_artist_counts_use_only_matching_profile_history(monkeypatch):
    monkeypatch.setattr(server, "history_store", {"profiles": {
        "p": [
            {"videoId": "v1", "artist": "A"},
            {"videoId": "v2", "artist": "A"},
            {"videoId": "v3", "artist": "B"},
        ],
        "other": [{"videoId": "v4", "artist": "C"}],
    }})
    monkeypatch.setattr(server, "played_tracks_history", [
        {"videoId": "v5", "artist": "C"},
        {"videoId": "v6", "artist": "D", "profile_name": "p"},
        {"videoId": "v7", "artist": "E", "profile_name": "other"},
    ])
    monkeypatch.setattr(server, "current_playing_item", {"videoId": "v8", "artist": "F"})

    assert server.recent_artist_counts("p", limit=20) == {"a": 2, "b": 1, "d": 1}
    assert server.recent_artist_counts("other", limit=20) == {"c": 1, "e": 1}


def test_recent_artist_counts_obey_window_and_deduplicate_video_ids(monkeypatch):
    monkeypatch.setattr(server, "history_store", {"profiles": {
        "p": [
            {"videoId": f"v{i}", "artist": f"artist-{i}"}
            for i in range(25)
        ] + [{"videoId": "v0", "artist": "duplicate"}],
    }})

    assert server.recent_artist_counts("p", limit=20) == {
        f"artist-{i}": 1 for i in range(20)
    }


def test_empty_history_and_missing_candidate_metadata_are_safe(monkeypatch):
    monkeypatch.setattr(server, "history_store", {"profiles": {}})
    monkeypatch.setattr(server, "get_artist_tags", lambda artist, fetch=True: [])
    _profile(monkeypatch, "empty", {})

    assert server.recent_artist_counts("missing") == {}
    score, reason = server.score_candidate_pick("empty", {})

    assert score == 1.2
    assert reason == "Новое для тебя"


def test_scoring_does_not_mutate_taste_file_or_store(monkeypatch, tmp_path):
    path = tmp_path / "taste.json"
    legacy = {"profiles": {"p": {"artists": {"legacy": 2.0}, "updated": 1}}}
    path.write_text(json.dumps(legacy), encoding="utf-8")
    monkeypatch.setattr(server, "taste_store", legacy)
    monkeypatch.setattr(server, "TASTE_FILE", str(path))
    monkeypatch.setattr(server, "get_artist_tags", lambda artist, fetch=True: [])

    server.score_candidate_pick("p", {"artist": "Legacy"})

    assert json.loads(path.read_text(encoding="utf-8")) == legacy
    assert server.taste_store == legacy

def test_selector_prefers_best_artist_mix_and_deduplicates():
    candidates = [
        ({"videoId": "a1", "artist": "A"}, 10),
        ({"videoId": "a2", "artist": "A"}, 9),
        ({"videoId": "a3", "artist": "A"}, 8),
        ({"videoId": "b1", "artist": "B"}, 7),
        ({"videoId": "b1", "artist": "B"}, 6),
        ({"videoId": "c1", "artist": "C"}, 5),
    ]

    selected = server.select_diverse_candidates(candidates, 5)

    assert [item["videoId"] for item in selected] == ["a1", "a2", "b1", "c1", "a3"]


def test_selector_fills_short_or_single_artist_candidate_pool():
    candidates = [({"videoId": f"v{i}", "artist": "A"}, 10 - i) for i in range(3)]

    assert len(server.select_diverse_candidates(candidates, 5)) == 3
    assert len(server.select_diverse_candidates(candidates, 2)) == 2


def test_selector_explores_new_artist_on_fifth_emitted_item(monkeypatch):
    _profile(monkeypatch, "p", {"known": 1.0, "zero": 0.0})
    candidates = [({"videoId": f"k{i}", "artist": "Known"}, 10 - i * 0.1) for i in range(4)]
    candidates += [({"videoId": "new", "artist": "New"}, 9.2)]

    selected = server.select_diverse_candidates(candidates, 5, profile_name="p")

    assert selected
    assert selected[1]["artist"] == "New"
    assert server.select_diverse_candidates(candidates + [({"videoId": "too-low", "artist": "Far"}, 8)], 5, profile_name="p")[-1]["artist"] != "Far"


def test_selector_resets_exploration_cadence_for_each_call(monkeypatch):
    _profile(monkeypatch, "p", {"known": 1.0})
    candidates = [({"videoId": f"k{i}", "artist": "Known"}, 10 - i * 0.1) for i in range(4)]
    candidates.append(({"videoId": "new", "artist": "New"}, 9.2))

    assert server.select_diverse_candidates(candidates, 4, profile_name="p")[-1]["artist"] != "New"
    assert server.select_diverse_candidates(candidates, 4, profile_name="p")[-1]["artist"] != "New"
