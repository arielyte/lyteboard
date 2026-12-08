#!/usr/bin/env python3
"""Focused real KWin recovery/delivery and CLI tombstone acceptance; synthetic data only."""
from contextlib import ExitStack
from pathlib import Path
import os
import signal
import tempfile
import time
from clipboard_cli import KwinSelection
from lan_cli import Device, isolated_keyring, pair, wait_for

with tempfile.TemporaryDirectory(prefix="lyteboard-lan8a-") as temporary, ExitStack() as cleanup:
    root = Path(temporary)
    env = isolated_keyring(root, cleanup)
    env["LYTEBOARD_DISCOVERY"] = "off"
    a, b = [Device(root, name, env) for name in ("Alpha", "Beta")]
    clip = KwinSelection(root, a, cleanup)
    for device in (a, b):
        cleanup.callback(device.stop)
        device.start()
    pair(a, b)
    peer = a.devices()["Beta"][0]
    wait_for(lambda: a.online(peer))
    a.cli("clipboard", "sync", "add", peer)
    a.cli("clipboard", "sync", "on")
    clip.seed(b"before recovery", sensitive=False)
    wait_for(lambda: "before recovery" in b.cli("received"))
    os.kill(a.process.pid, signal.SIGSTOP)
    try:
        clip.seed(b"queued stale event", sensitive=False)
        clip.restart()
        clip.seed(b"recovery baseline", sensitive=False)
    finally:
        os.kill(a.process.pid, signal.SIGCONT)
    wait_for(lambda: "sending on" in a.cli("clipboard", "sync", "status"))
    time.sleep(1)
    received = b.cli("received")
    assert "queued stale event" not in received and "recovery baseline" not in received
    for _ in range(20):
        workers = sum(task.joinpath("comm").read_text().strip() == "lyteboard-clipb" or
                      task.joinpath("comm").read_text().strip().startswith("lyteboard-clip")
                      for task in Path(f"/proc/{a.process.pid}/task").iterdir())
        assert workers <= 1, workers
        time.sleep(.05)
    clip.seed(b"fresh after recovery", sensitive=False)
    wait_for(lambda: "fresh after recovery" in b.cli("received"))
    a.cli("clipboard", "sync", "off")
    a.cli("devices", "remove", peer)
    assert peer in a.cli("devices", "revoked")
    assert a.run("devices", "forget-revoked", peer, check=False).returncode != 0
    assert peer in a.cli("devices", "revoked")
    a.cli("devices", "forget-revoked", peer, "--yes")
    assert peer not in a.cli("devices", "revoked")
    assert peer not in a.cli("devices", "list")
    a.stop(); a.start()
    assert peer not in a.cli("devices", "revoked")
    assert peer not in a.cli("devices", "list")
    print("PASS: live KWin recovery, fresh delivery, no baseline/stale replay, bounded worker sample, confirmed CLI recovery persistence")
