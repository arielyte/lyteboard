#!/usr/bin/env python3
"""Native Tauri/KWin close/ownership checks; disposable profiles and clipboard only."""
from contextlib import ExitStack
from pathlib import Path
import os
import re
import socket
import json
import struct
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "daemon/tests"))
from clipboard_cli import KwinSelection
from lan_cli import Device, isolated_keyring, wait_for, pair
from desktop_tray import PlasmaTray, registered, call
from gi.repository import Gio

BIN = Path("target/debug/lyteboard-desktop").resolve()

def stop_gui(process):
    if process.poll() is None:
        process.terminate()
        try: process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()

def ipc_pid(device):
    return re.search(r"pid[=: ]+(\d+)", device.cli("status"), re.I).group(1)

with tempfile.TemporaryDirectory(prefix="lyteboard-lifecycle-") as directory, ExitStack() as cleanup:
    root = Path(directory)
    env = isolated_keyring(root, cleanup)
    env.update(LYTEBOARD_DISCOVERY="off", LYTEBOARD_HISTORY="off")
    mock_bin = root / "mock-http"
    mock_bin.mkdir()
    marker = root / "unexpected-update-request"
    mock = mock_bin / "curl"
    mock.write_text(f"#!/bin/sh\ntouch '{marker}'\nexit 1\n")
    mock.chmod(0o700)
    env["PATH"] = str(mock_bin) + os.pathsep + env["PATH"]
    a, b = [Device(root, name, env) for name in ("Alpha", "Beta")]
    clip = KwinSelection(root, a, cleanup)
    compositor_bus = (root / "kwin-Alpha/bus-address").read_text().strip()
    script_counter = 0
    def close_window(process):
        global script_counter
        script_counter += 1
        script = root / f"close-{script_counter}.js"
        script.write_text(f"workspace.windowList().filter(w => w.pid === {process.pid}).forEach(w => w.closeWindow());")
        plugin = f"lyteboard-test-{process.pid}-{script_counter}"
        query_env = dict(os.environ, DBUS_SESSION_BUS_ADDRESS=compositor_bus)
        identifier = subprocess.check_output(["qdbus6", "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting.loadScript", str(script), plugin], env=query_env, text=True).strip()
        subprocess.run(["qdbus6", "org.kde.KWin", f"/Scripting/Script{identifier}", "org.kde.kwin.Script.run"], env=query_env, check=True, capture_output=True)
        subprocess.run(["qdbus6", "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting.unloadScript", plugin], env=query_env, check=True, capture_output=True)
    def launch(bus=None):
        gui_env = dict(a.env)
        if bus: gui_env["DBUS_SESSION_BUS_ADDRESS"] = bus
        process = subprocess.Popen([BIN], env=gui_env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        cleanup.callback(stop_gui, process)
        wait_for(lambda: a.run("ping", check=False).returncode == 0)
        time.sleep(1)
        assert process.poll() is None
        return process

    # GUI-owned startup, single-instance reopen, and native window close.
    gui = launch()
    first = ipc_pid(a)
    subprocess.run([BIN], env=a.env, check=True, timeout=5, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    assert gui.poll() is None and ipc_pid(a) == first
    close_window(gui)
    wait_for(lambda: gui.poll() is not None)
    assert gui.returncode == 0 and a.run("ping", check=False).returncode != 0
    gui = launch()
    close_window(gui)
    wait_for(lambda: gui.poll() is not None)
    assert a.run("ping", check=False).returncode != 0

    # Attach to an external daemon, and keep that exact instance alive on close.
    a.start()
    cleanup.callback(a.stop)
    external_pid = a.process.pid
    gui = launch()
    close_window(gui)
    wait_for(lambda: gui.poll() is not None)
    assert a.process.pid == external_pid and a.process.poll() is None

    # Use the real Plasma tray with an isolated compositor and external daemon.
    b.start()
    cleanup.callback(b.stop)
    pair(a, b)
    peer = a.devices()["Beta"][0]
    for device in (a, b): device.env["LYTEBOARD_LISTEN_ADDR"] = device.listener("status")
    a.cli("clipboard", "sync", "add", peer)
    a.cli("clipboard", "sync", "on")
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    old_items = registered(bus)
    gui = launch(os.environ["DBUS_SESSION_BUS_ADDRESS"])
    tray = PlasmaTray(bus, old_items)
    close_window(gui)
    time.sleep(.5)
    assert gui.poll() is None
    tray.click("Open Lyteboard")
    # Paused saved sending still retains background operation.
    tray.click("Pause automatic synchronization")
    close_window(gui)
    time.sleep(.5)
    assert gui.poll() is None
    # Copy targets the received item while GUI is hidden.
    reverse_peer = b.devices()["Alpha"][0]
    wait_for(lambda: b.online(reverse_peer))
    b.cli("send", reverse_peer, "Synthetic tray copy")
    call(bus, tray.owner, tray.menu, "com.canonical.dbusmenu", "AboutToShow", "(i)", (0,))
    tray.click("Copy received content")
    wait_for(lambda: clip.read() == b"Synthetic tray copy")
    tray.click("Quit")
    wait_for(lambda: gui.poll() is not None)
    assert a.process.poll() is None  # Explicit Quit preserves independently owned service.
    wait_for(tray.closed)
    old_items = registered(bus)
    gui = launch(os.environ["DBUS_SESSION_BUS_ADDRESS"])
    tray = PlasmaTray(bus, old_items)
    close_window(gui)
    time.sleep(.5)
    a.cli("clipboard", "sync", "off")
    call(bus, tray.owner, tray.menu, "com.canonical.dbusmenu", "AboutToShow", "(i)", (0,))
    wait_for(lambda: gui.poll() is not None)
    assert a.process.poll() is None
    # A pending offline queue is not a reason to retain an application-owned daemon.
    b.stop()
    wait_for(lambda: not a.online(peer))
    a.cli("send", peer, "Durable through native close")
    queued = a.cli("clipboard", "queue")
    assert "Queued" in queued
    a.stop()
    gui = launch()
    assert a.cli("clipboard", "queue") == queued
    close_window(gui)
    wait_for(lambda: gui.poll() is not None)
    assert a.run("ping", check=False).returncode != 0
    gui = launch()
    assert a.cli("clipboard", "queue") == queued
    b.start()
    wait_for(lambda: "Delivered" in a.cli("clipboard", "queue"))
    assert b.cli("received").count("Durable through native close") == 1
    # Close while a local bulk upload has begun but not supplied its full body.
    stream = socket.socket(socket.AF_UNIX)
    cleanup.callback(stream.close)
    stream.settimeout(5)
    stream.connect(str(Path(a.env["XDG_RUNTIME_DIR"]) / "lyteboard/daemon.sock"))
    header = json.dumps({"version": 1, "body": {"network": {"bulk_upload": {"peers": [peer], "media": "text", "size": 1048576, "offline_allowed": False}}}}).encode()
    stream.sendall(struct.pack("!I", len(header)) + header)
    length, = struct.unpack("!I", stream.recv(4, socket.MSG_WAITALL))
    assert "bulk_ready" in stream.recv(length, socket.MSG_WAITALL).decode()
    stream.sendall(b"Synthetic partial upload")
    close_window(gui)
    wait_for(lambda: gui.poll() is not None)
    assert stream.recv(1) == b""
    assert a.run("ping", check=False).returncode != 0
    assert not marker.exists(), "Disabled automatic updates invoked HTTP"
    print("PASS: queue survives owned close/reopen and resumes once; shutdown aborts incomplete upload")
    print("PASS: native KWin owned startup/close/reopen, duplicate GUI/daemon prevention, external preservation, enabled/paused close retention, background tray Copy, explicit Quit")
