"""Регрессии: тишина нужной длины/битрейта, EOF-хвост, lastfm, смена громкости."""
import io

import server


def test_push_silence_emits_full_requested_second(monkeypatch):
    chunks = []
    monkeypatch.setattr(server, "push_chunk", chunks.append)
    monkeypatch.setitem(server.app_config, "bitrate", "128k")

    server.push_silence(1.0)

    assert len(chunks) == int(44100 / 1152)  # 38 кадров, а не 26
    assert all(c == server.SILENCE_FRAMES[128][0] for c in chunks)


def test_push_silence_uses_requested_bitrate(monkeypatch):
    chunks = []
    monkeypatch.setattr(server, "push_chunk", chunks.append)

    server.push_silence(0.5, bitrate="192k")

    assert len(chunks) == int(44100 / 1152 * 0.5)
    assert all(c == server.SILENCE_FRAMES[192][0] for c in chunks)


def test_mp3_reader_discards_partial_tail_at_eof():
    frame = server.MP3_SILENCE_FRAME
    reader = server.Mp3FrameReader(io.BytesIO(frame + b"\x00" * 100))

    assert reader.read() == frame
    assert reader.read() == b""


def test_lastfm_key_is_saved(monkeypatch):
    monkeypatch.setattr(server, "save_config", lambda: None)
    monkeypatch.setattr(server, "clean_old_cache", lambda **kw: None)
    monkeypatch.setitem(server.app_config, "lastfm_api_key", "")

    resp = server.app.test_client().post("/api/config", json={"lastfm_api_key": "abc123"})

    assert resp.status_code == 200
    assert server.app_config["lastfm_api_key"] == "abc123"


def test_volume_change_does_not_kill_track_before_seek(monkeypatch):
    monkeypatch.setattr(server, "save_config", lambda: None)
    monkeypatch.setattr(server, "clean_old_cache", lambda **kw: None)
    monkeypatch.setattr(server, "current_proc", object())
    monkeypatch.setitem(server.current_track_info, "is_station", False)
    monkeypatch.setitem(server.app_config, "volume_boost", "1.0")
    server.transition_event.clear()

    try:
        resp = server.app.test_client().post("/api/config", json={"volume_boost": 1.5})
        assert resp.status_code == 200
        assert not server.transition_event.is_set()
    finally:
        if server.boost_restart_timer:
            server.boost_restart_timer.cancel()
