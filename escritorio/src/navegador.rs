//! Abre una página en el navegador del jugador, fuera de la app.
//!
//! aiSuited no se conecta: le pasa la dirección al sistema y es el navegador el que la abre. Solo
//! se llama con las direcciones fijas de `aisuited::acerca::pagina`.

/// Linux: primero el portal del escritorio (el navegador lo abre la sesión, no aiSuited, así que
/// no hereda el entorno del AppImage); si no hay portal, `xdg-open` con el entorno limpio.
#[cfg(target_os = "linux")]
pub fn abrir(url: &str) -> std::io::Result<()> {
    if portal(url).is_ok() {
        return Ok(());
    }
    let mut orden = std::process::Command::new("xdg-open");
    orden.arg(url);
    // El AppImage apunta estas variables a sus propias bibliotecas: un navegador que las herede
    // puede no arrancar.
    for variable in [
        "LD_LIBRARY_PATH", "LD_PRELOAD", "GDK_PIXBUF_MODULE_FILE", "GDK_PIXBUF_MODULEDIR",
        "GIO_MODULE_DIR", "GIO_EXTRA_MODULES", "GTK_PATH", "GTK_EXE_PREFIX", "GTK_DATA_PREFIX",
        "GTK_IM_MODULE_FILE", "GSETTINGS_SCHEMA_DIR", "GST_PLUGIN_PATH", "GST_PLUGIN_SYSTEM_PATH",
        "GST_PLUGIN_SYSTEM_PATH_1_0", "GST_PLUGIN_SCANNER", "GST_PLUGIN_SCANNER_1_0",
        "WEBKIT_EXEC_PATH", "PYTHONHOME", "PYTHONPATH", "PERLLIB", "QT_PLUGIN_PATH",
    ] {
        orden.env_remove(variable);
    }
    orden
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "linux")]
fn portal(url: &str) -> Result<(), gtk::glib::Error> {
    use gtk::{gio, glib};
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    let opciones = glib::VariantDict::new(None).end();
    bus.call_sync(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.OpenURI",
        "OpenURI",
        Some(&glib::Variant::tuple_from_iter([
            "".to_variant(),
            url.to_variant(),
            opciones,
        ])),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        gio::Cancellable::NONE,
    )?;
    Ok(())
}

#[cfg(target_os = "linux")]
use gtk::glib::variant::ToVariant;

#[cfg(windows)]
pub fn abrir(url: &str) -> std::io::Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let ancho = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verbo, direccion) = (ancho("open"), ancho(url));
    // SAFETY: las cadenas terminan en NUL y viven durante la llamada.
    let resultado = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verbo.as_ptr(),
            direccion.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW devuelve un valor mayor que 32 si pudo abrir la dirección.
    if resultado as isize > 32 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn abrir(url: &str) -> std::io::Result<()> {
    std::process::Command::new("open").arg(url).spawn().map(|_| ())
}
