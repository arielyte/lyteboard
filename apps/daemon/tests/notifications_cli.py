#!/usr/bin/env python3
"""Native D-Bus notification/action integration with disposable profiles and KWin."""
from contextlib import ExitStack
from pathlib import Path
import tempfile
import threading
import socket
import json
import struct
import time
import gi
from gi.repository import Gio, GLib
from clipboard_cli import KwinSelection
from lan_cli import Device, isolated_keyring, pair, wait_for

def preferences(device, command):
    data = json.dumps({"version": 1, "body": {"network": command}}).encode()
    with socket.socket(socket.AF_UNIX) as stream:
        stream.settimeout(4)
        stream.connect(str(Path(device.env["XDG_RUNTIME_DIR"]) / "lyteboard" / "daemon.sock"))
        stream.sendall(struct.pack("!I", len(data)) + data)
        def read_exact(length):
            data = b""
            while len(data) < length:
                chunk = stream.recv(length - len(data))
                assert chunk
                data += chunk
            return data
        length, = struct.unpack("!I", read_exact(4))
        assert length <= 4096
        return json.loads(read_exact(length))["body"]["data"]["clipboard_preferences"]

XML = '''<node><interface name="org.freedesktop.Notifications">
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<signal name="ActionInvoked"><arg type="u"/><arg type="s"/></signal>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
</interface></node>'''

with tempfile.TemporaryDirectory(prefix="lyteboard-notifications-") as temporary, ExitStack() as cleanup:
    root = Path(temporary)
    env = isolated_keyring(root, cleanup)
    env.update(LYTEBOARD_HISTORY="off", LYTEBOARD_DISCOVERY="off")
    connection = Gio.DBusConnection.new_for_address_sync(env["DBUS_SESSION_BUS_ADDRESS"],
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    connection.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName",
        GLib.Variant("(su)", ("org.freedesktop.Notifications", 0)), None, Gio.DBusCallFlags.NONE, -1, None)
    notices = []
    def method(conn, sender, path, interface, name, params, invocation):
        if name == "GetCapabilities":
            invocation.return_value(GLib.Variant("(as)", (["actions", "body"],)))
        elif name == "GetServerInformation":
            invocation.return_value(GLib.Variant("(ssss)", ("Test", "Lyteboard", "1", "1.2")))
        elif name == "Notify":
            notices.append(params.unpack())
            invocation.return_value(GLib.Variant("(u)", (len(notices),)))
    registration = connection.register_object("/org/freedesktop/Notifications", Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], method, None, None)
    cleanup.callback(connection.unregister_object, registration)
    loop = GLib.MainLoop()
    worker = threading.Thread(target=loop.run, daemon=True)
    worker.start()
    cleanup.callback(loop.quit)
    a, b = [Device(root, name, env) for name in ("Alpha", "Beta")]
    clip = KwinSelection(root, a, cleanup)
    for device in (a, b):
        cleanup.callback(device.stop)
        device.start()
    assert preferences(a, "clipboard_preferences")["notification_previews"] is False
    assert preferences(a, {"set_notification_previews": {"enabled": True}})["notification_previews"] is True
    a.stop()
    a.start()
    assert preferences(a, "clipboard_preferences")["notification_previews"] is True
    pair(a, b)
    peer = b.devices()["Alpha"][0]
    wait_for(lambda: b.online(peer))
    clip.seed(b"Unchanged clipboard", sensitive=False)
    for value in ("Private first", "Private second"):
        assert b.cli("send", peer, value) == "Delivered"
    wait_for(lambda: len(notices) == 2)
    assert clip.read("text/plain") == b"Unchanged clipboard"
    assert all("Private" not in str(notice) for notice in notices)
    assert all("copy" in notice[5] for notice in notices)
    connection.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "ActionInvoked", GLib.Variant("(us)", (1, "copy")))
    connection.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "NotificationClosed", GLib.Variant("(uu)", (1, 2)))
    connection.flush_sync(None)
    wait_for(lambda: clip.read("text/plain") == b"Private first")
    time.sleep(.3)
    assert len(notices) == 2
    a.cli("clipboard", "auto", "on")
    assert b.cli("send", peer, "Automatic application") == "Delivered"
    wait_for(lambda: clip.read("text/plain") == b"Automatic application")
    wait_for(lambda: len(notices) == 3)
    # Evict a still-open notification's payload, then invoke its exact action.
    a.cli("clipboard", "auto", "off")
    for index in range(16):
        assert b.cli("send", peer, f"Eviction {index}") == "Delivered"
    connection.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "ActionInvoked", GLib.Variant("(us)", (2, "copy")))
    connection.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "NotificationClosed", GLib.Variant("(uu)", (2, 2)))
    connection.flush_sync(None)
    wait_for(lambda: any(notice[3] == "Clipboard unavailable" for notice in notices))
    assert clip.read("text/plain") == b"Automatic application"
    print("PASS: native notification generation, hidden payloads, exact first-item Copy after second receive, no polling duplicates, history off, optional auto-apply, unavailable-action feedback")
