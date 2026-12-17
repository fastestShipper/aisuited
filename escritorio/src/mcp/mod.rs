//! Conector MCP oficial de aiSuited.
//!
//! `aisuited mcp` habla JSON-RPC 2.0 por stdio, una línea por mensaje, con agentes de
//! programación (Claude Code, Codex y otros clientes MCP). Solo lee la biblioteca local del
//! perfil activo y solo escribe filtros, frases, estadísticas propias, marcas y notas.
//!
//! El conector sirve para estudiar manos terminadas, nunca como ayuda en tiempo real.

mod datos;
mod equipo;
mod herramientas;
mod instalar;
mod reglas;
pub mod vocabulario;

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::Library;
pub use datos::{Origen, fijar_identificador};

/// Versiones del protocolo MCP que este servidor entiende, de la más nueva a la más antigua.
pub const PROTOCOLOS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const URI_FRASES: &str = "aisuited://skills/aisuited-vocabulario/SKILL.md";
const GUIA_FRASES: &str = include_str!("../../../skills/aisuited-vocabulario/SKILL.md");
const URI_ESCENARIOS: &str = "aisuited://skills/aisuited-escenarios/SKILL.md";
const GUIA_ESCENARIOS: &str = include_str!("../../../skills/aisuited-escenarios/SKILL.md");

const INSTRUCCIONES: &str = "aiSuited es un tracker personal para estudiar manos de poker \
terminadas. Este conector lee la biblioteca local del perfil activo. Empieza con `estado` y \
`catalogo`: ahí están las estadísticas, los campos de filtro y los códigos de acción. Los filtros \
usan el mismo formato que la aplicación y se combinan con `all`, `any` y `exclude`; dentro de esas \
listas puedes nombrar una regla guardada por su id. `listar_reglas` también muestra las reglas de \
la carpeta de personalización del jugador, que se cambian en su archivo. Solo se escriben frases, filtros, \
estadísticas propias, marcas y notas. Para enseñar frases, lee aisuited://skills/aisuited-vocabulario/SKILL.md. Para crear o compartir escenarios, lee el recurso \
aisuited://skills/aisuited-escenarios/SKILL.md o pide a `catalogo` la guía `escenarios`. Juego limpio: nunca uses aiSuited como ayuda en tiempo real.";

/// Abre la aplicación de escritorio en una mano y un paso del replayer.
pub type Lanzador = Box<dyn Fn(&str, u32) -> Result<(), String> + Send>;

pub struct Servidor {
    // La biblioteca se cierra antes que su origen: la carpeta de ejemplo se borra al final.
    abierta: Option<(PathBuf, Library)>,
    origen: Origen,
    lanzador: Option<Lanzador>,
    solo_lectura: bool,
}

impl Servidor {
    pub fn new(origen: Origen) -> Self {
        Self { origen, lanzador: None, solo_lectura: false, abierta: None }
    }

    pub fn con_lanzador(mut self, lanzador: Lanzador) -> Self {
        self.lanzador = Some(lanzador);
        self
    }

    pub fn solo_lectura(mut self, activo: bool) -> Self {
        self.solo_lectura = activo;
        self
    }

    /// Atiende mensajes hasta que se cierra la entrada.
    pub fn atender(&mut self, entrada: impl BufRead, salida: &mut impl Write) -> std::io::Result<()> {
        for linea in entrada.lines() {
            let linea = linea?;
            if linea.trim().is_empty() {
                continue;
            }
            if let Some(respuesta) = self.procesar_linea(&linea) {
                serde_json::to_writer(&mut *salida, &respuesta)?;
                salida.write_all(b"\n")?;
                salida.flush()?;
            }
        }
        Ok(())
    }

    /// Procesa una línea JSON-RPC. `None` cuando no corresponde responder (notificaciones).
    pub fn procesar_linea(&mut self, linea: &str) -> Option<Value> {
        match serde_json::from_str::<Value>(linea) {
            Err(_) => Some(error_rpc(Value::Null, -32700, "El mensaje no es JSON válido.")),
            Ok(Value::Array(lote)) if lote.is_empty() => {
                Some(error_rpc(Value::Null, -32600, "El lote está vacío."))
            }
            Ok(Value::Array(lote)) => {
                let respuestas: Vec<Value> =
                    lote.into_iter().filter_map(|m| self.procesar(m)).collect();
                (!respuestas.is_empty()).then_some(Value::Array(respuestas))
            }
            Ok(mensaje) => self.procesar(mensaje),
        }
    }

