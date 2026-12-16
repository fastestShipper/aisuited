//! `aisuited mcp instalar`, `desinstalar` y `config`: registra (o quita) el conector en los
//! agentes que haya en la computadora, con la ruta absoluta de este mismo programa.
//!
//! Claude Code, Codex, Grok Build, Antigravity y opencode tienen una orden propia que no pregunta
//! nada: se usa esa para un registro nuevo. Un registro ya existente se actualiza por archivo,
//! conservando sus campos personalizados. Hermes se configura por archivo. Grok Build, Antigravity
//! y opencode también lo usan si la orden falla o no está en el PATH y existe su carpeta.
//! Cada edición directa de un archivo existente deja un respaldo al lado
//! (`<archivo>.aisuited-<fecha>.bak`).
//!
//! Rutas según la documentación oficial de cada agente (ver el FIN de la entrega):
//! - Claude Code: `~/.claude.json`, o `$CLAUDE_CONFIG_DIR/.claude.json`, objeto `mcpServers`.
//! - Codex: `~/.codex/config.toml`, o `$CODEX_HOME/config.toml`, tabla `[mcp_servers.<nombre>]`.
//! - Grok Build: `~/.grok/config.toml`, tabla `[mcp_servers.<nombre>]`.
//! - Antigravity: `~/.gemini/config/mcp_config.json`, objeto `mcpServers`.
//! - opencode: `~/.config/opencode/opencode.json` (o `$XDG_CONFIG_HOME/opencode`, también en
//!   Windows), objeto `mcp.servers` con `"type": "local"` y `command` como lista.
//! - Hermes: `config.yaml` en `HERMES_HOME`, o en `~/.hermes` (`%LOCALAPPDATA%\hermes` en
//!   Windows), bloque `mcp_servers`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod json;

/// El nombre con el que se registra el conector: aiSuited Lite usa otro, para poder tener las
/// dos ediciones registradas a la vez.
pub fn nombre() -> &'static str {
    if super::datos::identificador() == "app.aisuited.lite" { "aisuited-lite" } else { "aisuited" }
}

/// Ejecuta un programa y devuelve si terminó bien y lo que escribió.
pub type Ejecutor<'a> = &'a mut dyn FnMut(&str, &[String]) -> std::io::Result<(bool, String)>;

/// Lo que se necesita saber de la computadora. Las pruebas lo arman a mano para no depender de
/// la máquina ni tocar sus archivos.
#[derive(Clone, Debug, Default)]
pub struct Entorno {
    pub windows: bool,
    pub home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub hermes_home: Option<PathBuf>,
    pub local_appdata: Option<PathBuf>,
    pub claude_config_dir: Option<PathBuf>,
    pub codex_home: Option<PathBuf>,
    pub path: Vec<PathBuf>,
    /// Fecha y hora para el nombre de los respaldos.
    pub marca: String,
}

impl Entorno {
    pub fn del_sistema() -> Self {
        let ruta = |clave: &str| std::env::var_os(clave).filter(|v| !v.is_empty()).map(PathBuf::from);
        let windows = cfg!(windows);
        Entorno {
            windows,
            home: if windows { ruta("USERPROFILE") } else { ruta("HOME") },
            xdg_config_home: ruta("XDG_CONFIG_HOME").filter(|p| p.is_absolute()),
            hermes_home: ruta("HERMES_HOME"),
            local_appdata: ruta("LOCALAPPDATA"),
            claude_config_dir: ruta("CLAUDE_CONFIG_DIR"),
            codex_home: ruta("CODEX_HOME"),
            path: std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default(),
            marca: chrono::Local::now().format("%Y%m%d-%H%M%S").to_string(),
        }
    }

    fn en_home(&self, partes: &[&str]) -> Option<PathBuf> {
        let mut ruta = self.home.clone()?;
        ruta.extend(partes);
        Some(ruta)
    }

