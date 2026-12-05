"""yt-dlp must use the user's YouTube cookies (bot-check bypass)."""
import os

import server
from server import get_ydl_base_opts, ydl_cookiefile


def test_no_cookiefile_by_default(tmp_path, monkeypatch):
    monkeypatch.setenv("YTDL_COOKIEFILE", str(tmp_path / "nope.txt"))
    assert ydl_cookiefile() is None


def test_env_override_picks_existing_file(tmp_path, monkeypatch):
    p = tmp_path / "c.txt"
    p.write_text("# Netscape HTTP Cookie File\n", encoding="utf-8")
    monkeypatch.setenv("YTDL_COOKIEFILE", str(p))
    assert ydl_cookiefile() == str(p)


def test_base_opts_include_cookiefile_when_present(monkeypatch):
    monkeypatch.setattr(server, "ydl_cookiefile", lambda: "yt_cookies.txt")
    assert get_ydl_base_opts()["cookiefile"] == "yt_cookies.txt"


def test_base_opts_skip_cookiefile_when_absent(monkeypatch):
    monkeypatch.setattr(server, "ydl_cookiefile", lambda: None)
    assert "cookiefile" not in get_ydl_base_opts()