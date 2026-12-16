//! Solo se reciben imágenes del replayer. La ruta la elige el usuario.
use std::path::{Path, PathBuf};
use tauri::{
    WebviewWindow,
    ipc::{InvokeBody, Request},
};

const INVALID: &str = "Formato de imagen inválido.";
// El diálogo confirmó «x», pero «x.png» ya estaba: no se reemplaza nunca sin preguntar.
const EXISTS: &str = "Ya hay un PNG con ese nombre y no se reemplazó. Elige otro nombre o escríbelo con .png para reemplazarlo.";

// Avisos de «Copiar imagen» cuando el portapapeles de la web falla. La interfaz los traduce.
#[cfg_attr(not(windows), allow(dead_code))]
const CLIPBOARD_BUSY: &str =
    "Otro programa está usando el portapapeles. Vuelve a intentarlo en un momento.";
#[cfg_attr(any(target_os = "linux", windows), allow(dead_code))]
const NO_CLIPBOARD: &str = "En macOS, aiSuited no puede copiar la imagen al portapapeles. Usa Guardar PNG y adjunta el archivo.";

fn dimensions(len: usize) -> Result<(u32, u32), &'static str> {
    [(1080, 1920), (1080, 1080), (1600, 900)]
        .into_iter()
        .find(|(w, h)| (w * h * 4) as usize == len)
        .ok_or(INVALID)
}

fn pixels(request: &Request<'_>) -> Result<Vec<u8>, &'static str> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(INVALID);
    };
    dimensions(bytes.len())?;
    Ok(bytes.clone())
}

fn is_png(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
}

/// Ruta final de «Guardar PNG». Si el nombre no termina en .png, se agrega. El segundo
/// valor dice si se puede reemplazar un archivo que ya exista: solo cuando el diálogo
/// lo preguntó, es decir, cuando el nombre elegido ya era el definitivo.
fn png_destination(chosen: &Path) -> (PathBuf, bool) {
    if is_png(chosen) {
        return (chosen.to_owned(), true);
    }
    let mut name = chosen.as_os_str().to_owned();
    // «mano.» pasa a «mano.png», no a «mano..png».
    name.push(if chosen.as_os_str().as_encoded_bytes().ends_with(b".") {
        "png"
    } else {
        ".png"
    });
    (PathBuf::from(name), false)
}

fn encode_png(
    out: impl std::io::Write,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), png::EncodingError> {
    let mut encoder = png::Encoder::new(out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()
}

fn write_png(path: &Path, bytes: &[u8], replace: bool) -> Result<(), Box<dyn std::error::Error>> {
    let (width, height) = dimensions(bytes.len())?;
    if !is_png(path) {
        return Err(INVALID.into());
    }
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or(INVALID)?)?;
    encode_png(temp.as_file_mut(), width, height, bytes)?;
    if replace {
        temp.persist(path)?;
    } else {
        // Sin reemplazo y sin carrera entre comprobar y escribir: el sistema rechaza el
        // cambio de nombre si el archivo apareció. El temporal se borra al fallar.
        temp.persist_noclobber(path)
            .map_err(|e| -> Box<dyn std::error::Error> {
                if e.error.kind() == std::io::ErrorKind::AlreadyExists || path.exists() {
                    EXISTS.into()
                } else {
                    e.error.into()
                }
            })?;
    }
    Ok(())
}

#[tauri::command]
pub async fn save_spot_png(
    window: WebviewWindow,
    saved: tauri::State<'_, SavedSpot>,
    request: Request<'_>,
) -> Result<bool, &'static str> {
    let bytes = pixels(&request)?;
    let (w, h) = dimensions(bytes.len())?;
    let Some(destination) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_file_name(format!("aiSuited-{w}x{h}.png"))
        .add_filter("PNG", &["png"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    let (path, replace) = png_destination(destination.path());
    let target = path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        write_png(&target, &bytes, replace).map_err(|e| {
            if e.to_string() == EXISTS {
                EXISTS
            } else {
                INVALID
            }
        })
    })
    .await
    .map_err(|_| INVALID)??;
    *saved.0.lock().map_err(|_| INVALID)? = Some(path);
    Ok(true)
}

