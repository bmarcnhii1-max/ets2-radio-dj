"""Player clients must exist in the installed yt-dlp and accept cookies."""
import server
from server import get_ydl_base_opts


def test_player_clients_exist_and_support_cookies(monkeypatch):
    monkeypatch.setattr(server, "ydl_cookiefile", lambda: None)
    from yt_dlp.extractor.youtube._video import INNERTUBE_CLIENTS
    opts = get_ydl_base_opts()
    clients = opts["extractor_args"]["youtube"]["player_client"]
    assert len(clients) >= 2
    for c in clients:
        assert c in INNERTUBE_CLIENTS, f"unknown player client: {c}"
        assert INNERTUBE_CLIENTS[c].get("SUPPORTS_COOKIES"), f"client skips cookies: {c}"
        assert not INNERTUBE_CLIENTS[c].get("REQUIRES_PO_TOKEN"), f"client needs PO token: {c}"
    assert "ejs:github" in opts.get("remote_components", set())