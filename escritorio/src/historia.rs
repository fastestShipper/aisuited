//! Solo se reciben imágenes del replayer. La ruta la elige el usuario.
use std::path::Path;
use tauri::{
    WebviewWindow,
    ipc::{InvokeBody, Request},
};

const INVALID: &str = "Formato de imagen inválido.";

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

fn write_png(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let (width, height) = dimensions(bytes.len())?;
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err(INVALID.into());
    }
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or(INVALID)?)?;
    let mut encoder = png::Encoder::new(temp.as_file_mut(), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(bytes)?;
    writer.finish()?;
    temp.persist(path)?;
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
    let path = destination.path().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        write_png(destination.path(), &bytes).map_err(|_| INVALID)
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
        write_png(&dir.path().join(format!("aiSuited-{index:03}.png")), &raw)?;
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

// WebKitGTK no siempre ofrece escritura de imágenes desde navigator.clipboard.
#[tauri::command]
pub fn copy_spot_png(request: Request<'_>) -> Result<(), &'static str> {
    #[cfg(target_os = "linux")]
    {
        use gtk::{
            Clipboard, gdk,
            gdk_pixbuf::{Colorspace, Pixbuf},
        };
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
    #[cfg(not(target_os = "linux"))]
    {
        let _ = request;
        Err(INVALID)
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

#[cfg(not(target_os = "linux"))]
fn reveal(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut app = std::process::Command::new("explorer.exe");
    #[cfg(windows)]
    app.arg("/select,");
    #[cfg(not(windows))]
    let mut app = std::process::Command::new("open");
    #[cfg(not(windows))]
    app.arg("-R");
    app.arg(path).spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serie_numerada_y_sin_archivos_parciales() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("uno.png");
        write_png(&file, &vec![255; 1080 * 1080 * 4]).unwrap();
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
            write_png(&path, &data).unwrap();
            let mut png =
                png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()))
                    .read_info()
                    .unwrap();
            assert_eq!(png.info().size(), (w, h));
            let mut out = vec![0; data.len()];
            png.next_frame(&mut out).unwrap();
            assert_eq!(data, out);
            assert!(write_png(&dir.path().join("otro.txt"), &data).is_err());
        }
        assert!(write_png(&dir.path().join("mal.png"), &[0; 8]).is_err());
    }
}
