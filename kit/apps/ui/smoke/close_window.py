"""Asks the windows whose title holds a text to close, as the button of their title bar does (Linux).

The smoke tests run on a screen without a window manager, and the xdotool of Ubuntu 24.04 has no
command for it: the message a window manager sends is sent here. Used by desktop.mjs.

    python3 close_window.py "decker Write"
"""

import ctypes
import subprocess
import sys

CLIENT_MESSAGE = 33


class ClientMessage(ctypes.Structure):
    """XClientMessageEvent, as long as the union XEvent."""

    _fields_ = [
        ("type", ctypes.c_int),
        ("serial", ctypes.c_ulong),
        ("send_event", ctypes.c_int),
        ("display", ctypes.c_void_p),
        ("window", ctypes.c_ulong),
        ("message_type", ctypes.c_ulong),
        ("format", ctypes.c_int),
        ("data", ctypes.c_long * 5),
        ("rest", ctypes.c_long * 24),
    ]


def said(*arguments):
    """What xdotool answers; nothing for a window that went meanwhile."""
    return subprocess.run(["xdotool", *arguments], capture_output=True, text=True, check=False).stdout


def main(title):
    x11 = ctypes.CDLL("libX11.so.6")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XInternAtom.restype = ctypes.c_ulong
    display = ctypes.c_void_p(x11.XOpenDisplay(None))
    protocols = x11.XInternAtom(display, b"WM_PROTOCOLS", 0)
    delete = x11.XInternAtom(display, b"WM_DELETE_WINDOW", 0)
    # `search --name` looks at the older of a window's two names, which has no room for a dash.
    windows = said("search", "--onlyvisible", "--name", "").split()
    found = [window for window in windows if title in said("getwindowname", window)]
    if not found:
        sys.exit(f"no window is called {title}")
    for window in map(int, found):
        message = ClientMessage(type=CLIENT_MESSAGE, window=window, message_type=protocols, format=32)
        message.data[0] = delete
        x11.XSendEvent(display, ctypes.c_ulong(window), 0, 0, ctypes.byref(message))
    x11.XSync(display, 0)


if __name__ == "__main__":
    main(sys.argv[1])