// Serie de imágenes PNG con prefijos de longitud. Procesamos una por vez y solo
// publicamos la carpeta al terminar. El nombre independiente evita pisar otras manos.
fn write_series(
    parent: &Path,
    mut input: &[u8],
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new()
        .prefix("aiSuited-")
        .tempdir_in(parent)?;
    let mut index = 0;
    let mut size = None;
    while !input.is_empty() {
        let (header, data) = input.split_first_chunk::<4>().ok_or(INVALID)?;
        let (bytes, remaining) = data
            .split_at_checked(u32::from_le_bytes(*header) as usize)
            .ok_or(INVALID)?;
        input = remaining;
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_ignore_text_chunk(true);
        decoder.set_ignore_iccp_chunk(true);
        let header = decoder.read_header_info()?;
        let (w, h) = header.size();
        if !matches!((w, h), (1080, 1920) | (1080, 1080) | (1600, 900))
            || size.is_some_and(|prev| prev != (w, h))
            || header.bit_depth != png::BitDepth::Eight
            || !matches!(
                header.color_type,
                png::ColorType::Rgb | png::ColorType::Rgba
            )
        {
            return Err(INVALID.into());
        }
        size = Some((w, h));
        let mut reader = decoder.read_info()?;
        let mut raw = vec![0; (w * h * 4) as usize];
        let frame = reader.next_frame(&mut raw)?;
        if (frame.width, frame.height) != (w, h) {
            return Err(INVALID.into());
        }
        if frame.color_type == png::ColorType::Rgb {
            for i in (0..(w * h) as usize).rev() {
                raw.copy_within(i * 3..i * 3 + 3, i * 4);
                raw[i * 4 + 3] = 255;
            }
        }
        index += 1;
        write_png(
            &dir.path().join(format!("aiSuited-{index:03}.png")),
            &raw,
            false,
        )?;
    }
    if index < 2 {
        return Err(INVALID.into());
    }
    Ok(dir.keep().join("aiSuited-001.png"))
}

#[tauri::command]
pub async fn save_spot_series(
    window: WebviewWindow,
    saved: tauri::State<'_, SavedSpot>,
    request: Request<'_>,
) -> Result<bool, &'static str> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(INVALID);
    };
    if bytes.is_empty() || bytes.len() > 96 * 1024 * 1024 {
        return Err(INVALID);
    }
    let data = bytes.clone();
    let Some(destination) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .pick_folder()
        .await
    else {
        return Ok(false);
    };
    let path = tauri::async_runtime::spawn_blocking(move || {
        write_series(destination.path(), &data).map_err(|_| INVALID)
    })
    .await
    .map_err(|_| INVALID)??;
    *saved.0.lock().map_err(|_| INVALID)? = Some(path);
    Ok(true)
}

