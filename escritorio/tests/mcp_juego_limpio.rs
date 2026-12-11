//! Juego limpio con un proceso real: un ejecutable llamado como el cliente de PokerStars
//! pausa el conector MCP con la misma detección que usa la aplicación. Va en su propio
//! binario de pruebas para que ese proceso no pause otras pruebas que corren en paralelo.
#![cfg(target_os = "linux")]

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use aisuited::Library;
use aisuited::mcp::{Origen, Servidor, guardia_de_la_aplicacion};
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

fn esperar(condicion: impl Fn() -> bool) {
    let inicio = Instant::now();
    while !condicion() {
        assert!(inicio.elapsed() < Duration::from_secs(10), "no cambió el estado de la sala");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn un_cliente_de_poker_abierto_pausa_el_conector_y_al_cerrarlo_vuelve() {
    let dir = tempfile::tempdir().unwrap();
    let historial = dir.path().join("cash.txt");
    std::fs::write(&historial, include_str!("../../qa/fixtures/sesion-sintetica.txt")).unwrap();
    Library::open_profile(dir.path()).unwrap().import_paths(&[historial]).unwrap();
    let mut s = Servidor::new(Origen::carpeta(dir.path().to_owned()), Box::new(guardia_de_la_aplicacion));
    let (error, texto) = llamar(&mut s, "estado");
    assert!(!error, "{texto}");

    // Una copia de `sleep` con el nombre del ejecutable de la sala.
    let sleep = ["/usr/bin/sleep", "/bin/sleep"].into_iter().find(|p| std::path::Path::new(p).is_file()).unwrap();
    let sala = dir.path().join("pokerstars");
    std::fs::copy(sleep, &sala).unwrap();
    let proceso = Sala(Command::new(&sala).arg("60").spawn().unwrap());
    esperar(|| guardia_de_la_aplicacion().is_err());

    for nombre in ["estado", "buscar_manos", "leer_numeros", "listar_marcas"] {
        let (error, texto) = llamar(&mut s, nombre);
        assert!(error, "{nombre} devolvió datos con la sala abierta: {texto}");
        assert!(texto.starts_with("aiSuited está en pausa"), "{texto}");
        assert!(texto.contains("Cierra el cliente de poker"), "{texto}");
    }

    drop(proceso);
    esperar(|| guardia_de_la_aplicacion().is_ok());
    let (error, texto) = llamar(&mut s, "buscar_manos");
    assert!(!error, "{texto}");
    assert!(texto.contains("\"total\":4"), "{texto}");
}
