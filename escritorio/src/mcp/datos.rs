//! Dónde está la biblioteca que lee el conector.
//!
//! La aplicación guarda sus datos en la carpeta de datos del usuario, bajo el identificador
//! de `tauri.conf.json`: `perfiles.sqlite3` dice qué perfil está activo, el principal vive en
//! la raíz y cada jugador adicional en `jugadores/<id>`. El conector nunca crea perfiles ni
//! bibliotecas: si no existen, lo dice.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::Serialize;

use crate::Library;

const BIBLIOTECA: &str = "biblioteca.sqlite3";
const PERFILES: &str = "perfiles.sqlite3";

/// Manos sintéticas de la ayuda de la aplicación y un torneo sintético de las pruebas.
const EJEMPLOS: &[(&str, &[u8])] = &[
    ("ejemplo-cash.txt", include_bytes!("../../../qa/fixtures/sesion-sintetica.txt")),
    ("ejemplo-torneo.txt", include_bytes!("../../tests/fixtures/pko-personal.txt")),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Perfil {
    pub id: i64,
    pub nombre: String,
    pub activo: bool,
}

pub enum Origen {
    /// La carpeta de datos de la aplicación instalada: sigue al perfil activo.
    Aplicacion(PathBuf),
    /// Otra carpeta con la misma estructura, elegida con `--datos`.
    Carpeta(PathBuf),
    /// Una biblioteca temporal con manos de ejemplo, creada al primer uso.
    Ejemplo(Mutex<Option<Temporal>>),
}

impl Origen {
    pub fn aplicacion() -> Result<Self, String> {
        carpeta_de_la_aplicacion().map(Self::Aplicacion)
    }

    pub fn carpeta(raiz: PathBuf) -> Self {
        Self::Carpeta(raiz)
    }

    pub fn ejemplo() -> Self {
        Self::Ejemplo(Mutex::new(None))
    }

    pub fn modo(&self) -> &'static str {
        match self {
            Self::Aplicacion(_) => "aplicacion",
            Self::Carpeta(_) => "carpeta",
            Self::Ejemplo(_) => "ejemplo",
        }
    }

    /// La carpeta de personalización cuyas reglas también ve la aplicación. La de la app se
    /// resuelve igual que en el escritorio; con `--datos`, la de esa carpeta. El ejemplo no usa.
    pub fn personalizacion(&self) -> Option<PathBuf> {
        match self {
            Self::Aplicacion(raiz) => crate::personalizacion::carpeta(raiz),
            Self::Carpeta(raiz) => crate::personalizacion::resolver(
                raiz,
                std::env::var(crate::personalizacion::VARIABLE_CARPETA).ok().as_deref(),
                std::env::var(crate::personalizacion::VARIABLE_APAGAR).ok().as_deref(),
            ),
            Self::Ejemplo(_) => None,
        }
    }

    /// Solo la carpeta de la aplicación es la que abre el replayer de escritorio.
    pub fn abre_en_escritorio(&self) -> bool {
        matches!(self, Self::Aplicacion(_))
    }

    pub fn biblioteca_activa(&self) -> Result<PathBuf, String> {
        match self {
            Self::Aplicacion(raiz) | Self::Carpeta(raiz) => {
                let perfil = perfil_activo(raiz)?;
                let ruta = carpeta_del_perfil(raiz, perfil.id).join(BIBLIOTECA);
                if ruta.is_file() {
                    Ok(ruta)
                } else {
                    Err(format!(
                        "El perfil «{}» todavía no tiene biblioteca en {}. Abre aiSuited e importa \
                         tus historiales terminados, o prueba el conector con «aisuited mcp --ejemplo».",
                        perfil.nombre,
                        raiz.display()
                    ))
                }
            }
            Self::Ejemplo(temporal) => {
                let mut temporal = temporal.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if temporal.is_none() {
                    *temporal = Some(Temporal::con_ejemplos()?);
                }
                Ok(temporal.as_ref().expect("biblioteca de ejemplo").0.join(BIBLIOTECA))
            }
        }
    }

    pub fn perfiles(&self) -> Result<Vec<Perfil>, String> {
        match self {
            Self::Aplicacion(raiz) | Self::Carpeta(raiz) => perfiles(raiz),
            Self::Ejemplo(_) => Ok(vec![Perfil { id: 0, nombre: "Ejemplo".into(), activo: true }]),
        }
    }
}

/// La misma carpeta que `app_data_dir()` de Tauri: datos del usuario + identificador.
pub fn carpeta_de_la_aplicacion() -> Result<PathBuf, String> {
    let identificador = identificador();
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.map(|b| b.join(identificador))
        .ok_or_else(|| "No se encontró la carpeta de datos del usuario.".to_owned())
}