// Respaldo de navigator.clipboard.write: WebKitGTK no siempre ofrece escribir imágenes, y
// WebView2 puede negarlo. El comando no es async, así que corre en el hilo de la ventana.
#[tauri::command]
pub fn copy_spot_png(window: WebviewWindow, request: Request<'_>) -> Result<(), &'static str> {
    #[cfg(windows)]
    {
        let bytes = pixels(&request)?;
        let (w, h) = dimensions(bytes.len())?;
        let mut png = Vec::new();
        encode_png(&mut png, w, h, &bytes).map_err(|_| INVALID)?;
        let dib = dib_v5(&bytes, w, h);
        let owner = window.hwnd().map_or(std::ptr::null_mut(), |hwnd| hwnd.0);
        clipboard_windows::copy(owner, &[("PNG", png.as_slice()), ("", dib.as_slice())])
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::{
            Clipboard, gdk,
            gdk_pixbuf::{Colorspace, Pixbuf},
        };
        let _ = window;
        let bytes = pixels(&request)?;
        let (w, h) = dimensions(bytes.len())?;
        let image = Pixbuf::from_mut_slice(
            bytes,
            Colorspace::Rgb,
            true,
            8,
            w as i32,
            h as i32,
            (4 * w) as i32,
        );
        Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_image(&image);
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (window, request);
        Err(NO_CLIPBOARD)
    }
}

/// Imagen para el portapapeles de Windows (CF_DIBV5): cabecera BITMAPV5HEADER de 124 bytes
/// y píxeles BGRA de 32 bits con alfa, de la fila de abajo a la de arriba, como los leen
/// todos los programas. Windows ofrece desde aquí CF_DIB y CF_BITMAP a quien los pida.
#[cfg(any(windows, test))]
const DIB_V5_HEADER: u32 = 124;
#[cfg(any(windows, test))]
fn dib_v5(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(DIB_V5_HEADER as usize + rgba.len());
    let mut put = |value: u32| out.extend_from_slice(&value.to_le_bytes());
    put(DIB_V5_HEADER);
    put(width);
    put(height); // positivo: de abajo arriba
    put(1 | 32 << 16); // un plano, 32 bits por píxel
    put(3); // BI_BITFIELDS: las máscaras de abajo
    put(rgba.len() as u32);
    for _ in 0..4 {
        put(0); // resolución y paleta
    }
    for mask in [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000] {
        put(mask); // rojo, verde, azul y alfa
    }
    put(0x7352_4742); // LCS_sRGB
    for _ in 0..12 {
        put(0); // extremos CIE y gamma: no se usan con sRGB
    }
    put(4); // LCS_GM_IMAGES
    for _ in 0..3 {
        put(0); // sin perfil ICC
    }
    for row in rgba.chunks_exact(width as usize * 4).rev() {
        for [r, g, b, a] in row.as_chunks::<4>().0 {
            out.extend_from_slice(&[*b, *g, *r, *a]);
        }
    }
    out
}

#[cfg(windows)]
mod clipboard_windows {
    use super::{CLIPBOARD_BUSY, DIB_V5_HEADER, INVALID};
    use windows_sys::Win32::{
        Foundation::{GlobalFree, HWND},
        Graphics::Gdi::{BI_BITFIELDS, BITMAPV5HEADER, LCS_GM_IMAGES},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW,
                SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_DIBV5,
        },
        UI::ColorSystem::LCS_sRGB,
    };

    // dib_v5 escribe la cabecera a mano: se comprueba aquí contra la de Windows.
    const _: () = assert!(size_of::<BITMAPV5HEADER>() == DIB_V5_HEADER as usize);
    const _: () = assert!(BI_BITFIELDS == 3 && LCS_GM_IMAGES == 4 && LCS_sRGB == 0x7352_4742);

    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    /// Deja los formatos en el portapapeles, en orden. Un nombre vacío es CF_DIBV5; otro
    /// nombre es un formato registrado («PNG», el que leen los navegadores y los chats).
    pub fn copy(owner: HWND, formats: &[(&str, &[u8])]) -> Result<(), &'static str> {
        // Otro programa puede tener el portapapeles abierto un instante.
        let mut tries = 0;
        while unsafe { OpenClipboard(owner) } == 0 {
            tries += 1;
            if tries == 10 {
                return Err(CLIPBOARD_BUSY);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let _open = Open;
        if unsafe { EmptyClipboard() } == 0 {
            return Err(CLIPBOARD_BUSY);
        }
        for (name, data) in formats {
            let format = if name.is_empty() {
                u32::from(CF_DIBV5)
            } else {
                let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
                unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
            };
            if format == 0 || !set(format, data) {
                return Err(INVALID);
            }
        }
        Ok(())
    }

    // Tras SetClipboardData la memoria es del sistema; si falla, se libera aquí.
    fn set(format: u32, data: &[u8]) -> bool {
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, data.len());
            if memory.is_null() {
                return false;
            }
            let target = GlobalLock(memory).cast::<u8>();
            if target.is_null() {
                GlobalFree(memory);
                return false;
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
            GlobalUnlock(memory);
            if SetClipboardData(format, memory).is_null() {
                GlobalFree(memory);
                return false;
            }
        }
        true
    }
}

