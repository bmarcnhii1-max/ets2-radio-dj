"""Регрессии API: Host-заголовок, JSON-типы, секрет OAuth, video_id, install_stream."""
import server


def _client():
    return server.app.test_client()


def test_foreign_host_is_rejected(monkeypatch):
    monkeypatch.delenv("RADIO_ALLOW_LAN", raising=False)
    assert _client().get("/api/status", headers={"Host": "evil.example"}).status_code == 403
    assert _client().get("/api/status", headers={"Host": "127.0.0.1:5000"}).status_code == 200


def test_non_object_json_body_is_400_not_500():
    resp = _client().post("/api/favorites/toggle", json=[1])
    assert resp.status_code == 400


def test_oauth_client_never_returns_the_secret(monkeypatch):
    monkeypatch.setitem(server.app_config, "oauth_client_id", "cid")
    monkeypatch.setitem(server.app_config, "oauth_client_secret", "top-secret")

    payload = _client().get("/api/oauth/client").get_json()

    assert "client_secret" not in payload
    assert payload["client_secret_set"] is True
    assert "top-secret" not in str(payload)


def test_playlist_add_rejects_path_like_video_id(monkeypatch):
    monkeypatch.setattr(server, "find_playlist", lambda _pid: {"id": "p1", "tracks": []})
    monkeypatch.setattr(server, "save_playlists_store", lambda: None)

    resp = _client().post("/api/playlists/add", json={"playlist_id": "p1", "video_id": "../../evil"})

    assert resp.status_code == 400


def test_invalid_config_leaves_earlier_fields_untouched(monkeypatch):
    monkeypatch.setattr(server, "save_config", lambda: None)
    monkeypatch.setattr(server, "clean_old_cache", lambda **kw: None)
    monkeypatch.setitem(server.app_config, "cache_limit", 5)

    resp = _client().post("/api/config", json={"cache_limit": 50, "volume_boost": "nope"})

    assert resp.status_code == 400
    assert server.app_config["cache_limit"] == 5


def test_install_stream_reports_failure_when_nothing_exists(monkeypatch):
    monkeypatch.setattr(server, "find_game_stream_files",
                        lambda: [{"game": "ETS2", "path": "missing", "exists": False}])

    resp = _client().post("/api/ets2/install_stream", json={})

    assert resp.status_code == 404
    assert resp.get_json()["ok"] is False
