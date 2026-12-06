"""Player clients must not be forced: yt-dlp defaults bypass SABR-only."""
import server
from server import get_ydl_base_opts


def test_no_forced_player_clients(monkeypatch):
    monkeypatch.setattr(server, "ydl_cookiefile", lambda: None)
    monkeypatch.setattr(server, "ydl_browser_choice", lambda: None)
    opts = get_ydl_base_opts()
    clients = (((opts.get("extractor_args") or {}).get("youtube") or {}).get("player_client"))
    assert not clients, f"must not force player_client, got {clients}"
    assert "ejs:github" in opts.get("remote_components", set())
    assert opts.get("format", "").startswith("ba[ext=m4a]")