    fn procesar(&mut self, mensaje: Value) -> Option<Value> {
        let id = mensaje.get("id").cloned();
        let Some(metodo) = mensaje.get("method").and_then(Value::as_str) else {
            // Una respuesta del cliente no se contesta; cualquier otra cosa es inválida.
            let es_respuesta = mensaje.get("result").is_some() || mensaje.get("error").is_some();
            return match id {
                Some(id) if !es_respuesta => Some(error_rpc(id, -32600, "Solicitud inválida.")),
                None if !mensaje.is_object() => {
                    Some(error_rpc(Value::Null, -32600, "Solicitud inválida."))
                }
                _ => None,
            };
        };
        // Sin id es una notificación (initialized, cancelled…): no lleva respuesta.
        let id = id?;
        let params = mensaje.get("params").cloned().unwrap_or_else(|| json!({}));
        let resultado = match metodo {
            "initialize" => Ok(self.inicializar(&params)),
            "ping" => Ok(json!({})),
            "resources/list" => Ok(json!({"resources":[{
                "uri": URI_ESCENARIOS, "name":"aisuited-escenarios",
                "description":"Guía para crear, probar y compartir filtros de manos terminadas.",
                "mimeType":"text/markdown"
            },{
                "uri": URI_FRASES, "name":"aisuited-vocabulario",
                "description":"Probar, enseñar y compartir frases del perfil.",
                "mimeType":"text/markdown"
            }]})),
            "resources/templates/list" => Ok(json!({"resourceTemplates":[]})),
            "resources/read" => match params.get("uri").and_then(Value::as_str) {
                Some(URI_FRASES) => Ok(json!({"contents":[{
                    "uri":URI_FRASES, "mimeType":"text/markdown", "text":GUIA_FRASES
                }]})),
                Some(URI_ESCENARIOS) => Ok(json!({"contents":[{
                    "uri":URI_ESCENARIOS, "mimeType":"text/markdown", "text":GUIA_ESCENARIOS
                }]})),
                Some(_) => Err((-32002, "Recurso desconocido.".into())),
                None => Err((-32602, "Falta el identificador del recurso.".into())),
            },
            "tools/list" => Ok(json!({ "tools": herramientas::lista(self.solo_lectura) })),
            "tools/call" => self.llamar(&params),
            _ => Err((-32601, format!("Método no admitido: {metodo}"))),
        };
        Some(match resultado {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((codigo, texto)) => error_rpc(id, codigo, &texto),
        })
    }

    fn inicializar(&self, params: &Value) -> Value {
        let pedida = params.get("protocolVersion").and_then(Value::as_str);
        let version = pedida.filter(|v| PROTOCOLOS.contains(v)).unwrap_or(PROTOCOLOS[0]);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false }, "resources": {} },
            "serverInfo": {
                "name": "aisuited",
                "title": "aiSuited",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": INSTRUCCIONES,
        })
    }

    fn llamar(&mut self, params: &Value) -> Result<Value, (i64, String)> {
        let nombre = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or((-32602, "Falta el nombre de la herramienta.".to_owned()))?;
        let herramienta = herramientas::buscar(nombre, self.solo_lectura)
            .ok_or_else(|| (-32602, format!("Herramienta desconocida: {nombre}")))?;
        let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return Err((-32602, "Los argumentos deben ser un objeto JSON.".to_owned()));
        }
        Ok(match (herramienta.ejecutar)(self, &args) {
            Ok(valor) => json!({
                "content": [{ "type": "text", "text": valor.to_string() }],
                "isError": false,
            }),
            Err(texto) => json!({
                "content": [{ "type": "text", "text": texto }],
                "isError": true,
            }),
        })
    }

    /// La biblioteca del perfil activo. Se vuelve a resolver en cada llamada para seguir
    /// un cambio de perfil hecho en la aplicación.
    fn biblioteca(&mut self) -> Result<&Library, String> {
        let ruta = self.origen.biblioteca_activa()?;
        if self.abierta.as_ref().is_none_or(|(abierta, _)| abierta != &ruta) {
            let library = Library::open(&ruta)
                .map_err(|e| format!("No se pudo abrir la biblioteca: {e}"))?;
            self.abierta = Some((ruta, library));
        }
        Ok(&self.abierta.as_ref().expect("biblioteca abierta").1)
    }
}

fn error_rpc(id: Value, codigo: i64, texto: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": codigo, "message": texto } })
}

const AYUDA: &str = "\
aiSuited · conector MCP oficial

Uso:
  aisuited mcp                     Servidor MCP por stdio con la biblioteca del perfil activo.
  aisuited mcp --ejemplo           Servidor con una biblioteca temporal de manos de ejemplo.
  aisuited mcp --datos CARPETA     Servidor con otra carpeta de datos de aiSuited.
  aisuited mcp --solo-lectura      Sin herramientas de escritura.
  aisuited mcp instalar            Lo registra en Claude Code, Codex, Grok Build, Antigravity, opencode
                                   y Hermes, si están instalados.
  aisuited mcp desinstalar         Lo quita de esos mismos agentes, sin tocar lo demás.
  aisuited mcp config              Muestra la configuración, las características del equipo y la edición sugerida.

Juego limpio: el conector sirve para revisar manos propias terminadas.
";

