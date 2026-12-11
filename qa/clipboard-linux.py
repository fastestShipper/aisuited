"""UTF-8 clipboard bridge for the private Xvfb test display."""
import ctypes as c
import sys


def call(library, name, result, *parameters):
    function = getattr(library, name)
    function.restype = result
    function.argtypes = parameters
    return function


def main():
    gtk = c.CDLL("libgtk-3.so.0")
    gdk = c.CDLL("libgdk-3.so.0")
    glib = c.CDLL("libglib-2.0.so.0")
    pointer = c.c_void_p
    call(gtk, "gtk_init", None, pointer, pointer)(None, None)
    atom = call(gdk, "gdk_atom_intern", pointer, c.c_char_p, c.c_int)(b"CLIPBOARD", 0)
    clipboard = call(gtk, "gtk_clipboard_get", pointer, pointer)(atom)

    if sys.argv[1] == "read":
        buffer = call(gtk, "gtk_clipboard_wait_for_text", pointer, pointer)(clipboard)
        if not buffer:
            raise RuntimeError("El portapapeles GTK no contiene texto")
        sys.stdout.buffer.write(c.string_at(buffer))
        call(glib, "g_free", None, pointer)(buffer)
        return

    value = sys.argv[2].encode("utf-8")
    call(gtk, "gtk_clipboard_set_text", None, pointer, c.c_char_p, c.c_int)(
        clipboard, value, len(value),
    )
    print("GTK clipboard ready", flush=True)
    call(gtk, "gtk_main", None)()


if __name__ == "__main__":
    main()
