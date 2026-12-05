"""Child processes (ffmpeg) must never open a visible console window."""
import pathlib

from server import (
    HIDDEN_POPEN_FLAGS,
    _hidden_kwargs,
    check_output_hidden,
    run_hidden_cmd,
    spawn_hidden,
)


def test_hidden_flags_hide_console_on_windows():
    import sys
    if sys.platform == "win32":
        import subprocess
        assert HIDDEN_POPEN_FLAGS & subprocess.CREATE_NO_WINDOW
    else:
        assert HIDDEN_POPEN_FLAGS == 0


def test_hidden_kwargs_forces_creationflags():
    assert _hidden_kwargs({}) == {"creationflags": HIDDEN_POPEN_FLAGS}
    merged = _hidden_kwargs({"creationflags": 8})
    assert merged["creationflags"] == (8 | HIDDEN_POPEN_FLAGS)


def test_ffmpeg_sites_use_hidden_helpers():
    src = pathlib.Path("server.py").read_text(encoding="utf-8")
    assert src.count("spawn_hidden(cmd, stdout=subprocess.PIPE") >= 2
    assert "run_hidden_cmd(cmd, capture_output=True" in src
    assert "check_output_hidden(" in src