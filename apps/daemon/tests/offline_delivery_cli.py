#!/usr/bin/env python3
"""Live KWin/TCP offline queue checks with synthetic clipboard data and disposable profiles."""
from contextlib import ExitStack
from pathlib import Path
import tempfile
import time

from clipboard_cli import KwinSelection, png
from lan_cli import Device, isolated_keyring, pair, wait_for


def queue(device):
    return [row.split("\t") for row in device.cli("clipboard", "queue").splitlines()]


def exercise(root, cleanup):
    env = isolated_keyring(root, cleanup)
    env.update(LYTEBOARD_HISTORY="off", LYTEBOARD_DISCOVERY="off")
    a, b, c = [Device(root, name, env) for name in ("Alpha", "Beta", "Gamma")]
    clipboard = KwinSelection(root, a, cleanup)
    receiver_clipboard = KwinSelection(root, b, cleanup)
    for device in (a, b, c):
        cleanup.callback(device.stop)
        device.start()
        device.env["LYTEBOARD_LISTEN_ADDR"] = device.listener("status")

    pair(a, b)
    pair(a, c)
    beta = a.devices()["Beta"][0]
    gamma = a.devices()["Gamma"][0]
    b.stop()
    wait_for(lambda: not a.online(beta))
    a.cli("clipboard", "sync", "add", beta)
    a.cli("clipboard", "sync", "on")
    clipboard.seed(b"Automatic changes stay out of the queue", sensitive=False)
    time.sleep(0.6)
    assert queue(a) == []
    a.cli("clipboard", "sync", "off")

    clipboard.seed(b"Synthetic private marker", sensitive=True)
    rejection = a.run("clipboard", "send", beta, check=False)
    assert rejection.returncode != 0 and "privacy" in rejection.stderr
    assert queue(a) == []

    clipboard.seed(b"Offline marker for Beta and live Gamma", sensitive=False)
    mixed = a.run("clipboard", "send", beta, gamma, check=False)
    assert mixed.returncode == 0, (mixed.stdout, mixed.stderr)
    result = mixed.stdout
    assert "Queued for offline delivery" in result and "delivered to 1/2 devices" in result
    assert "Offline marker for Beta and live Gamma" in c.cli("received")
    [waiting] = queue(a)
    assert waiting[1:3] == [beta, "Queued"]
    assert a.run("devices", "forget-revoked", beta, "--yes", check=False).returncode != 0
    assert queue(a) == [waiting]
    queue_dir = root / "Alpha-profile" / "outbox"
    assert b"Offline marker for Beta" not in (queue_dir / f"{waiting[0]}.box").read_bytes()

    clipboard.seed(png(12, 12), "image/png", sensitive=False)
    a.cli("clipboard", "send", beta)
    [cancelled] = [row for row in queue(a) if row[0] != waiting[0]]
    a.cli("clipboard", "cancel", cancelled[0])
    image = png(18, 12)
    clipboard.seed(image, "image/png", sensitive=False)
    a.cli("clipboard", "send", beta)
    [waiting_image] = [row for row in queue(a) if row[0] not in (waiting[0], cancelled[0])]
    a.stop()
    a.start()
    assert waiting in queue(a)
    b.start()
    wait_for(lambda: any(row[0] == waiting[0] and row[2] == "Delivered" for row in queue(a)))
    inbox = b.cli("received")
    assert inbox.count("Offline marker for Beta and live Gamma") == 1
    wait_for(lambda: any(row[0] == waiting_image[0] and row[2] == "Delivered" for row in queue(a)))
    inbox = b.cli("received").splitlines()
    [image_index] = [index for index, row in enumerate(inbox, 1) if "image/png" in row]
    b.cli("clipboard", "copy", "--index", str(image_index))
    wait_for(lambda: receiver_clipboard.read("image/png") == image)

    b.stop()
    wait_for(lambda: not a.online(beta))
    a.cli("send", beta, "Never deliver after revocation")
    a.cli("devices", "remove", beta)
    assert sum(row[2] == "Cancelled" for row in queue(a)) == 2
    a.cli("devices", "forget-revoked", beta, "--yes")
    assert all(row[2] != "Queued" for row in queue(a))
    print("PASS: offline receipt, restart/reconnect delivery, partial recipients, encryption, cancellation, revocation, sensitive/automatic exclusions")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="lyteboard-outbox-") as directory, ExitStack() as cleanup:
        exercise(Path(directory), cleanup)
