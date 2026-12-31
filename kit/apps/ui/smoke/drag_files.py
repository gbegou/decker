"""A window that holds files to be dragged out of it, as the file manager's does (Linux).

The smoke tests drag from it with the system's mouse and drop on a window of decker. It says on its
output what happens, one word on a line, so that the test waits for that and not for a time: `ready` when the window
is there, `begun` when the drag starts, `accepted` when what is under the mouse would take the files, `given` when it
asked for them, `ended` once they are let go; the window then closes.
GTK is called directly: it is there wherever decker is, its Python package is not. Used by person.mjs.

    python3 drag_files.py LEFT TOP file:///one.png file:///two.png
"""

import ctypes
import sys

GTK = ctypes.CDLL("libgtk-3.so.0")
GDK = ctypes.CDLL("libgdk-3.so.0")
OBJECT = ctypes.CDLL("libgobject-2.0.so.0")

# What can be done with a file dropped: gdk/gdkdnd.h.
COPY, MOVE = 2, 4
LEFT_BUTTON = 1 << 8
POPUP = 1

HEARD = ctypes.CFUNCTYPE(None, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint, ctypes.c_void_p)
TOLD = ctypes.CFUNCTYPE(None, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p)
LOOK = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p)


def say(word):
    """Tells the test."""
    print(word, flush=True)


class Source:
    """The window, and the files it gives."""

    def __init__(self, files):
        self.files = (ctypes.c_char_p * (len(files) + 1))(*[one.encode() for one in files], None)
        self.accepted = False
        self.drag = None
        # Kept here: GTK calls them for as long as the window lives.
        self.given = HEARD(self.on_given)
        self.begun = TOLD(self.on_begun)
        self.ended = TOLD(self.on_ended)
        self.look = LOOK(self.on_look)

    def on_given(self, _window, _drag, selection, _kind, _time, _data):
        """The program under the mouse asks for the files."""
        GTK.gtk_selection_data_set_uris(ctypes.c_void_p(selection), self.files)
        say("given")

    def on_begun(self, _window, drag, _data):
        """The mouse went far enough with its button down."""
        self.drag = ctypes.c_void_p(drag)
        GDK.gdk_threads_add_timeout(20, self.look, None)
        say("begun")

    def on_look(self, _data):
        """Whether the program under the mouse takes files there now."""
        if self.drag is None:
            return 0
        accepted = GDK.gdk_drag_context_get_selected_action(self.drag) != 0
        if accepted and not self.accepted:
            say("accepted")
        self.accepted = accepted
        return 1

    def on_ended(self, _window, _drag, _data):
        """The files were let go, and taken or not."""
        self.drag = None
        say("ended")
        GTK.gtk_main_quit()

    def run(self, left, top):
        """Shows the window at a place of the screen until the files are dropped."""
        GTK.gtk_window_new.restype = ctypes.c_void_p
        OBJECT.g_signal_connect_data.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int]
        GTK.gtk_init(None, None)
        # A window that no window manager places: it stays over the others.
        window = ctypes.c_void_p(GTK.gtk_window_new(POPUP))
        GTK.gtk_window_set_title(window, b"Files to drag")
        GTK.gtk_window_set_default_size(window, 120, 80)
        GTK.gtk_window_move(window, left, top)
        GTK.gtk_drag_source_set(window, LEFT_BUTTON, None, 0, COPY | MOVE)
        GTK.gtk_drag_source_add_uri_targets(window)
        for name, heard in ((b"drag-data-get", self.given), (b"drag-begin", self.begun), (b"drag-end", self.ended)):
            OBJECT.g_signal_connect_data(window, name, ctypes.cast(heard, ctypes.c_void_p), None, None, 0)
        GTK.gtk_widget_show_all(window)
        while GTK.gtk_events_pending():
            GTK.gtk_main_iteration()
        say("ready")
        GTK.gtk_main()


if __name__ == "__main__":
    Source(sys.argv[3:]).run(int(sys.argv[1]), int(sys.argv[2]))