static IDENTIFICADOR: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// El ejecutable fija aquí el identificador con el que se compiló (el de su contexto de Tauri):
/// aiSuited Lite (`tauri.lite.conf.json`) usa otro, y su conector debe leer su propia biblioteca.
pub fn fijar_identificador(identificador: &str) {
    let _ = IDENTIFICADOR.set(identificador.to_owned());
}

/// El identificador de la aplicación: el que fijó el ejecutable o, si no, el de su propia
/// configuración, para no desfasarse.
pub fn identificador() -> String {
    if let Some(fijado) = IDENTIFICADOR.get() {
        return fijado.clone();
    }
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).expect("tauri.conf.json");
    config["identifier"].as_str().expect("identificador").to_owned()
}

fn carpeta_del_perfil(raiz: &Path, id: i64) -> PathBuf {
    if id == 0 { raiz.to_owned() } else { raiz.join("jugadores").join(id.to_string()) }
}

fn registro(raiz: &Path) -> Result<Option<Connection>, String> {
    let ruta = raiz.join(PERFILES);
    if !ruta.is_file() {
        return Ok(None);
    }
    let db = Connection::open_with_flags(&ruta, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(|e| format!("No se pudieron leer los perfiles: {e}"))?;
    db.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
    Ok(Some(db))
}

fn perfil_activo(raiz: &Path) -> Result<Perfil, String> {
    let Some(db) = registro(raiz)? else {
        return Ok(Perfil { id: 0, nombre: "Principal".into(), activo: true });
    };
    db.query_row(
        "SELECT p.id,p.name FROM last_profile l JOIN profiles p ON p.id=l.id WHERE l.singleton=1",
        [],
        |r| Ok(Perfil { id: r.get(0)?, nombre: r.get(1)?, activo: true }),
    )
    .optional()
    .map_err(|e| format!("No se pudieron leer los perfiles: {e}"))
    .map(|p| p.unwrap_or(Perfil { id: 0, nombre: "Principal".into(), activo: true }))
}

fn perfiles(raiz: &Path) -> Result<Vec<Perfil>, String> {
    let activo = perfil_activo(raiz)?;
    let Some(db) = registro(raiz)? else {
        return Ok(vec![activo]);
    };
    let mut consulta = db
        .prepare("SELECT id,name FROM profiles ORDER BY id")
        .map_err(|e| e.to_string())?;
    let filas = consulta
        .query_map([], |r| {
            let id: i64 = r.get(0)?;
            Ok(Perfil { id, nombre: r.get(1)?, activo: id == activo.id })
        })
        .map_err(|e| e.to_string())?;
    filas.collect::<rusqlite::Result<_>>().map_err(|e| e.to_string())
}

/// Carpeta temporal privada que se borra al terminar el servidor.
pub struct Temporal(PathBuf);

impl Temporal {
    fn con_ejemplos() -> Result<Self, String> {
        let nombre = format!(
            "aisuited-mcp-ejemplo-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        );
        let carpeta = std::env::temp_dir().join(nombre);
        crear_privada(&carpeta).map_err(|e| format!("No se pudo crear la biblioteca de ejemplo: {e}"))?;
        let temporal = Self(carpeta);
        let mut archivos = Vec::new();
        for (nombre, contenido) in EJEMPLOS {
            let ruta = temporal.0.join(nombre);
            std::fs::write(&ruta, contenido).map_err(|e| e.to_string())?;
            archivos.push(ruta);
        }
        let mut library = Library::open_profile(&temporal.0).map_err(|e| e.to_string())?;
        let cuentas = library.import_paths(&archivos).map_err(|e| e.to_string())?;
        if cuentas.added == 0 {
            return Err("No se pudo preparar la biblioteca de ejemplo.".into());
        }
        Ok(temporal)
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn crear_privada(carpeta: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(carpeta)
}

#[cfg(not(unix))]
fn crear_privada(carpeta: &Path) -> std::io::Result<()> {
    std::fs::create_dir(carpeta)
}

/// Abre la aplicación de escritorio en una mano, como un proceso aparte que sigue
/// abierto aunque el agente termine.
pub fn lanzador_de_escritorio(exe: PathBuf) -> super::Lanzador {
    Box::new(move |id: &str, paso: u32| {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
                return Err("No hay un escritorio gráfico en esta sesión: abre aiSuited en tu computadora.".into());
            }
        }
        let mut orden = std::process::Command::new(&exe);
        orden
            .args(["--mano", id, "--paso", &paso.to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            orden.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            orden.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        }
        let mut hijo = orden.spawn().map_err(|e| format!("No se pudo abrir aiSuited: {e}"))?;
        // Se espera en segundo plano para no dejar un proceso zombi mientras dure el servidor.
        std::thread::spawn(move || {
            let _ = hijo.wait();
        });
        Ok(())
    })
}
