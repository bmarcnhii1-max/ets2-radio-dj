"""yt-dlp must use the user's YouTube cookies (bot-check bypass)."""
import os

import server
from server import get_ydl_base_opts, ydl_cookiefile


def test_no_cookiefile_by_default(tmp_path, monkeypatch):
    monkeypatch.setenv("YTDL_COOKIEFILE", str(tmp_path / "nope.txt"))
    monkeypatch.setattr(server, "BASE_DIR", str(tmp_path))
    monkeypatch.setattr(server, "YTDL_APP_COOKIE_FILE", str(tmp_path / "yt_app_cookies.txt"))
    monkeypatch.setattr(server, "ydl_browser_choice", lambda: None)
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


def _reset_browser_cache(monkeypatch):
    monkeypatch.setitem(server._BROWSER_PROBE, "done", False)
    monkeypatch.setitem(server._BROWSER_PROBE, "choice", None)


def _jar(*domains):
    import types
    return [types.SimpleNamespace(domain=d) for d in domains]


def test_browser_probe_picks_chrome_with_youtube_cookies(monkeypatch):
    _reset_browser_cache(monkeypatch)
    monkeypatch.setattr(
        "yt_dlp.cookies.extract_cookies_from_browser",
        lambda *a, **k: _jar(".youtube.com", ".google.com"))
    assert server.ydl_browser_choice() == "chrome"


def test_browser_probe_skips_empty_and_failing(monkeypatch):
    _reset_browser_cache(monkeypatch)

    def fake(browser, *a, **k):
        if browser == "chrome":
            raise RuntimeError("locked")
        return _jar(".youtube.com")

    monkeypatch.setattr("yt_dlp.cookies.extract_cookies_from_browser", fake)
    monkeypatch.setenv("YTDL_BROWSERS", "chrome,edge")
    assert server.ydl_browser_choice() == "edge"


def test_browser_probe_none_when_no_youtube_cookies(monkeypatch):
    _reset_browser_cache(monkeypatch)
    monkeypatch.setattr(
        "yt_dlp.cookies.extract_cookies_from_browser",
        lambda *a, **k: _jar(".example.com"))
    assert server.ydl_browser_choice() is None


def test_base_opts_use_browser_when_no_cookiefile(monkeypatch):
    _reset_browser_cache(monkeypatch)
    monkeypatch.setattr(server, "ydl_cookiefile", lambda: None)
    monkeypatch.setattr(server, "ydl_browser_choice", lambda: "chrome")
    assert get_ydl_base_opts()["cookiesfrombrowser"] == ("chrome", None, None, None)


def test_cookiefile_wins_over_browser(monkeypatch):
    monkeypatch.setattr(server, "ydl_cookiefile", lambda: "yt_cookies.txt")
    monkeypatch.setattr(
        server, "ydl_browser_choice",
        lambda: (_ for _ in ()).throw(AssertionError("browser must not be probed")))
    assert get_ydl_base_opts()["cookiefile"] == "yt_cookies.txt"


def test_cookie_header_to_netscape_lines():
    lines = server.cookie_header_to_netscape("SID=abc123; __Secure-3PAPISID=xyz; HSID=1")
    assert len(lines) == 3
    assert lines[0] == ".youtube.com\tTRUE\t/\tTRUE\t2147483647\tSID\tabc123"
    assert lines[1].endswith("\t__Secure-3PAPISID\txyz")


def test_cookie_header_skips_attributes_and_junk():
    lines = server.cookie_header_to_netscape(
        "SID=abc; expires=Wed, 01 Jan 2025; Path=/; Secure; HttpOnly; nonsense")
    assert lines == [".youtube.com\tTRUE\t/\tTRUE\t2147483647\tSID\tabc"]
    assert server.cookie_header_to_netscape("") == []


def test_sync_app_cookies_writes_netscape_file(tmp_path, monkeypatch):
    import json
    (tmp_path / "session_test.json").write_text(
        json.dumps({"cookie": "SID=aaa; SAPISID=bbb"}), encoding="utf-8")
    monkeypatch.setattr(server, "BASE_DIR", str(tmp_path))
    out = tmp_path / "yt_app_cookies.txt"
    monkeypatch.setattr(server, "YTDL_APP_COOKIE_FILE", str(out))
    assert server.sync_app_cookies_to_ytdl() == 2
    text = out.read_text(encoding="utf-8")
    assert "SID\taaa" in text and "SAPISID\tbbb" in text


def test_sync_app_cookies_empty_without_sources(tmp_path, monkeypatch):
    monkeypatch.setattr(server, "BASE_DIR", str(tmp_path))
    out = tmp_path / "yt_app_cookies.txt"
    monkeypatch.setattr(server, "YTDL_APP_COOKIE_FILE", str(out))
    assert server.sync_app_cookies_to_ytdl() == 0
    assert not out.exists()


def test_derived_cookies_used_and_refreshed(tmp_path, monkeypatch):
    import json
    import time
    (tmp_path / "session_a.json").write_text(
        json.dumps({"cookie": "SID=aaa; SAPISID=bbb"}), encoding="utf-8")
    monkeypatch.setattr(server, "BASE_DIR", str(tmp_path))
    out = tmp_path / "yt_app_cookies.txt"
    monkeypatch.setattr(server, "YTDL_APP_COOKIE_FILE", str(out))
    assert server.ydl_cookiefile() == str(out)
    # новая сессия новее derived-файла → пересинхронизация
    time.sleep(0.05)
    (tmp_path / "session_b.json").write_text(
        json.dumps({"cookie": "SID=zzz; SAPISID=yyy"}), encoding="utf-8")
    assert server.ydl_cookiefile() == str(out)
    assert "SID\tzzz" in out.read_text(encoding="utf-8")