#!/usr/bin/env python3
"""Live Linux auto-selection, invitation/pairing and reconnect acceptance on one host."""
from contextlib import ExitStack
from pathlib import Path
import tempfile
from lan_cli import Device, isolated_keyring, pair, send, wait_for

with tempfile.TemporaryDirectory(prefix="lyteboard-auto-") as directory, ExitStack() as cleanup:
    env = isolated_keyring(Path(directory),cleanup)
    env.pop("LYTEBOARD_LISTEN_ADDR",None)
    env.pop("LYTEBOARD_DISCOVERY",None)
    a,b = [Device(Path(directory),name,env) for name in ("Alpha","Beta")]
    for device in (a,b):
        cleanup.callback(device.stop); device.start()
    first,second = a.listener("status"),b.listener("status")
    assert not first.startswith("127.") and not second.startswith("127."), "No unambiguous physical private LAN is available"
    assert first != second # stable port occupied: second stays on same IP, gets another port
    pair(a,b)
    peer = a.devices()["Beta"][0]
    send(a,b,peer,"Automatic LAN invitation and verified delivery")
    b.stop(); b.start()
    wait_for(lambda:a.online(peer))
    send(a,b,peer,"Trusted reconnection after restart")
    # Explicit override is retained; automatic command deliberately clears it.
    b.cli("network","listen","127.0.0.1:0")
    assert b.listener("status").startswith("127.")
    b.cli("network","automatic")
    assert not b.listener("status").startswith("127.")
    print("PASS: physical-interface auto-selection, safe port fallback, QR pairing with both approvals, delivery, mDNS reconnect, manual/automatic override")
