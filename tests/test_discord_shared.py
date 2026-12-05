"""Shared Discord application: default client id + logo/play/pause assets."""
from pypresence import ActivityType

from server import (
    DISCORD_ACTIVITY_TYPE,
    DISCORD_CLIENT_ID_DEFAULT,
    build_discord_activity,
    discord_resend_interval,
    is_valid_discord_client_id,
    resolve_discord_client_id,
)


def test_default_client_id_is_the_shared_app():
    assert DISCORD_CLIENT_ID_DEFAULT == "1578792670048944259"
    assert is_valid_discord_client_id(DISCORD_CLIENT_ID_DEFAULT)


def test_empty_config_falls_back_to_shared_app():
    assert resolve_discord_client_id("") == DISCORD_CLIENT_ID_DEFAULT


def test_activity_type_is_listening_like_music_bots():
    assert DISCORD_ACTIVITY_TYPE == ActivityType.LISTENING.value == 2


def test_playing_resends_fast_so_bar_never_freezes():
    assert discord_resend_interval(False) == 5
    assert discord_resend_interval(True) == 15


def test_activity_uses_logo_and_play_pause_assets():
    base = {"title": "Утро", "artist": "Дайте танк", "is_paused": False,
            "duration": 147, "duration_known": True,
            "current_time": 62, "is_station": False}
    play = build_discord_activity(base, now=1_000_000)
    assert play["large_image"] == "logo"
    assert play["small_image"] == "play"
    paused = build_discord_activity({**base, "is_paused": True}, now=1_000_000)
    assert paused["large_image"] == "logo"
    assert paused["small_image"] == "pause"