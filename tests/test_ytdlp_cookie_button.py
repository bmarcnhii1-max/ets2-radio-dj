"""Settings button: stream-only cookies for yt-dlp, no account attached."""
import json

import server


def _client(monkeypatch, tmp_path):
    monkeypatch.setattr(server, "YTDL_COOKIE_FILE", str(tmp_path / "yt_cookies.txt"))
    monkeypatch.setattr(server, "YTDL_APP_COOKIE_FILE", str(tmp_path / "yt_app_cookies.txt"))
    monkeypatch.setattr(server, "BASE_DIR", str(tmp_path))
    monkeypatch.setattr(server, "ydl_browser_choice", lambda: None)
    return server.app.test_client()


def test_save_cookie_header_counts_and_stores(tmp_path, monkeypatch):
    c = _client(monkeypatch, tmp_path)
    r = c.post("/api/cookies/ytdlp", json={"cookies": "SID=aaa; HSID=bbb; SSID=ccc"})
    assert r.status_code == 200, r.get_data(as_text=True)
    assert r.get_json()["count"] == 3
    text = (tmp_path / "yt_cookies.txt").read_text(encoding="utf-8")
    assert "SID\taaa" in text


def test_save_rejects_junk_and_empty(tmp_path, monkeypatch):
    c = _client(monkeypatch, tmp_path)
    assert c.post("/api/cookies/ytdlp", json={"cookies": "hello"}).status_code == 400
    assert c.post("/api/cookies/ytdlp", json={"cookies": "   "}).status_code == 400
    assert not (tmp_path / "yt_cookies.txt").exists()


def test_save_accepts_netscape_export(tmp_path, monkeypatch):
    c = _client(monkeypatch, tmp_path)
    raw = "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t999\tSID\taaa\n"
    r = c.post("/api/cookies/ytdlp", json={"cookies": raw})
    assert r.status_code == 200
    assert r.get_json()["count"] == 1


def test_status_reports_nothing_initially(tmp_path, monkeypatch):
    c = _client(monkeypatch, tmp_path)
    data = c.get("/api/cookies/ytdlp").get_json()
    assert data["ok"] and data["exists"] is False


def test_status_reports_saved_file(tmp_path, monkeypatch):
    c = _client(monkeypatch, tmp_path)
    c.post("/api/cookies/ytdlp", json={"cookies": "SID=aaa; HSID=bbb"})
    data = c.get("/api/cookies/ytdlp").get_json()
    assert data["exists"] is True and data["count"] == 2 and data["source"] == "manual"


def test_status_reports_app_derived_cookies(tmp_path, monkeypatch):
    (tmp_path / "session_x.json").write_text(
        json.dumps({"cookie": "SID=aaa; SAPISID=bbb"}), encoding="utf-8")
    c = _client(monkeypatch, tmp_path)
    data = c.get("/api/cookies/ytdlp").get_json()
    assert data["exists"] is True and data["source"] == "app"