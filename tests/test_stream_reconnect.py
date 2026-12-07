import server


def test_http_input_gets_timeout_before_url_and_no_reconnect():
    cmd = server.ffmpeg_play_cmd("https://example.invalid/audio", seek=0, bitrate="128k")
    assert cmd[:2] == ["ffmpeg", "-nostdin"]
    i = cmd.index("-i")
    assert cmd[i + 1] == "https://example.invalid/audio"
    assert "-rw_timeout" in cmd[:i]
    # reconnect-флаги осознанно выключены: они держат мёртвый поток минутами
    assert not any(a.startswith("-reconnect") for a in cmd)


def test_local_input_has_no_network_timeout():
    cmd = server.ffmpeg_play_cmd("C:/music/example.mp3", seek=10, bitrate="192k")
    i = cmd.index("-i")
    assert cmd[i + 1] == "C:/music/example.mp3"
    assert "-rw_timeout" not in cmd
    assert cmd[cmd.index("-ss") + 1] == "10"
    assert cmd[cmd.index("-b:a") + 1] == "192k"