// No se aceptan rutas desde la interfaz. Solo se puede revelar la última exportación local.
#[derive(Default)]
pub struct SavedSpot(std::sync::Mutex<Option<std::path::PathBuf>>);

#[tauri::command]
pub async fn reveal_spot_png(saved: tauri::State<'_, SavedSpot>) -> Result<(), &'static str> {
    let path = saved
        .0
        .lock()
        .map_err(|_| INVALID)?
        .clone()
        .ok_or(INVALID)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !path.is_file() {
            return Err(INVALID);
        }
        reveal(&path).map_err(|_| INVALID)
    })
    .await
    .map_err(|_| INVALID)?
}

#[cfg(target_os = "linux")]
fn reveal(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use gtk::{gio, glib::variant::ToVariant};
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    let service = "org.freedesktop.FileManager1";
    let url = tauri::Url::from_file_path(path).map_err(|_| INVALID)?;
    bus.call_sync(
        Some(service),
        "/org/freedesktop/FileManager1",
        service,
        "ShowItems",
        Some(&(vec![url.as_str()], "").to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        gio::Cancellable::NONE,
    )?;
    Ok(())
}

#[cfg(windows)]
fn reveal(path: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let text = path.to_str().ok_or(std::io::ErrorKind::InvalidInput)?;
    // El Shell abre la carpeta con el archivo seleccionado. En Windows real, explorer.exe /select
    // abría la carpeta correcta sin seleccionar nada; queda como respaldo si el Shell falla.
    if let Some(plain) = explorer_path(text) {
        if select_in_shell(&plain) {
            // Cuando el Explorador abre su primera ventana, a veces la muestra sin dejar el archivo
            // seleccionado. Un segundo pedido, con la ventana ya abierta, la reutiliza y lo selecciona.
            // Solo se repite si esa carpeta sigue al frente: si el usuario la cerró o volvió a otra
            // ventana, no se le vuelve a abrir ni se le quita el foco.
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if explorer_in_front(&plain) {
                    select_in_shell(&plain);
                }
            });
            return Ok(());
        }
    }
    let arg = explorer_select_arg(text).ok_or(std::io::ErrorKind::InvalidInput)?;
    std::process::Command::new("explorer.exe")
        .raw_arg(arg)
        .spawn()
        .map(|_| ())
}

/// true si la ventana al frente es del Explorador y muestra la carpeta del archivo.
#[cfg(windows)]
fn explorer_in_front(path: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowTextW,
    };
    let Some(folder) = Path::new(path)
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
    else {
        return false;
    };
    let mut class = [0u16; 64];
    let mut title = [0u16; 1024];
    // SAFETY: los búferes viven durante las llamadas y se pasa su largo real.
    let (class, title) = unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return false;
        }
        let c = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        let t = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        (
            String::from_utf16_lossy(&class[..c.max(0) as usize]),
            String::from_utf16_lossy(&title[..t.max(0) as usize]),
        )
    };
    class == "CabinetWClass" && title.contains(folder)
}

