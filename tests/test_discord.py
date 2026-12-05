"""Discord Rich Presence: client_id должен быть настоящим, activity строится из трека."""
from server import build_discord_activity, is_valid_discord_client_id


def test_rejects_fake_placeholder_client_id():
    assert not is_valid_discord_client_id("1299153000000000000")


def test_accepts_real_application_id_shape():
    assert is_valid_discord_client_id("123456789012345678")


def test_activity_prefers_track_over_station():
    track = {"title": "Утро", "artist": "Дайте танк", "is_paused": False,
             "duration": 147, "duration_known": True,
             "current_time": 62, "is_station": False}
    act = build_discord_activity(track, now=1_000_000)
    assert act["details"] == "Утро"
    assert act["state"] == "Дайте танк"
    assert act["start"] == 1_000_000 - 62
    assert act["end"] == 1_000_000 - 62 + 147


def test_unknown_duration_still_shows_bar_with_fallback_total():
    track = {"title": "Утро", "artist": "Дайте танк", "is_paused": False,
             "duration": 180, "duration_known": False,
             "current_time": 62, "is_station": False}
    act = build_discord_activity(track, now=1_000_000)
    assert act["start"] == 1_000_000 - 62
    assert act["end"] == 1_000_000 - 62 + 180


def test_overrun_stream_keeps_bar_with_clamped_counter():
    track = {"title": "Утро", "artist": "Дайте танк", "is_paused": False,
             "duration": 122, "duration_known": True,
             "current_time": 200, "is_station": False}
    act = build_discord_activity(track, now=1_000_000)
    assert act["end"] >= act["start"]
    assert act["end"] == 1_000_000


def test_station_track_yields_no_activity():
    track = {"title": "YT Automix DJ", "is_station": True}
    assert build_discord_activity(track, now=1_000_000) is None
