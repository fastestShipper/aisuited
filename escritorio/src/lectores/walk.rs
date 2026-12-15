//! Lectura de ZIP con topes de tamaño y expansión de un nivel de anidación.

use std::io::{Cursor, Read};

/// Extension of a file name (with the dot; "" when there is none or the name starts with it).
pub fn file_suffix(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    }
}

/// Más bytes descomprimidos que se leen de una entrada de un .zip.
pub const ZIP_MAX_ENTRADA: u64 = 512 << 20;
/// Más bytes descomprimidos que se leen de un .zip entero (sus entradas y las de un .zip dentro
/// de él gastan del mismo presupuesto). Un año de un jugador de mucho volumen (~1 millón de
/// manos, 1,5–2 GB de texto) entra holgado.
pub const ZIP_MAX_TOTAL: u64 = 4 << 30;
/// Más entradas que se leen de un .zip (contando las de un .zip dentro de él).
pub const ZIP_MAX_ENTRADAS: usize = 100_000;
/// Una entrada no puede descomprimirse a más de 250 veces lo que ocupa comprimida (el texto de
/// los historiales queda por debajo de 20; una bomba de ceros llega a ~1000)...
pub const ZIP_MAX_PROPORCION: u64 = 250;
/// ...salvo que quede en 1 MB o menos.
pub const ZIP_MIN_PROPORCION: u64 = 1 << 20;

/// Topes al leer un .zip (por defecto, las constantes `ZIP_MAX_*`).
#[derive(Clone, Copy, Debug)]
pub struct TopesZip {
    pub entrada: u64,
    pub total: u64,
    pub entradas: usize,
    pub proporcion: u64,
    pub min_proporcion: u64,
}

impl Default for TopesZip {
    fn default() -> Self {
        TopesZip {
            entrada: ZIP_MAX_ENTRADA,
            total: ZIP_MAX_TOTAL,
            entradas: ZIP_MAX_ENTRADAS,
            proporcion: ZIP_MAX_PROPORCION,
            min_proporcion: ZIP_MIN_PROPORCION,
        }
    }
}

/// Lo que queda por leer de un .zip.
struct Presupuesto {
    topes: TopesZip,
    bytes: u64,
    entradas: usize,
}

/// Lee una entrada dentro de los topes: los bytes, o el motivo por el que no se leyó.
fn leer_entrada(e: impl Read, declarado: u64, comprimido: u64, p: &mut Presupuesto) -> Result<Vec<u8>, &'static str> {
    if p.entradas == 0 {
        return Err("el .zip pasa el tope de entradas");
    }
    p.entradas -= 1;
    let por_proporcion = comprimido.saturating_mul(p.topes.proporcion).max(p.topes.min_proporcion);
    let (tope, motivo) = [
        (p.topes.entrada, "la entrada pasa el tope de tamaño"),
        (por_proporcion, "la entrada se descomprime demasiado (posible bomba)"),
        (p.bytes, "el .zip pasa el tope de tamaño descomprimido"),
    ]
    .into_iter()
    .min_by_key(|x| x.0)
    .unwrap_or((0, ""));
    // la capacidad inicial no se fía del tamaño declarado
    let mut buf = Vec::with_capacity(declarado.min(tope).min(64 << 20) as usize);
    let r = e.take(tope.saturating_add(1)).read_to_end(&mut buf);
    p.bytes = p.bytes.saturating_sub(buf.len() as u64);
    if (buf.len() as u64) > tope {
        return Err(motivo);
    }
    r.map_err(|_| "entrada dañada")?;
    Ok(buf)
}

fn read_zip(
    label: &str,
    data: &[u8],
    nested_ok: bool,
    p: &mut Presupuesto,
    f: &mut dyn FnMut(&str, &[u8]),
    omitida: &mut dyn FnMut(&str, &str),
) -> bool {
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(data)) else { return false };
    if z.len() > p.entradas {
        omitida(label, "el .zip pasa el tope de entradas");
        return true;
    }
    let mut idx: Vec<(String, usize)> = Vec::with_capacity(z.len());
    for i in 0..z.len() {
        match z.by_index_raw(i).and_then(|e| e.name().map(|name| name.into_owned())) {
            Ok(name) => idx.push((name, i)),
            Err(_) => omitida(label, "entrada dañada"),
        }
    }
    if nested_ok {
        idx.sort_by(|a, b| a.0.cmp(&b.0));
    }
    for (name, i) in idx {
        let lab = format!("{label}!{name}");
        let mut e = match z.by_index(i) {
            Ok(e) => e,
            Err(_) => {
                omitida(&lab, "entrada que no se puede abrir (cifrada o con otra compresión)");
                continue;
            }
        };
        if e.is_dir() || metadatos_de_mac(&name) {
            continue;
        }
        let (declarado, comprimido) = (e.size(), e.compressed_size());
        let buf = match leer_entrada(&mut e, declarado, comprimido, p) {
            Ok(b) => b,
            Err(motivo) => {
                omitida(&lab, motivo);
                continue;
            }
        };
        if nested_ok && name.to_lowercase().ends_with(".zip") {
            if !read_zip(&lab, &buf, false, p, f, omitida) {
                omitida(&lab, "archivo .zip dañado");
            }
        } else {
            f(&lab, &buf);
        }
    }
    true
}

/// Un ZIP comprimido en macOS lleva `__MACOSX/` y `._nombre` con atributos del Finder,
/// no historiales: se saltan en vez de contarlos como «formato sin reconocer».
pub fn metadatos_de_mac(name: &str) -> bool {
    let name = name.replace('\\', "/");
    name.starts_with("__MACOSX/") || name.rsplit('/').next().is_some_and(|base| base.starts_with("._"))
}

/// Como `read_zip_bytes_informe` con otros topes.
pub fn read_zip_bytes_topes(
    label: &str,
    data: &[u8],
    topes: &TopesZip,
    f: &mut dyn FnMut(&str, &[u8]),
    omitida: &mut dyn FnMut(&str, &str),
) -> bool {
    read_zip(
        label,
        data,
        true,
        &mut Presupuesto { topes: *topes, bytes: topes.total, entradas: topes.entradas },
        f,
        omitida,
    )
}

/// True when the bytes start like a zip archive.
pub fn looks_like_zip(data: &[u8]) -> bool {
    data.len() >= 4 && &data[..4] == b"PK\x03\x04"
}