    /// Si el programa está en alguna carpeta del PATH.
    fn en_path(&self, programa: &str) -> bool {
        let nombres: Vec<String> = if self.windows {
            EXTENSIONES_WINDOWS.iter().map(|ext| format!("{programa}.{ext}")).collect()
        } else {
            vec![programa.to_owned()]
        };
        self.path.iter().any(|carpeta| nombres.iter().any(|n| carpeta.join(n).is_file()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Formato {
    /// `{"mcpServers": {"<nombre>": {"command": …, "args": ["mcp"]}}}`
    McpServers,
    /// Claude Code usa el mismo objeto con transporte `stdio`.
    Claude,
    /// `{"mcp": {"servers": {"<nombre>": {"type": "local", "command": [ …, "mcp"]}}}}`
    Opencode,
    /// `[mcp_servers.<nombre>]` con `command` y `args`.
    Toml,
    /// `mcp_servers:` → `<nombre>:` con `command` y `args`.
    Yaml,
}

/// Dónde está el archivo de configuración del agente en esta computadora.
type RutaArchivo = fn(&Entorno) -> Option<PathBuf>;

struct Agente {
    nombre: &'static str,
    programa: &'static str,
    /// Orden para registrar: (nombre del servidor, programa) → argumentos.
    agregar: Option<fn(&str, &str) -> Vec<String>>,
    /// Orden para quitar: nombre del servidor → argumentos.
    quitar: Option<fn(&str) -> Vec<String>>,
    archivo: (RutaArchivo, Formato),
    crear_por_archivo: bool,
    /// Qué hacer después para usarlo.
    despues: &'static str,
}

fn args(partes: &[&str]) -> Vec<String> {
    partes.iter().map(|p| (*p).to_owned()).collect()
}

const EXTENSIONES_WINDOWS: &[&str] = &["exe", "cmd", "bat"];

const REINICIA: &str = "Reinicia la sesión del agente para usarlo.";

const AGENTES: &[Agente] = &[
    Agente {
        nombre: "Claude Code",
        programa: "claude",
        agregar: Some(|n, exe| args(&["mcp", "add", "--scope", "user", n, "--", exe, "mcp"])),
        quitar: Some(|n| args(&["mcp", "remove", "--scope", "user", n])),
        archivo: (ruta_claude, Formato::Claude),
        crear_por_archivo: false,
        despues: REINICIA,
    },
    Agente {
        nombre: "Codex",
        programa: "codex",
        agregar: Some(|n, exe| args(&["mcp", "add", n, "--", exe, "mcp"])),
        quitar: Some(|n| args(&["mcp", "remove", n])),
        archivo: (ruta_codex, Formato::Toml),
        crear_por_archivo: false,
        despues: REINICIA,
    },
    Agente {
        nombre: "Grok Build",
        programa: "grok",
        agregar: Some(|n, exe| args(&["mcp", "add", n, "--", exe, "mcp"])),
        quitar: Some(|n| args(&["mcp", "remove", n])),
        archivo: (|e| e.en_home(&[".grok", "config.toml"]), Formato::Toml),
        crear_por_archivo: true,
        despues: "Reinicia la sesión del agente; «grok mcp doctor» lo comprueba.",
    },
    Agente {
        nombre: "Antigravity",
        programa: "agy",
        agregar: Some(|n, exe| args(&["mcp", "add", n, "--", exe, "mcp"])),
        quitar: Some(|n| args(&["mcp", "remove", n])),
        archivo: (|e| e.en_home(&[".gemini", "config", "mcp_config.json"]), Formato::McpServers),
        crear_por_archivo: true,
        despues: REINICIA,
    },
    Agente {
        nombre: "opencode",
        programa: "opencode",
        agregar: Some(|n, exe| args(&["mcp", "add", n, "--global", "--", exe, "mcp"])),
        // opencode no tiene orden para quitar: se quita del archivo.
        quitar: None,
        archivo: (ruta_opencode, Formato::Opencode),
        crear_por_archivo: true,
        despues: REINICIA,
    },
    Agente {
        nombre: "Hermes",
        programa: "hermes",
        // «hermes mcp add» pregunta qué herramientas activar: se edita el archivo.
        agregar: None,
        quitar: None,
        archivo: (ruta_hermes, Formato::Yaml),
        crear_por_archivo: true,
        despues: "Abre una sesión nueva o usa «/reload mcp».",
    },
];

fn ruta_claude(e: &Entorno) -> Option<PathBuf> {
    match &e.claude_config_dir {
        Some(carpeta) => Some(carpeta.join(".claude.json")),
        None => e.en_home(&[".claude.json"]),
    }
}

fn ruta_codex(e: &Entorno) -> Option<PathBuf> {
    match &e.codex_home {
        Some(carpeta) => Some(carpeta.join("config.toml")),
        None => e.en_home(&[".codex", "config.toml"]),
    }
}

/// `opencode.json` de la configuración global (`$XDG_CONFIG_HOME/opencode` o `~/.config/opencode`,
/// también en Windows). Si solo existe `opencode.jsonc`, ese.
fn ruta_opencode(e: &Entorno) -> Option<PathBuf> {
    let carpeta = match &e.xdg_config_home {
        Some(xdg) => xdg.join("opencode"),
        None => e.en_home(&[".config", "opencode"])?,
    };
    let json = carpeta.join("opencode.json");
    let jsonc = carpeta.join("opencode.jsonc");
    Some(if !json.exists() && jsonc.exists() { jsonc } else { json })
}

/// Si coexisten las dos extensiones de opencode, su configuración puede estar en cualquiera.
fn segundo_archivo(formato: Formato, principal: Option<&Path>) -> Option<PathBuf> {
    let ruta = principal?;
    (formato == Formato::Opencode && ruta.extension().is_some_and(|ext| ext == "json"))
        .then(|| ruta.with_extension("jsonc"))
}

/// `config.yaml` de Hermes: `HERMES_HOME` si está; si no, `~/.hermes` (`%LOCALAPPDATA%\hermes` en
/// Windows), como `hermes_constants.py` de Hermes.
fn ruta_hermes(e: &Entorno) -> Option<PathBuf> {
    let carpeta = match &e.hermes_home {
        Some(h) => match (h.strip_prefix("~"), &e.home) {
            (Ok(resto), Some(home)) => home.join(resto),
            _ => h.clone(),
        },
        None if e.windows => match &e.local_appdata {
            Some(local) => local.join("hermes"),
            None => e.en_home(&["AppData", "Local", "hermes"])?,
        },
        None => e.en_home(&[".hermes"])?,
    };
    Some(carpeta.join("config.yaml"))
}

/// Ejecuta una orden sin entrada y con un tiempo máximo: una orden que se queda esperando no
/// debe colgar el instalador.
pub fn ejecutar_comando(programa: &str, args: &[String]) -> std::io::Result<(bool, String)> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut hijo = Command::new(programa)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let leer = |flujo: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut texto = Vec::new();
            if let Some(mut flujo) = flujo {
                let _ = flujo.read_to_end(&mut texto);
            }
            texto
        })
    };
    let salida = leer(hijo.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let errores = leer(hijo.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let limite = Instant::now() + Duration::from_secs(60);
    let estado = loop {
        if let Some(estado) = hijo.try_wait()? {
            break Some(estado);
        }
        if Instant::now() > limite {
            let _ = hijo.kill();
            let _ = hijo.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut texto = String::from_utf8_lossy(&salida.join().unwrap_or_default()).into_owned();
    texto.push_str(&String::from_utf8_lossy(&errores.join().unwrap_or_default()));
    match estado {
        Some(estado) => Ok((estado.success(), texto)),
        None => Ok((false, format!("no terminó en 60 segundos {texto}").trim().to_owned())),
    }
}

/// Corre la orden de un agente: `None` si el programa no está en el PATH.
fn correr(programa: &str, args: &[String], windows: bool, ejecutar: &mut Ejecutor) -> Option<std::io::Result<(bool, String)>> {
    let candidatos: Vec<String> = if windows {
        EXTENSIONES_WINDOWS.iter().map(|ext| format!("{programa}.{ext}")).collect()
    } else {
        vec![programa.to_owned()]
    };
    for candidato in &candidatos {
        match ejecutar(candidato, args) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            otro => return Some(otro),
        }
    }
    None
}

fn ya_existe(texto: &str) -> bool {
    let t = texto.to_lowercase();
    t.contains("already exists") || t.contains("already configured")
}

fn no_existe(texto: &str) -> bool {
    let t = texto.to_lowercase();
    t.contains("no mcp server") || t.contains("not found") || t.contains("does not exist") || t.contains("no such")
}

fn citar(texto: &str) -> String {
    if texto.contains([' ', '\t', '"', '\'']) { format!("\"{texto}\"") } else { texto.to_owned() }
}

fn orden_texto(programa: &str, args: &[String]) -> String {
    let args: Vec<String> = args.iter().map(|a| citar(a)).collect();
    format!("{programa} {}", args.join(" "))
}

// ------------------------------------------------------------------ bloques de configuración

fn valor_servidor(formato: Formato, exe: &str) -> serde_json::Value {
    match formato {
        Formato::Claude => serde_json::json!({ "type": "stdio", "command": exe, "args": ["mcp"] }),
        Formato::Opencode => serde_json::json!({ "type": "local", "command": [exe, "mcp"] }),
        _ => serde_json::json!({ "command": exe, "args": ["mcp"] }),
    }
}

/// El bloque que se pega a mano en el archivo del agente.
fn bloque(formato: Formato, nombre: &str, exe: &str) -> String {
    match formato {
        Formato::Claude | Formato::McpServers | Formato::Opencode => {
            let claves: &[&str] = if formato == Formato::Opencode { &["mcp", "servers"] } else { &["mcpServers"] };
            json::servidor("", formato == Formato::Opencode, claves, nombre, Some(&valor_servidor(formato, exe))).expect("JSON")
        }
        Formato::Toml => toml_servidor("", nombre, Some(exe)).expect("TOML"),
        Formato::Yaml => yaml_servidor("", nombre, Some(exe)).expect("YAML"),
    }
}

fn mostrar_ruta(ruta: &Path, e: &Entorno) -> String {
    match e.home.as_deref().and_then(|home| ruta.strip_prefix(home).ok()) {
        Some(resto) if !e.windows => format!("~/{}", resto.display()),
        Some(resto) => format!("%USERPROFILE%\\{}", resto.display().to_string().replace('/', "\\")),
        None => ruta.display().to_string(),
    }
}

fn sangrar(texto: &str) -> String {
    texto.lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")
}

/// La configuración de los seis agentes y la genérica para cualquier otro cliente MCP.
pub fn configuraciones(exe: &Path, e: &Entorno) -> String {
    configuraciones_con(nombre(), exe, e)
}

fn configuraciones_con(nombre: &str, exe: &Path, e: &Entorno) -> String {
    let exe = exe.display().to_string();
    let mut texto = String::new();
    for agente in AGENTES {
        texto.push_str(agente.nombre);
        texto.push_str(":\n");
        if let Some(agregar) = agente.agregar {
            texto.push_str(&format!("  {}\n", orden_texto(agente.programa, &agregar(nombre, &exe))));
        }
        let (ruta, formato) = agente.archivo;
        let donde = ruta(e).map(|r| mostrar_ruta(&r, e)).unwrap_or_else(|| "su archivo de configuración".into());
        let antes = if agente.agregar.is_some() { "O a mano, en" } else { "En" };
        texto.push_str(&format!("  {antes} {donde}:\n{}\n", sangrar(&bloque(formato, nombre, &exe))));
        texto.push('\n');
    }
    texto.push_str("Otros clientes MCP (Claude Desktop, Cursor, VS Code…):\n");
    texto.push_str(&bloque(Formato::McpServers, nombre, &exe));
    texto
}

// ------------------------------------------------------------------ instalar y desinstalar

pub fn instalar(exe: &Path, solo_mostrar: bool, e: &Entorno, ejecutar: Ejecutor) -> i32 {
    instalar_con(nombre(), exe, solo_mostrar, e, ejecutar)
}

pub fn desinstalar(e: &Entorno, ejecutar: Ejecutor) -> i32 {
    desinstalar_con(nombre(), e, ejecutar)
}

fn instalar_con(nombre: &str, exe: &Path, solo_mostrar: bool, e: &Entorno, mut ejecutar: Ejecutor) -> i32 {
    let ruta = exe.display().to_string();
    println!("aiSuited · conector MCP\nPrograma: {ruta}\n");
    if solo_mostrar {
        print!("{}", configuraciones_con(nombre, exe, e));
        return 0;
    }
    let mut codigo = 0;
    for agente in AGENTES {
        let (linea, error) = instalar_en(agente, nombre, &ruta, e, &mut ejecutar);
        println!("{}: {linea}", agente.nombre);
        if error {
            codigo = 1;
        }
    }
    println!("\nPara otros clientes, usa «{nombre} mcp config». Para quitarlo de todos: «{nombre} mcp desinstalar».");
    codigo
}

fn instalar_en(agente: &Agente, nombre: &str, exe: &str, e: &Entorno, ejecutar: &mut Ejecutor) -> (String, bool) {
    let (ruta, formato) = agente.archivo;
    let archivo = ruta(e);
    // Las órdenes add pueden reemplazar la entrada completa. Si ya está escrita en la
    // configuración del usuario, actualiza ahí solo los campos propios del conector.
    let alterno = segundo_archivo(formato, archivo.as_deref());
    let mut registrados = Vec::new();
    for ruta in archivo.iter().chain(&alterno) {
        match registro_en(ruta, formato, nombre) {
            Ok(true) => registrados.push(ruta),
            Ok(false) => {}
            Err(motivo) => return error_de_archivo(formato, nombre, exe, ruta, e, "", &motivo),
        }
    }
    if !registrados.is_empty() {
        return sumar_resultados(registrados.into_iter().map(|ruta| {
            instalar_por_archivo(agente, nombre, exe, e, ruta, formato, "")
        }));
    }
    let mut fallo = None;
    if let Some(agregar) = agente.agregar {
        let args = agregar(nombre, exe);
        let orden = orden_texto(agente.programa, &args);
        match correr(agente.programa, &args, e.windows, ejecutar) {
            None => {}
            Some(Ok((true, _))) => return (format!("listo. {}", agente.despues), false),
            Some(Ok((false, texto))) if ya_existe(&texto) => return ("ya estaba instalado.".into(), false),
            Some(resultado) => {
                let motivo = match resultado {
                    Ok((_, texto)) => texto.trim().to_owned(),
                    Err(error) => error.to_string(),
                };
                if !agente.crear_por_archivo || archivo.is_none() {
                    return (format!("no se pudo registrar ({motivo}). Prueba a mano: {orden}"), true);
                }
                fallo = Some(motivo);
            }
        }
    }
    let Some(ruta) = archivo.filter(|_| agente.crear_por_archivo) else {
        if agente.crear_por_archivo && (fallo.is_some() || e.en_path(agente.programa)) {
            return (format!("no se encontró su carpeta de configuración. Agrega esto a mano:\n{}",
                sangrar(&bloque(formato, nombre, exe))), true);
        }
        return (format!("no está instalado. Cuando lo instales, vuelve a ejecutar «{nombre} mcp instalar»."), false);
    };
    let instalado = fallo.is_some() || ruta.parent().is_some_and(Path::is_dir) || e.en_path(agente.programa);
    if !instalado {
        let como = match agente.agregar {
            Some(a) => orden_texto(agente.programa, &a(nombre, exe)),
            None => format!("«{nombre} mcp instalar» otra vez"),
        };
        return (format!("no está instalado. Cuando lo instales: {como}"), false);
    }
    let previo = fallo.map(|m| format!("su orden falló ({m}); ")).unwrap_or_default();
    instalar_por_archivo(agente, nombre, exe, e, &ruta, formato, &previo)
}

fn instalar_por_archivo(
    agente: &Agente, nombre: &str, exe: &str, e: &Entorno, ruta: &Path, formato: Formato, previo: &str,
) -> (String, bool) {
    let donde = mostrar_ruta(ruta, e);
    match editar(ruta, formato, nombre, Some(exe), &e.marca) {
        Ok(Cambio::Igual) => (format!("{previo}ya estaba en {donde}."), false),
        Ok(Cambio::Escrito(respaldo)) => {
            let respaldo = respaldo.map(|r| format!(" Respaldo: {}.", mostrar_ruta(&r, e))).unwrap_or_default();
            (format!("{previo}listo en {donde}.{respaldo} {}", agente.despues), false)
        }
        Err(motivo) => error_de_archivo(formato, nombre, exe, ruta, e, previo, &motivo),
    }
}

fn sumar_resultados(resultados: impl Iterator<Item = (String, bool)>) -> (String, bool) {
    let mut mensajes = Vec::new();
    let mut hubo_error = false;
    for (mensaje, error) in resultados {
        mensajes.push(mensaje);
        hubo_error |= error;
    }
    (mensajes.join(" "), hubo_error)
}

fn error_de_archivo(
    formato: Formato, nombre: &str, exe: &str, ruta: &Path, e: &Entorno, previo: &str, motivo: &str,
) -> (String, bool) {
    let donde = mostrar_ruta(ruta, e);
    let bloque = sangrar(&bloque(formato, nombre, exe));
    (format!("{previo}no se pudo editar {donde} ({motivo}). Ajusta los campos del conector a mano:\n{bloque}"), true)
}

fn desinstalar_con(nombre: &str, e: &Entorno, mut ejecutar: Ejecutor) -> i32 {
    println!("aiSuited · conector MCP: quitar «{nombre}» de los agentes\n");
    let mut codigo = 0;
    for agente in AGENTES {
        let (linea, error) = desinstalar_en(agente, nombre, e, &mut ejecutar);
        println!("{}: {linea}", agente.nombre);
        if error {
            codigo = 1;
        }
    }
    println!("\nNo se borró nada más: tu biblioteca y los demás servidores siguen igual.");
    codigo
}

fn desinstalar_en(agente: &Agente, nombre: &str, e: &Entorno, ejecutar: &mut Ejecutor) -> (String, bool) {
    let (ruta, formato) = agente.archivo;
    let archivo = ruta(e);
    let mut fallo = None;
    if let Some(quitar) = agente.quitar {
        let args = quitar(nombre);
        match correr(agente.programa, &args, e.windows, ejecutar) {
            None => {}
            Some(Ok((_, texto))) if no_existe(&texto) => {
                if !archivo.as_deref().is_some_and(Path::is_file) {
                    return ("no estaba registrado.".into(), false);
                }
            }
            Some(Ok((true, _))) => return ("quitado.".into(), false),
            Some(resultado) => {
                let motivo = match resultado {
                    Ok((_, texto)) => texto.trim().to_owned(),
                    Err(error) => error.to_string(),
                };
                if !archivo.as_deref().is_some_and(Path::is_file) {
                    return (format!("no se pudo quitar ({motivo}). Prueba a mano: {}", orden_texto(agente.programa, &args)), true);
                }
                fallo = Some(motivo);
            }
        }
    }
    let alterno = segundo_archivo(formato, archivo.as_deref());
    let mut archivos = archivo.iter().chain(&alterno).filter(|ruta| ruta.is_file()).peekable();
    if archivos.peek().is_none() {
        let carpeta = archivo.as_deref().and_then(Path::parent).is_some_and(Path::is_dir);
        let instalado = fallo.is_some() || (agente.crear_por_archivo && carpeta) || e.en_path(agente.programa);
        let mensaje = if instalado { "no estaba registrado." } else { "no está instalado." };
        return (mensaje.into(), false);
    }
    sumar_resultados(archivos.map(|ruta| desinstalar_por_archivo(nombre, e, ruta, formato)))
}

fn desinstalar_por_archivo(nombre: &str, e: &Entorno, ruta: &Path, formato: Formato) -> (String, bool) {
    let donde = mostrar_ruta(ruta, e);
    match editar(ruta, formato, nombre, None, &e.marca) {
        Ok(Cambio::Igual) => ("no estaba registrado.".into(), false),
        Ok(Cambio::Escrito(respaldo)) => {
            let respaldo = respaldo.map(|r| format!(" Respaldo: {}.", mostrar_ruta(&r, e))).unwrap_or_default();
            (format!("quitado de {donde}.{respaldo}"), false)
        }
        Err(motivo) => (format!("no se pudo editar {donde} ({motivo}). Quita a mano la entrada «{nombre}»."), true),
    }
}

// ------------------------------------------------------------------ edición de archivos

#[derive(Debug, PartialEq)]
enum Cambio {
    Igual,
    /// Se escribió el archivo; trae la ruta del respaldo si ya existía.
    Escrito(Option<PathBuf>),
}

fn texto_editado(texto: &str, formato: Formato, nombre: &str, exe: Option<&str>) -> Result<String, String> {
    match formato {
        Formato::Claude | Formato::McpServers => {
            let valores = exe.map(|x| valor_servidor(formato, x));
            json::servidor(texto, false, &["mcpServers"], nombre, valores.as_ref())
        }
        Formato::Opencode => {
            let valores = exe.map(|x| valor_servidor(formato, x));
            json::servidor(texto, true, &claves_opencode(texto), nombre, valores.as_ref())
        }
        Formato::Toml => toml_servidor(texto, nombre, exe),
        Formato::Yaml => yaml_servidor(texto, nombre, exe),
    }
}

fn leer_archivo(ruta: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(ruta) {
        Ok(texto) => Ok(Some(texto)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn registro_en(ruta: &Path, formato: Formato, nombre: &str) -> Result<bool, String> {
    let Some(texto) = leer_archivo(ruta).map_err(|e| e.to_string())? else { return Ok(false) };
    Ok(texto_editado(&texto, formato, nombre, None)? != texto)
}

/// Agrega (`exe`) o quita (`None`) la entrada `nombre` del archivo, con respaldo si ya existía.
fn editar(ruta: &Path, formato: Formato, nombre: &str, exe: Option<&str>, marca: &str) -> Result<Cambio, String> {
    let original = leer_archivo(ruta).map_err(|e| e.to_string())?;
    let texto = original.as_deref().unwrap_or_default();
    let nuevo = texto_editado(texto, formato, nombre, exe)?;
    if nuevo == texto {
        return Ok(Cambio::Igual);
    }
    let carpeta = ruta.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    let respaldo = if let Some(texto) = &original {
        Some(respaldar(ruta, carpeta, marca, texto).map_err(|e| format!("no se pudo respaldar: {e}"))?)
    } else {
        None
    };
    // Se prepara junto al original con permisos privados y se reemplaza en una sola operación.
    let mut temporal = tempfile::NamedTempFile::new_in(carpeta).map_err(|e| e.to_string())?;
    temporal.write_all(nuevo.as_bytes()).map_err(|e| e.to_string())?;
    if leer_archivo(ruta).map_err(|e| e.to_string())? != original {
        return Err("otra aplicación modificó el archivo; vuelve a intentarlo".into());
    }
    if original.is_some() {
        temporal.persist(ruta)
    } else {
        temporal.persist_noclobber(ruta)
    }.map_err(|e| e.error.to_string())?;
    Ok(Cambio::Escrito(respaldo))
}

fn respaldar(ruta: &Path, carpeta: &Path, marca: &str, texto: &str) -> std::io::Result<PathBuf> {
    let mut temporal = tempfile::NamedTempFile::new_in(carpeta)?;
    temporal.write_all(texto.as_bytes())?;
    let mut numero = 1;
    loop {
        let sufijo = if numero == 1 { String::new() } else { format!("-{numero}") };
        let mut respaldo = ruta.as_os_str().to_os_string();
        respaldo.push(format!(".aisuited-{marca}{sufijo}.bak"));
        match temporal.persist_noclobber(&respaldo) {
            Ok(_) => return Ok(respaldo.into()),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                temporal = e.file;
                numero += 1;
            }
            Err(e) => return Err(e.error),
        }
    }
}

/// opencode v2 guarda los servidores en `mcp.servers`. Un archivo de la versión anterior, con los
/// servidores directo bajo `mcp`, sigue con su forma.
fn claves_opencode(texto: &str) -> Vec<&'static str> {
    let valor = json::Documento::leer(texto, true).ok().and_then(|doc| doc.valor().ok()).unwrap_or_default();
    let mcp = &valor["mcp"];
    let directo = mcp.get("servers").is_none()
        && mcp.as_object().is_some_and(|m| m.values().any(|v| v.get("type").is_some()));
    if directo { vec!["mcp"] } else { vec!["mcp", "servers"] }
}

/// La sangría del archivo (la de la primera línea sangrada); dos espacios si no hay.
fn sangria_json(texto: &str) -> String {
    texto
        .lines()
        .skip(1)
        .find_map(|l| {
            let s: String = l.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            (!s.is_empty()).then_some(s)
        })
        .unwrap_or_else(|| "  ".into())
}

/// Texto de `to_string_pretty` (dos espacios) llevado a la profundidad y la sangría del archivo.
fn sangrar_json(texto: &str, prof: usize, unidad: &str) -> String {
    texto
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let propios = l.len() - l.trim_start_matches(' ').len();
            let nivel = propios / 2;
            if i == 0 { l.to_owned() } else { format!("{}{}", unidad.repeat(prof + nivel), l.trim_start_matches(' ')) }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `[mcp_servers.<nombre>]` en un TOML, conservando comentarios y formato del resto.
fn toml_servidor(texto: &str, nombre: &str, exe: Option<&str>) -> Result<String, String> {
    use toml_edit::{Array, DocumentMut, Item, Table, value};
    let mut doc: DocumentMut = texto.parse().map_err(|_| "no es TOML válido")?;
    match exe {
        Some(exe) => {
            let servidores = doc.entry("mcp_servers").or_insert_with(|| {
                let mut tabla = Table::new();
                tabla.set_implicit(true);
                Item::Table(tabla)
            });
            let servidores = servidores.as_table_like_mut().ok_or("«mcp_servers» no es una tabla")?;
            if servidores.get(nombre).is_none() {
                servidores.insert(nombre, Item::Table(Table::new()));
            }
            let propio = servidores.get_mut(nombre).and_then(Item::as_table_like_mut)
                .ok_or("el registro del conector no es una tabla")?;
            for (clave, mut nuevo) in [("command", value(exe)), ("args", value(Array::from_iter(["mcp"])))] {
                if let Some(actual) = propio.get(clave).and_then(Item::as_value) {
                    // Al mover el ejecutable, el perfil y los permisos siguen siendo del usuario.
                    if clave == "args" || actual.as_str() == Some(exe) {
                        continue;
                    }
                    if let Some(nuevo) = nuevo.as_value_mut() {
                        *nuevo.decor_mut() = actual.decor().clone();
                    }
                }
                propio.insert(clave, nuevo);
            }
        }
        None => {
            let Some(servidores) = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut) else {
                return Ok(texto.to_owned());
            };
            if servidores.remove(nombre).is_none() {
                return Ok(texto.to_owned());
            }
            let vacia = servidores.is_empty();
            let implicita = doc.get("mcp_servers").and_then(Item::as_table).is_some_and(Table::is_implicit);
            if vacia && implicita {
                doc.remove("mcp_servers");
            }
        }
    }
    Ok(doc.to_string())
}

/// `mcp_servers:` → `<nombre>:` en un YAML. Se edita por líneas, sin tocar las demás; si la forma
/// no es la de siempre (bloque con sangría de espacios), no se toca y se pide hacerlo a mano.
fn yaml_servidor(texto: &str, nombre: &str, exe: Option<&str>) -> Result<String, String> {
    let fin = if texto.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lineas: Vec<String> = texto.lines().map(str::to_owned).collect();
    let termina = texto.is_empty() || texto.ends_with('\n');
    let sangria = |l: &str| l.len() - l.trim_start_matches(' ').len();
    let vacia = |l: &str| l.trim().is_empty() || l.trim_start().starts_with('#');
    if lineas.iter().any(|l| l.starts_with(' ') && l.trim_start().starts_with('\t') || l.starts_with('\t')) {
        return Err("usa tabulaciones".into());
    }
    if lineas.iter().any(|l| l.trim_end() == "---" || l.trim_end() == "...") && lineas.iter().filter(|l| l.trim_end() == "---").count() > 1 {
        return Err("tiene varios documentos".into());
    }
    let raiz = |l: &str| !l.starts_with([' ', '#']) && !l.trim().is_empty();
    let claves: Vec<usize> = lineas
        .iter()
        .enumerate()
        .filter(|(_, l)| raiz(l) && ["mcp_servers:", "\"mcp_servers\"", "'mcp_servers'"].iter().any(|k| l.starts_with(k)))
        .map(|(i, _)| i)
        .collect();
    if claves.len() > 1 || claves.first().is_some_and(|&i| !lineas[i].starts_with("mcp_servers:")) {
        return Err("«mcp_servers» tiene una forma que no sé editar".into());
    }
    let entrada = |ind: &str, exe: &str| {
        let mas = " ".repeat(ind.len().max(2));
        vec![
            format!("{ind}{nombre}:"),
            format!("{ind}{mas}command: {}", serde_json::to_string(exe).expect("JSON")),
            format!("{ind}{mas}args: [\"mcp\"]"),
        ]
    };
    let Some(&clave) = claves.first() else {
        let Some(exe) = exe else { return Ok(texto.to_owned()) };
        let mut nuevo = texto.to_owned();
        if !termina {
            nuevo.push_str(fin);
        }
        nuevo.push_str("mcp_servers:");
        nuevo.push_str(fin);
        for l in entrada("  ", exe) {
            nuevo.push_str(&l);
            nuevo.push_str(fin);
        }
        return Ok(nuevo);
    };
    // Lo que sigue a «mcp_servers:» en su línea: nada, un comentario, «{}», «null» o «~».
    let resto = lineas[clave]["mcp_servers:".len()..].trim();
    let resto = resto.split(" #").next().unwrap_or("").trim();
    let en_linea = !resto.is_empty() && !resto.starts_with('#');
    if en_linea && !["{}", "null", "~"].contains(&resto) {
        return Err("«mcp_servers» está escrito en una sola línea".into());
    }
    let hasta = (clave + 1..lineas.len()).find(|&i| raiz(&lineas[i])).unwrap_or(lineas.len());
    let hijos: Vec<usize> = (clave + 1..hasta).filter(|&i| !vacia(&lineas[i])).collect();
    if en_linea && !hijos.is_empty() {
        return Err("«mcp_servers» tiene una forma que no sé editar".into());
    }
    let ind = hijos.first().map(|&i| " ".repeat(sangria(&lineas[i]))).unwrap_or_else(|| "  ".into());
    let mut propias = hijos.iter().copied().filter(|&i| {
        sangria(&lineas[i]) == ind.len() && {
            let l = lineas[i].trim_start();
            [format!("{nombre}:"), format!("\"{nombre}\":"), format!("'{nombre}':")].iter().any(|k| l.starts_with(k.as_str()))
        }
    });
    let propia = propias.next();
    if propias.next().is_some() {
        return Err("el registro del conector está duplicado".into());
    }
    // La entrada va desde su línea hasta la última más sangrada que ella.
    let rango = propia.map(|ini| {
        let ultima = hijos.iter().copied().filter(|&i| i > ini).take_while(|&i| sangria(&lineas[i]) > ind.len()).last().unwrap_or(ini);
        ini..ultima + 1
    });
    match (exe, rango) {
        (Some(exe), Some(rango)) => {
            let nueva = actualizar_yaml(&lineas[rango.clone()], ind.len(), nombre, exe)?;
            if lineas[rango.clone()] == nueva[..] {
                return Ok(texto.to_owned());
            }
            lineas.splice(rango, nueva);
        }
        (Some(exe), None) => {
            if en_linea {
                let (_, comentario) = yaml_comentario(&lineas[clave]);
                lineas[clave] = format!("mcp_servers:{comentario}");
            }
            let despues = hijos.last().map(|&i| i + 1).unwrap_or(clave + 1);
            lineas.splice(despues..despues, entrada(&ind, exe));
        }
        (None, None) => return Ok(texto.to_owned()),
        (None, Some(rango)) => {
            lineas.drain(rango);
            // Si «mcp_servers:» queda sin nada, se va también: el archivo vuelve a como estaba.
            let siguiente = lineas.get(clave + 1);
            if lineas[clave] == "mcp_servers:" && siguiente.is_none_or(|l| raiz(l)) {
                lineas.remove(clave);
            }
        }
    }
    let mut nuevo = lineas.join(fin);
    if termina && !nuevo.is_empty() {
        nuevo.push_str(fin);
    }
    Ok(nuevo)
}

/// Actualiza los campos del transporte stdio y conserva las líneas de los campos del usuario.
fn actualizar_yaml(bloque: &[String], sangria: usize, nombre: &str, exe: &str) -> Result<Vec<String>, String> {
    let cabecera = &bloque[0];
    let (datos, comentario) = yaml_comentario(cabecera);
    let (clave, valor) = datos.split_once(':').ok_or("registro YAML no reconocido")?;
    let valor = valor.trim();
    if !matches!(valor, "" | "{}" | "null" | "~") || (!valor.is_empty() && bloque.len() > 1) {
        return Err("el registro YAML del conector debe ser un bloque".into());
    }
    let es_comentario = |l: &str| l.trim().is_empty() || l.trim_start().starts_with('#');
    let columnas = |l: &str| l.len() - l.trim_start_matches(' ').len();
    let sangria_campos = bloque.iter().skip(1).find(|l| !es_comentario(l))
        .map_or(sangria * 2, |l| columnas(l));
    let espacios = " ".repeat(sangria_campos);
    let mut resultado = bloque.to_vec();
    if !valor.is_empty() {
        resultado[0] = format!("{clave}:{comentario}");
    }
    let exe = serde_json::to_string(exe).expect("comando YAML");
    for (campo, valor) in [("command", exe.as_str()), ("args", "[\"mcp\"]")] {
        let mut posiciones = resultado.iter().enumerate().skip(1).filter(|(_, l)| {
            columnas(l) == sangria_campos && l.split_once(':').is_some_and(|(clave, _)| {
                let clave = clave.trim();
                clave == campo || clave.strip_prefix('"').and_then(|c| c.strip_suffix('"')) == Some(campo)
                    || clave.strip_prefix('\'').and_then(|c| c.strip_suffix('\'')) == Some(campo)
            })
        });
        if let Some((inicio, actual)) = posiciones.next() {
            if posiciones.next().is_some() {
                return Err(format!("«{campo}» está duplicado en «{nombre}»"));
            }
            // Conserva también listas YAML multilínea y sus comentarios.
            if campo == "args" {
                continue;
            }
            let (_, comentario) = yaml_comentario(actual);
            let (clave, _) = actual.split_once(':').expect("campo YAML");
            let nueva = format!("{clave}: {valor}{comentario}");
            let fin = (inicio + 1..resultado.len()).find(|&i| {
                let linea = &resultado[i];
                !es_comentario(linea) && columnas(linea) <= sangria_campos
                    && !linea.trim_start().starts_with("- ")
            }).unwrap_or(resultado.len());
            let mut reemplazo = vec![nueva];
            reemplazo.extend(resultado[inicio + 1..fin].iter().filter(|l| es_comentario(l)).cloned());
            resultado.splice(inicio..fin, reemplazo);
        } else {
            resultado.push(format!("{espacios}{campo}: {valor}"));
        }
    }
    Ok(resultado)
}

fn yaml_comentario(linea: &str) -> (&str, &str) {
    let mut comilla = None;
    let mut escapado = false;
    for (i, ch) in linea.char_indices() {
        if escapado {
            escapado = false;
            continue;
        }
        match (comilla, ch) {
            (Some('"'), '\\') => escapado = true,
            (Some(actual), ch) if actual == ch => comilla = None,
            (None, '"' | '\'') if i == 0 || linea.as_bytes()[i - 1].is_ascii_whitespace()
                || matches!(linea.as_bytes()[i - 1], b'[' | b'{' | b',' | b':') => comilla = Some(ch),
            (None, '#') if i == 0 || linea.as_bytes()[i - 1].is_ascii_whitespace() => {
                return linea.split_at(linea[..i].trim_end().len());
            }
            _ => {}
        }
    }
    (linea, "")
}

#[cfg(test)]
mod tests;
