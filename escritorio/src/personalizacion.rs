//! Capa de personalización: archivos del usuario que viven fuera del código versionado.
//!
//! La carpeta está en los datos de la aplicación (`<datos>/personalizacion`), al lado de
//! la biblioteca, así que ni `git pull` ni el instalador la tocan. Tiene cuatro
//! subcarpetas y cada una admite un solo tipo de archivo:
//!
//! | Subcarpeta | Archivos | Para qué |
//! |------------|----------|----------|
//! | `temas/`   | `.json`  | Paletas `aiSuited.palette/v1` o `v2`, como las de `ui/temas/`. |
//! | `reglas/`  | `.json`  | Filtros y estadísticas `aiSuited.study-rule/v1`. |
//! | `estilos/` | `.css`   | Hojas de estilo que se cargan después de las de la app. |
//! | `scripts/` | `.js`    | Extensiones de interfaz que usan `window.aiSuited`. |
//!
//! Este módulo no depende de Tauri: lista, valida y resuelve rutas. El escritorio
//! sirve `estilos/` y `scripts/` por el protocolo `aisuited-personal`, que la política
//! de contenido permite solo para hojas de estilo y scripts.
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Ruta de otra carpeta de personalización (por ejemplo, `custom/` de un clon del repo).
pub const VARIABLE_CARPETA: &str = "AISUITED_PERSONALIZACION";
/// Con el valor `1`, la app arranca sin personalización (modo seguro).
pub const VARIABLE_APAGAR: &str = "AISUITED_SIN_PERSONALIZACION";
/// Nombre de la carpeta dentro de los datos de la aplicación.
pub const NOMBRE_CARPETA: &str = "personalizacion";
/// Esquema propio con que el escritorio sirve `estilos/` y `scripts/`.
pub const PROTOCOLO: &str = "aisuited-personal";
/// Tamaño máximo de cada archivo.
pub const MAX_BYTES: u64 = 256 * 1024;
/// Archivos que se leen como máximo en cada subcarpeta.
pub const MAX_ARCHIVOS: usize = 64;

/// Las subcarpetas conocidas, con la extensión que admiten.
pub const SUBCARPETAS: [(&str, &str); 4] =
    [("temas", "json"), ("reglas", "json"), ("estilos", "css"), ("scripts", "js")];

const LEEME: &str = "Personalización de aiSuited
=============================

Esta carpeta es tuya. Ni las actualizaciones ni el instalador la borran ni la cambian.
La app la lee al arrancar; después de cambiar un archivo, cierra y vuelve a abrir aiSuited.

temas/    Paletas en JSON (aiSuited.palette/v1 o v2). Aparecen en Ayuda > Apariencia.
reglas/   Filtros y estadísticas en JSON (aiSuited.study-rule/v1). Aparecen en
          Mis filtros y estadísticas; las estadísticas se activan en Mis números.
estilos/  Hojas CSS que se aplican encima del tema.
scripts/  Extensiones de interfaz en JavaScript que usan window.aiSuited.

Los nombres de archivo usan letras sin tildes, números, punto, guion y guion bajo.
Cada archivo pesa como máximo 256 KB y se leen hasta 64 por carpeta, en orden alfabético.

Instala solo scripts de confianza. Pueden leer tus manos, cambiar datos y usar el destino de pedidos.
Para arrancar sin personalización, abre aiSuited con AISUITED_SIN_PERSONALIZACION=1.
Guía completa: PERSONALIZACION.md en el repositorio de aiSuited.
";

/// Un archivo JSON leído de `temas/` o `reglas/`. La interfaz valida su contenido.
#[derive(Debug, Serialize)]
pub struct Documento {
    pub archivo: String,
    pub datos: serde_json::Value,
}

/// Lo que encontró la app en la carpeta. `avisos` explica cada archivo que se omitió.
#[derive(Debug, Default, Serialize)]
pub struct Inventario {
    pub carpeta: Option<String>,
    pub activa: bool,
    pub temas: Vec<Documento>,
    pub reglas: Vec<Documento>,
    pub estilos: Vec<String>,
    pub scripts: Vec<String>,
    pub avisos: Vec<String>,
}