/// Abre la carpeta del archivo en el Explorador y lo deja seleccionado, como «Mostrar en la
/// carpeta» de los navegadores. Devuelve false si el Shell no pudo hacerlo.
#[cfg(windows)]
fn select_in_shell(path: &str) -> bool {
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` termina en NUL y vive durante las llamadas; el PIDL se libera una sola vez
    // y COM se cierra solo si este hilo lo inició.
    unsafe {
        let com = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as _,
        );
        let item = ILCreateFromPathW(wide.as_ptr());
        let shown =
            !item.is_null() && SHOpenFolderAndSelectItems(item, 0, std::ptr::null(), 0) >= 0;
        if !item.is_null() {
            ILFree(item);
        }
        if com >= 0 {
            CoUninitialize();
        }
        shown
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn reveal(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
}

/// Argumento de explorer.exe para abrir la carpeta con el archivo elegido. explorer.exe no
/// sigue las reglas de comillas de los demás programas: lee `/select,` y la ruta como un
/// solo argumento y corta en las comas. Por eso va crudo (`raw_arg`) y con la ruta entre
/// comillas, para que un espacio, una coma o una tilde no la partan. Windows no admite
/// comillas en los nombres de archivo: si aparecen, no se abre nada.
#[cfg(any(windows, test))]
fn explorer_select_arg(path: &str) -> Option<String> {
    explorer_path(path).map(|path| format!(r#"/select,"{path}""#))
}

/// La ruta tal como la entienden el Explorador y el Shell, sin el prefijo de rutas extendidas.
#[cfg(any(windows, test))]
fn explorer_path(path: &str) -> Option<String> {
    if path.is_empty() || path.contains('"') {
        return None;
    }
    // explorer.exe no entiende las rutas extendidas `\\?\C:\…` ni `\\?\UNC\…`.
    let path = match path.strip_prefix(r"\\?\") {
        Some(rest) if rest.get(1..3) == Some(r":\") => rest.to_owned(),
        Some(rest)
            if rest
                .get(..4)
                .is_some_and(|p| p.eq_ignore_ascii_case(r"UNC\")) =>
        {
            format!(r"\\{}", &rest[4..])
        }
        _ => path.to_owned(),
    };
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serie_numerada_y_sin_archivos_parciales() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("uno.png");
        write_png(&file, &vec![255; 1080 * 1080 * 4], true).unwrap();
        let png = std::fs::read(file).unwrap();
        let mut payload = Vec::new();
        for _ in 0..2 {
            payload.extend_from_slice(&(png.len() as u32).to_le_bytes());
            payload.extend_from_slice(&png);
        }
        assert!(write_series(dir.path(), &payload[..payload.len() - 1]).is_err());
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
        let first = write_series(dir.path(), &payload).unwrap();
        assert!(first.is_file());
        assert!(first.with_file_name("aiSuited-002.png").is_file());
    }

    #[test]
    fn las_tres_laminas_solo_contienen_pixeles_png() {
        let dir = tempfile::tempdir().unwrap();
        for (w, h) in [(1080, 1920), (1080, 1080), (1600, 900)] {
            let path = dir.path().join(format!("{h}.png"));
            let data = vec![96; (w * h * 4) as usize];
            write_png(&path, &data, true).unwrap();
            let mut png =
                png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()))
                    .read_info()
                    .unwrap();
            assert_eq!(png.info().size(), (w, h));
            let mut out = vec![0; data.len()];
            png.next_frame(&mut out).unwrap();
            assert_eq!(data, out);
            assert!(write_png(&dir.path().join("otro.txt"), &data, true).is_err());
        }
        assert!(write_png(&dir.path().join("mal.png"), &[0; 8], true).is_err());
    }

    #[test]
    fn guardar_sin_png_agrega_la_extension_y_no_pisa_otro_archivo() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        assert_eq!(png_destination(&path("mano")), (path("mano.png"), false));
        assert_eq!(png_destination(&path("mano.")), (path("mano.png"), false));
        assert_eq!(
            png_destination(&path("mano.v2")),
            (path("mano.v2.png"), false)
        );
        assert_eq!(
            png_destination(&path("Mesa final.PNG")),
            (path("Mesa final.PNG"), true)
        );
        let blanco = vec![255; 1080 * 1080 * 4];
        let gris = vec![96; 1080 * 1080 * 4];

        // «mano» → «mano.png», nuevo.
        let (destino, replace) = png_destination(&path("mano"));
        write_png(&destino, &blanco, replace).unwrap();
        let primero = std::fs::read(&destino).unwrap();
        assert!(!path("mano").exists());

        // El diálogo confirmó «mano», pero «mano.png» ya existe: error claro y nada cambia.
        let error = write_png(&destino, &gris, replace).unwrap_err();
        assert_eq!(error.to_string(), EXISTS);
        assert_eq!(std::fs::read(&destino).unwrap(), primero);
        let nombres: Vec<_> = dir
            .path()
            .read_dir()
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(nombres, ["mano.png"], "sin temporales ni copias");

        // Si el jugador escribe «mano.png», el diálogo ya preguntó: se reemplaza.
        let (destino, replace) = png_destination(&path("mano.png"));
        write_png(&destino, &gris, replace).unwrap();
        assert_ne!(std::fs::read(&destino).unwrap(), primero);
    }

    #[test]
    fn la_imagen_del_portapapeles_de_windows_va_en_bgra_de_abajo_arriba() {
        // 2 × 2: arriba rojo y verde; abajo azul y blanco translúcido.
        let rgba = [
            255, 0, 0, 255, 0, 255, 0, 255, //
            0, 0, 255, 255, 255, 255, 255, 128,
        ];
        let dib = dib_v5(&rgba, 2, 2);
        let field = |at: usize| u32::from_le_bytes(dib[at..at + 4].try_into().unwrap());
        assert_eq!(dib.len(), 124 + 16);
        assert_eq!((field(0), field(4), field(8)), (124, 2, 2));
        assert_eq!(field(12), 1 | 32 << 16);
        assert_eq!((field(16), field(20)), (3, 16));
        assert_eq!(
            [field(40), field(44), field(48), field(52)],
            [0xff0000, 0xff00, 0xff, 0xff000000]
        );
        assert_eq!((field(56), field(108)), (0x7352_4742, 4));
        assert_eq!(
            &dib[124..],
            &[
                255, 0, 0, 255, 255, 255, 255, 128, // fila de abajo primero
                0, 0, 255, 255, 0, 255, 0, 255,
            ]
        );
        let lamina = vec![7; 1080 * 1920 * 4];
        assert_eq!(dib_v5(&lamina, 1080, 1920).len(), 124 + lamina.len());
    }

    #[test]
    fn explorer_recibe_select_y_la_ruta_entre_comillas_en_un_solo_argumento() {
        assert_eq!(
            explorer_select_arg(r"C:\Users\Ana María\Imágenes\mano, final (2).png").as_deref(),
            Some(r#"/select,"C:\Users\Ana María\Imágenes\mano, final (2).png""#)
        );
        assert_eq!(
            explorer_select_arg(r"D:\Poker,Manos\aiSuited-x7Q\aiSuited-001.png").as_deref(),
            Some(r#"/select,"D:\Poker,Manos\aiSuited-x7Q\aiSuited-001.png""#)
        );
        assert_eq!(
            explorer_select_arg(r"\\nas\compartido\señor ñandú.png").as_deref(),
            Some(r#"/select,"\\nas\compartido\señor ñandú.png""#)
        );
        assert_eq!(
            explorer_select_arg(r"\\?\C:\Largo\mano.png").as_deref(),
            Some(r#"/select,"C:\Largo\mano.png""#)
        );
        assert_eq!(
            explorer_select_arg(r"\\?\UNC\nas\compartido\mano.png").as_deref(),
            Some(r#"/select,"\\nas\compartido\mano.png""#)
        );
        assert_eq!(
            explorer_select_arg(r"\\?\Volume{0}\aéb.png").as_deref(),
            Some(r#"/select,"\\?\Volume{0}\aéb.png""#)
        );
        assert_eq!(
            explorer_select_arg(r"\\?\aaé.png").as_deref(),
            Some(r#"/select,"\\?\aaé.png""#)
        );
        assert_eq!(explorer_select_arg(r#"C:\a"b.png"#), None);
        assert_eq!(explorer_select_arg(""), None);
    }
}
