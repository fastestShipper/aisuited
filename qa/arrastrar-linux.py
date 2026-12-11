"""Native GTK drag source for one synthetic file on the Linux test display."""

import ctypes as c
import sys
from pathlib import Path


class Target(c.Structure):
    _fields_ = [("name", c.c_char_p), ("flags", c.c_uint), ("info", c.c_uint)]


def call(library, name, result, *parameters):
    function = getattr(library, name)
    function.restype = result
    function.argtypes = parameters
    return function


def main():
    path, title, left, top = sys.argv[1:]
    uri = Path(path).resolve(strict=True).as_uri().encode()
    gtk = c.CDLL("libgtk-3.so.0")
    gobject = c.CDLL("libgobject-2.0.so.0")
    pointer, integer = c.c_void_p, c.c_int
    call(gtk, "gtk_init", None, pointer, pointer)(None, None)
    window = call(gtk, "gtk_window_new", pointer, integer)(0)
    call(gtk, "gtk_window_set_title", None, pointer, c.c_char_p)(window, title.encode())
    call(gtk, "gtk_window_set_default_size", None, pointer, integer, integer)(window, 220, 52)
    call(gtk, "gtk_window_move", None, pointer, integer, integer)(window, int(left), int(top))
    label = call(gtk, "gtk_label_new", pointer, c.c_char_p)(b"Historial sintetico para QA")
    event_box = call(gtk, "gtk_event_box_new", pointer)()
    add = call(gtk, "gtk_container_add", None, pointer, pointer)
    add(event_box, label)
    add(window, event_box)

    mime = Target(b"text/uri-list", 0, 0)
    drag_source_set = call(gtk, "gtk_drag_source_set", None, pointer, integer, c.POINTER(Target), integer, integer)
    drag_source_set(event_box, 1 << 8, c.byref(mime), 1, 1 << 1)
    set_uris = call(gtk, "gtk_selection_data_set_uris", integer, pointer, c.POINTER(c.c_char_p))
    signal = c.CFUNCTYPE(None, pointer, pointer, pointer, c.c_uint, c.c_uint, pointer)

    @signal
    def supply_file(_widget, _context, selection, _info, _timestamp, _data):
        values = (c.c_char_p * 2)(uri, None)
        if set_uris(selection, values):
            print("URI del historial sintético entregada por GTK", flush=True)

    connect = call(gobject, "g_signal_connect_data", c.c_ulong, pointer, c.c_char_p, signal, pointer, pointer, integer)
    connect(event_box, b"drag-data-get", supply_file, None, None, 0)
    call(gtk, "gtk_widget_show_all", None, pointer)(window)
    call(gtk, "gtk_main", None)()


if __name__ == "__main__":
    main()
