"""Один повтор посреди трека, затем скип (текущая политика main)."""
from server import should_retry_midstream


def test_retries_only_once():
    assert should_retry_midstream("http://x", True, 144, 46.0, False) is True
    assert should_retry_midstream("http://x", True, 144, 46.0, True) is False


def test_retry_policy_covers_edge_cases():
    # мгновенный обрыв: один повтор всё равно разрешён
    assert should_retry_midstream("http://x", True, 144, 0.3, False) is True
    # ближе к концу трека повтор уже не нужен
    assert should_retry_midstream("http://x", True, 144, 140.0, False) is False
    # неизвестная длительность, короткий трек, локальный файл
    assert should_retry_midstream("http://x", False, 144, 46.0, False) is False
    assert should_retry_midstream("http://x", True, 20, 5.0, False) is False
    assert should_retry_midstream("/disk/file.mp3", True, 144, 46.0, False) is False
