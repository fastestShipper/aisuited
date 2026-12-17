//! El programa instalado sirve el conector MCP: `aisuited mcp` habla por tuberías, como lo
//! arrancan Claude Code o Codex, y termina al cerrarse la entrada.
#![cfg(feature = "desktop")]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const PROGRAMA: &str = env!("CARGO_BIN_EXE_aisuited");

#[test]
fn el_binario_sirve_el_conector_por_stdio_con_la_biblioteca_de_ejemplo() {
    let mut hijo = Command::new(PROGRAMA)
        .args(["mcp", "--ejemplo"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut entrada = hijo.stdin.take().unwrap();
    let mut salida = BufReader::new(hijo.stdout.take().unwrap());
    let mut pedir = |id: u64, metodo: &str, params: Value| -> Value {
        writeln!(entrada, "{}", json!({"jsonrpc": "2.0", "id": id, "method": metodo, "params": params})).unwrap();
        let mut linea = String::new();
        salida.read_line(&mut linea).unwrap();
        let respuesta: Value = serde_json::from_str(&linea).unwrap();
        assert_eq!(respuesta["id"], id);
        respuesta["result"].clone()
    };
    let init = pedir(1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "prueba", "version": "1"}}));
    assert_eq!(init["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    let herramientas = pedir(2, "tools/list", json!({}));
    let tools = herramientas["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 20);
    for name in ["probar_frase", "listar_vocabulario", "guardar_frase", "quitar_frase"] {
        assert!(tools.iter().any(|tool| tool["name"] == name), "{name}");
    }
    let estado = pedir(3, "tools/call", json!({"name": "estado", "arguments": {}}));
    let estado: Value = serde_json::from_str(estado["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(estado["manos"], 5);
    let manos = pedir(4, "tools/call", json!({"name": "buscar_manos", "arguments": {"filtro": {"riverCallLost": true}}}));
    let manos: Value = serde_json::from_str(manos["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(manos["total"], 2);
    drop(pedir);
    let ruta = std::path::PathBuf::from(estado["biblioteca"].as_str().unwrap());
    assert!(ruta.is_file());
    // Al cerrar la entrada, el servidor termina bien y borra su biblioteca temporal.
    drop(entrada);
    let fin = hijo.wait().unwrap();
    assert!(fin.success());
    assert!(!ruta.parent().unwrap().exists());
}

#[test]
fn ayuda_configuracion_y_opciones_desconocidas() {
    let ayuda = Command::new(PROGRAMA).args(["mcp", "ayuda"]).output().unwrap();
    assert!(ayuda.status.success());
    assert!(String::from_utf8_lossy(&ayuda.stdout).contains("Juego limpio"));
    let config = Command::new(PROGRAMA).args(["mcp", "config"]).output().unwrap();
    let texto = String::from_utf8_lossy(&config.stdout);
    assert!(texto.contains("claude mcp add --scope user aisuited --"), "{texto}");
    assert!(texto.contains("[mcp_servers.aisuited]"));
    let mala = Command::new(PROGRAMA).args(["mcp", "--abrir-todo"]).output().unwrap();
    assert_eq!(mala.status.code(), Some(2));
}