/// Punto de entrada de `aisuited mcp …`. Devuelve el código de salida del proceso.
pub fn principal(args: &[std::ffi::OsString]) -> i32 {
    let args: Vec<String> = match args.iter().map(|a| a.clone().into_string()).collect() {
        Ok(args) => args,
        Err(_) => {
            eprintln!("aiSuited: los argumentos deben ser texto válido.");
            return 2;
        }
    };
    let ejecutable = programa_propio();
    match args.first().map(String::as_str) {
        Some("instalar") => {
            consola_de_windows();
            let Some(exe) = ejecutable else {
                eprintln!("aiSuited: no se pudo saber dónde está el programa.");
                return 1;
            };
            let solo_mostrar = args.iter().any(|a| a == "--solo-mostrar");
            instalar::instalar(&exe, solo_mostrar, &instalar::Entorno::del_sistema(), &mut instalar::ejecutar_comando)
        }
        Some("desinstalar") => {
            consola_de_windows();
            instalar::desinstalar(&instalar::Entorno::del_sistema(), &mut instalar::ejecutar_comando)
        }
        Some("config") => {
            consola_de_windows();
            let Some(exe) = ejecutable else {
                eprintln!("aiSuited: no se pudo saber dónde está el programa.");
                return 1;
            };
            println!("{}", equipo::resumen());
            print!("{}", instalar::configuraciones(&exe, &instalar::Entorno::del_sistema()));
            0
        }
        Some("ayuda" | "--ayuda" | "-h" | "--help") => {
            consola_de_windows();
            print!("{AYUDA}");
            0
        }
        _ => servir(&args, ejecutable.as_deref()),
    }
}

fn servir(args: &[String], ejecutable: Option<&Path>) -> i32 {
    let mut origen = None;
    let mut solo_lectura = false;
    let mut resto = args.iter();
    while let Some(arg) = resto.next() {
        match arg.as_str() {
            "--ejemplo" => origen = Some(Origen::ejemplo()),
            "--solo-lectura" => solo_lectura = true,
            "--datos" => match resto.next() {
                Some(carpeta) => origen = Some(Origen::carpeta(PathBuf::from(carpeta))),
                None => {
                    eprintln!("aiSuited: falta la carpeta después de --datos.");
                    return 2;
                }
            },
            otro => {
                eprintln!("aiSuited: opción desconocida «{otro}». Usa «aisuited mcp ayuda».");
                return 2;
            }
        }
    }
    let origen = match origen {
        Some(origen) => origen,
        None => match std::env::var_os("AISUITED_DATOS") {
            Some(carpeta) if !carpeta.is_empty() => Origen::carpeta(PathBuf::from(carpeta)),
            _ => match Origen::aplicacion() {
                Ok(origen) => origen,
                Err(error) => {
                    eprintln!("aiSuited: {error}");
                    return 1;
                }
            },
        },
    };
    let mut servidor = Servidor::new(origen)
        .solo_lectura(solo_lectura);
    if let Some(exe) = ejecutable {
        servidor = servidor.con_lanzador(datos::lanzador_de_escritorio(exe.to_owned()));
    }
    let entrada = std::io::stdin().lock();
    let mut salida = std::io::stdout().lock();
    match servidor.atender(entrada, &mut salida) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("aiSuited: se cortó la conexión MCP: {error}");
            1
        }
    }
}

/// La ruta del programa con la que se registra el conector y se abre la aplicación. Dentro de un
/// AppImage el programa corre desde un montaje temporal (`/tmp/.mount_…`) que desaparece al
/// cerrarlo: ahí se usa el archivo `.AppImage`, que el propio AppImage deja en `APPIMAGE`.
fn programa_propio() -> Option<PathBuf> {
    elegir_programa(std::env::var_os("APPIMAGE"), std::env::current_exe().ok())
}

fn elegir_programa(appimage: Option<std::ffi::OsString>, actual: Option<PathBuf>) -> Option<PathBuf> {
    appimage.map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file()).or(actual)
}

/// El ejecutable de Windows no abre consola: para las órdenes que escriben en pantalla se
/// une a la consola desde la que se llamó. El servidor no lo necesita, usa las tuberías.
#[cfg(windows)]
fn consola_de_windows() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn consola_de_windows() {}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod programa {
    use super::elegir_programa;
    use std::path::PathBuf;

    #[test]
    fn dentro_de_un_appimage_se_registra_el_archivo_appimage() {
        let carpeta = std::env::temp_dir().join(format!("aisuited-appimage-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let appimage = carpeta.join("aiSuited-linux-x86_64.AppImage");
        std::fs::write(&appimage, b"").unwrap();
        let montaje = PathBuf::from("/tmp/.mount_aiSuitXYZ/usr/bin/aisuited");
        assert_eq!(elegir_programa(Some(appimage.clone().into()), Some(montaje.clone())), Some(appimage));
        // Sin AppImage, o si la variable no apunta a un archivo, se usa el programa en curso.
        assert_eq!(elegir_programa(None, Some(montaje.clone())), Some(montaje.clone()));
        let falta = carpeta.join("no-existe.AppImage");
        assert_eq!(elegir_programa(Some(falta.into()), Some(montaje.clone())), Some(montaje.clone()));
        assert_eq!(elegir_programa(Some("relativo.AppImage".into()), Some(montaje.clone())), Some(montaje));
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