/// Decide qué carpeta usar a partir de los datos de la app y de dos variables:
/// `apagar` (modo seguro) y `elegida` (otra ruta). Sin variables, `<datos>/personalizacion`.
pub fn resolver(datos_app: &Path, elegida: Option<&str>, apagar: Option<&str>) -> Option<PathBuf> {
    if apagar.is_some_and(|v| v.trim() == "1") {
        return None;
    }
    match elegida.map(str::trim).filter(|v| !v.is_empty()) {
        Some(ruta) => Some(std::path::absolute(ruta).unwrap_or_else(|_| PathBuf::from(ruta))),
        None => Some(datos_app.join(NOMBRE_CARPETA)),
    }
}

/// La carpeta según las variables de entorno del proceso y, en un clon del repo compilado en
/// modo desarrollo, su `custom/`. La usan la app y el conector MCP, para leer la misma.
pub fn carpeta(datos_app: &Path) -> Option<PathBuf> {
    let elegida = std::env::var(VARIABLE_CARPETA).ok().or_else(carpeta_del_clon);
    let apagar = std::env::var(VARIABLE_APAGAR).ok();
    resolver(datos_app, elegida.as_deref(), apagar.as_deref())
}

/// Al compilar en modo desarrollo desde un clon, `custom/` en la raíz del repo (ignorada
/// por git) sustituye a la carpeta de datos si existe. Las versiones publicadas no la usan.
fn carpeta_del_clon() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let custom = Path::new(env!("CARGO_MANIFEST_DIR")).parent()?.join("custom");
    custom.is_dir().then(|| custom.display().to_string())
}

