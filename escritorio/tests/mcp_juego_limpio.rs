//! La revisión de historiales importados es independiente de los programas abiertos.
#![cfg(target_os = "linux")]

use std::process::{Child, Command};

use aisuited::Library;
use aisuited::mcp::{Origen, Servidor};
use serde_json::{Value, json};

struct Sala(Child);

impl Drop for Sala {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn llamar(s: &mut Servidor, nombre: &str) -> (bool, String) {
    let linea = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": nombre, "arguments": {}}})
    .to_string();
    let r: Value = s.procesar_linea(&linea).unwrap();
    (r["result"]["isError"].as_bool().unwrap(), r["result"]["content"][0]["text"].as_str().unwrap().to_owned())
}

#[test]
fn la_biblioteca_y_el_conector_funcionan_con_una_sala_abierta() {
    let dir = tempfile::tempdir().unwrap();
    let historial = dir.path().join("cash.txt");
    std::fs::write(&historial, include_str!("../../qa/fixtures/sesion-sintetica.txt")).unwrap();
    Library::open_profile(dir.path()).unwrap().import_paths(&[historial]).unwrap();
    let mut s = Servidor::new(Origen::carpeta(dir.path().to_owned()));
    let (error, texto) = llamar(&mut s, "estado");
    assert!(!error, "{texto}");

    // Una copia de `sleep` con el nombre del ejecutable de la sala.
    let sleep = ["/usr/bin/sleep", "/bin/sleep"].into_iter().find(|p| std::path::Path::new(p).is_file()).unwrap();
    let sala = dir.path().join("pokerstars");
    std::fs::copy(sleep, &sala).unwrap();
    let _sala = Sala(Command::new(&sala).arg("60").spawn().unwrap());
    let (error, texto) = llamar(&mut s, "buscar_manos");
    assert!(!error, "{texto}");
    assert!(texto.contains("\"total\":4"), "{texto}");
}