/// Crea la carpeta, sus subcarpetas y el `LEEME.txt` si faltan. Nunca sobrescribe nada.
pub fn preparar(carpeta: &Path) -> std::io::Result<()> {
    for (sub, _) in SUBCARPETAS {
        std::fs::create_dir_all(carpeta.join(sub))?;
    }
    let leeme = carpeta.join("LEEME.txt");
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&leeme) {
        Ok(mut archivo) => std::io::Write::write_all(&mut archivo, LEEME.as_bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

/// Un nombre de archivo admitido: empieza con letra o número, sin rutas ni caracteres
/// que haya que codificar en una URL, y con la extensión de su subcarpeta.
pub fn nombre_valido(nombre: &str, extension: &str) -> bool {
    let Some(base) = nombre.strip_suffix(extension).and_then(|b| b.strip_suffix('.')) else {
        return false;
    };
    nombre.len() <= 80
        && !base.is_empty()
        && base.as_bytes()[0].is_ascii_alphanumeric()
        && base.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// Lee la carpeta. Si no existe o está apagada, devuelve un inventario vacío.
pub fn inventario(carpeta: Option<&Path>) -> Inventario {
    let Some(carpeta) = carpeta else {
        return Inventario::default();
    };
    let mut inv = Inventario {
        carpeta: Some(carpeta.display().to_string()),
        activa: true,
        ..Inventario::default()
    };
    for (sub, extension) in SUBCARPETAS {
        for nombre in listar(carpeta, sub, extension, &mut inv.avisos) {
            let relativa = format!("{sub}/{nombre}");
            match sub {
                "temas" | "reglas" => match leer_json(&carpeta.join(sub).join(&nombre)) {
                    Ok(datos) => {
                        let doc = Documento { archivo: relativa, datos };
                        if sub == "temas" { inv.temas.push(doc) } else { inv.reglas.push(doc) }
                    }
                    Err(motivo) => inv.avisos.push(format!("{relativa}: {motivo}")),
                },
                "estilos" => inv.estilos.push(nombre),
                _ => inv.scripts.push(nombre),
            }
        }
    }
    inv
}

fn listar(carpeta: &Path, sub: &str, extension: &str, avisos: &mut Vec<String>) -> Vec<String> {
    let Ok(entradas) = std::fs::read_dir(carpeta.join(sub)) else {
        return Vec::new();
    };
    let mut nombres: Vec<String> = Vec::new();
    for entrada in entradas.flatten() {
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        // Archivos ocultos y copias de los editores no son personalización.
        if nombre.starts_with('.') || nombre.ends_with('~') {
            continue;
        }
        if !nombre_valido(&nombre, extension) {
            avisos.push(format!(
                "{sub}/{nombre}: se omite; usa un nombre sin espacios ni tildes que termine en .{extension}"
            ));
            continue;
        }
        match std::fs::metadata(entrada.path()) {
            Ok(m) if !m.is_file() => continue,
            Ok(m) if m.len() > MAX_BYTES => {
                avisos.push(format!("{sub}/{nombre}: se omite; pesa más de 256 KB"));
            }
            Ok(_) => nombres.push(nombre),
            Err(_) => avisos.push(format!("{sub}/{nombre}: no se pudo leer")),
        }
    }
    nombres.sort();
    if nombres.len() > MAX_ARCHIVOS {
        avisos.push(format!("{sub}: se leen los primeros {MAX_ARCHIVOS} archivos"));
        nombres.truncate(MAX_ARCHIVOS);
    }
    nombres
}

fn leer_json(ruta: &Path) -> Result<serde_json::Value, String> {
    let texto = std::fs::read_to_string(ruta).map_err(|_| "no se pudo leer como texto UTF-8".to_owned())?;
    serde_json::from_str(texto.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("JSON inválido en la línea {}, columna {}", e.line(), e.column()))
}

/// Resuelve la ruta de una petición del protocolo (`/estilos/x.css`, `/scripts/y.js`).
/// Solo sirve esas dos subcarpetas, nombres válidos y archivos dentro del límite.
/// Devuelve la ruta en disco y el tipo MIME.
pub fn archivo_servible(carpeta: &Path, ruta: &str) -> Option<(PathBuf, &'static str)> {
    let ruta = ruta.strip_prefix('/').unwrap_or(ruta);
    let (sub, nombre) = ruta.split_once('/')?;
    let (extension, mime) = match sub {
        "estilos" => ("css", "text/css; charset=utf-8"),
        "scripts" => ("js", "text/javascript; charset=utf-8"),
        _ => return None,
    };
    if !nombre_valido(nombre, extension) {
        return None;
    }
    let destino = carpeta.join(sub).join(nombre);
    let meta = std::fs::metadata(&destino).ok()?;
    (meta.is_file() && meta.len() <= MAX_BYTES).then_some((destino, mime))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_sin_rutas_ni_caracteres_codificados() {
        assert!(nombre_valido("mi-tema_2.json", "json"));
        assert!(nombre_valido("10.ajustes.css", "css"));
        for malo in ["../x.json", "a/b.json", ".oculto.json", "x.json.txt", "con espacio.json", "ñandú.json", ".json", "x%2F.json", "x.JSON"] {
            assert!(!nombre_valido(malo, "json"), "{malo}");
        }
        assert!(!nombre_valido(&format!("{}.js", "a".repeat(80)), "js"));
    }

    #[test]
    fn la_variable_elige_otra_carpeta_y_el_modo_seguro_la_apaga() {
        let datos = Path::new("/datos/app");
        assert_eq!(resolver(datos, None, None), Some(datos.join("personalizacion")));
        assert_eq!(resolver(datos, Some("  "), Some("0")), Some(datos.join("personalizacion")));
        // Una ruta absoluta en cualquier sistema («/repo/custom» no lo es en Windows: le falta la unidad).
        let otra = std::env::temp_dir().join("custom");
        let texto = otra.to_str().unwrap();
        assert_eq!(resolver(datos, Some(texto), None), Some(otra.clone()));
        assert!(resolver(datos, Some("custom"), None).unwrap().is_absolute());
        assert_eq!(resolver(datos, Some(texto), Some("1")), None);
    }
}
