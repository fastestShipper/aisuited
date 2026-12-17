//! Cada herramienta contra una biblioteca de ejemplo: las cuatro manos sintéticas de la ayuda
//! y un torneo sintético. Nunca historiales de alumnos.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::*;

const CASH: &str = include_str!("../../../qa/fixtures/sesion-sintetica.txt");
const TORNEO: &str = include_str!("../../tests/fixtures/pko-personal.txt");

const TODAS: &[&str] = &[
    "estado", "catalogo", "buscar_manos", "leer_numeros", "curva_resultados", "ver_mano",
    "abrir_en_replayer", "listar_sesiones", "listar_torneos", "listar_reglas", "probar_regla",
    "guardar_regla", "quitar_regla", "listar_marcas", "marcar_decision", "anotar_decision",
    "probar_frase", "listar_vocabulario", "guardar_frase", "quitar_frase",
];
const DE_ESCRITURA: &[&str] = &["guardar_regla", "quitar_regla", "marcar_decision", "anotar_decision", "guardar_frase", "quitar_frase"];

fn biblioteca_de_ejemplo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let cash = dir.path().join("cash.txt");
    let torneo = dir.path().join("torneo.txt");
    std::fs::write(&cash, CASH).unwrap();
    std::fs::write(&torneo, TORNEO).unwrap();
    let mut library = Library::open_profile(dir.path()).unwrap();
    let cuentas = library.import_paths(&[cash, torneo]).unwrap();
    assert_eq!(cuentas.added, 5);
    dir
}

fn servidor(dir: &tempfile::TempDir) -> Servidor {
    Servidor::new(Origen::carpeta(dir.path().to_owned()))
}

fn rpc(s: &mut Servidor, metodo: &str, params: Value) -> Value {
    let linea = json!({"jsonrpc": "2.0", "id": 7, "method": metodo, "params": params}).to_string();
    s.procesar_linea(&linea).expect("respuesta")
}

/// Llama una herramienta: (es error, JSON del resultado o texto del error).
fn llamar(s: &mut Servidor, nombre: &str, args: Value) -> (bool, Value) {
    let r = rpc(s, "tools/call", json!({"name": nombre, "arguments": args}));
    let result = &r["result"];
    assert!(result.is_object(), "{r}");
    let texto = result["content"][0]["text"].as_str().unwrap();
    let error = result["isError"].as_bool().unwrap();
    (error, if error { json!(texto) } else { serde_json::from_str(texto).unwrap() })
}

fn ok(s: &mut Servidor, nombre: &str, args: Value) -> Value {
    let (error, valor) = llamar(s, nombre, args);
    assert!(!error, "{nombre}: {valor}");
    valor
}

fn falla(s: &mut Servidor, nombre: &str, args: Value) -> String {
    let (error, valor) = llamar(s, nombre, args);
    assert!(error, "{nombre} debía fallar: {valor}");
    valor.as_str().unwrap().to_owned()
}

#[test]
fn negocia_el_protocolo_y_lista_las_herramientas() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let init = rpc(&mut s, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "prueba", "version": "1"}}));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "aisuited");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    assert!(init["result"]["instructions"].as_str().unwrap().contains("Juego limpio"));
    let futura = rpc(&mut s, "initialize", json!({"protocolVersion": "2099-01-01"}));
    assert_eq!(futura["result"]["protocolVersion"], PROTOCOLOS[0]);

    assert!(s.procesar_linea(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    assert_eq!(rpc(&mut s, "ping", json!({}))["result"], json!({}));
    assert_eq!(rpc(&mut s, "sin_metodo", json!({}))["error"]["code"], -32601);
    assert_eq!(s.procesar_linea("{no es json").unwrap()["error"]["code"], -32700);
    let lote = s
        .procesar_linea(r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/cancelled"}]"#)
        .unwrap();
    assert_eq!(lote.as_array().unwrap().len(), 1);

    let lista = rpc(&mut s, "tools/list", json!({}));
    let herramientas = lista["result"]["tools"].as_array().unwrap();
    let nombres: Vec<&str> = herramientas.iter().map(|h| h["name"].as_str().unwrap()).collect();
    assert_eq!(nombres, TODAS);
    for h in herramientas {
        assert_eq!(h["inputSchema"]["type"], "object", "{}", h["name"]);
        let escribe = DE_ESCRITURA.contains(&h["name"].as_str().unwrap());
        assert_eq!(h["annotations"]["readOnlyHint"], !escribe, "{}", h["name"]);
        assert_eq!(h["annotations"]["openWorldHint"], false);
    }
    let desconocida = rpc(&mut s, "tools/call", json!({"name": "borrar_todo", "arguments": {}}));
    assert_eq!(desconocida["error"]["code"], -32602);
}

#[test]
fn atiende_por_stdio_una_linea_por_mensaje() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let entrada = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"estado","arguments":{}}}"#,
    ]
    .join("\n");
    let mut salida = Vec::new();
    s.atender(entrada.as_bytes(), &mut salida).unwrap();
    let lineas: Vec<Value> = String::from_utf8(salida)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lineas.len(), 2);
    assert_eq!(lineas[0]["id"], 1);
    assert_eq!(lineas[1]["id"], 2);
    assert_eq!(lineas[1]["result"]["isError"], false);
}

#[test]
fn estado_catalogo_y_busquedas_con_los_filtros_de_la_aplicacion() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let estado = ok(&mut s, "estado", json!({}));
    assert_eq!(estado["manos"], 5);
    assert_eq!(estado["perfil"]["nombre"], "Principal");
    assert_eq!(estado["torneos"], 1);
    assert_eq!(estado["modo"], "carpeta");
    // en la hora de este equipo, con su desfase: el mismo instante que 2026-01-01 en UTC
    let primera = estado["primeraMano"].as_str().unwrap();
    let instante = crate::util::parse_isoformat(primera).unwrap();
    assert!(crate::util::isoformat_utc(instante).unwrap().starts_with("2026-01-01"));
    let desfase = crate::lectores::hora::desfase_del_sistema(instante);
    assert_eq!(primera, crate::util::isoformat_offset(instante, desfase).unwrap());

    let catalogo = ok(&mut s, "catalogo", json!({}));
    assert_eq!(catalogo["estadisticas"].as_array().unwrap().len(), 50);
    assert!(catalogo["estadisticas"].as_array().unwrap().iter().all(|m| !m["descripcion"].as_str().unwrap().is_empty()));

    let todas = ok(&mut s, "buscar_manos", json!({}));
    assert_eq!(todas["total"], 5);
    let mano = &todas["manos"][0];
    for campo in ["id", "fecha", "modalidad", "sala", "formato", "posicion", "cartas", "resultado"] {
        assert!(!mano[campo].is_null(), "falta {campo}: {mano}");
    }
    let cuenta = |s: &mut Servidor, filtro: Value| ok(s, "buscar_manos", json!({"filtro": filtro}))["total"].as_u64().unwrap();
    assert_eq!(cuenta(&mut s, json!({"riverCallLost": true})), 2);
    assert_eq!(cuenta(&mut s, json!({"game": "PLO4"})), 2);
    assert_eq!(cuenta(&mut s, json!({"format": "tournament"})), 1);
    assert_eq!(cuenta(&mut s, json!({"streetActions": {"river": "c"}})), 4);
    assert_eq!(cuenta(&mut s, json!({"startingHand": "AA", "format": "cash"})), 2);
    assert_eq!(cuenta(&mut s, json!({"all": ["oficial-river-pagado-perdido", {"game": "NLHE"}]})), 1);
    assert_eq!(cuenta(&mut s, json!({"exclude": [{"format": "tournament"}], "outcome": "won"})), 2);

    let pagina = ok(&mut s, "buscar_manos", json!({"limite": 2}));
    assert_eq!(pagina["manos"].as_array().unwrap().len(), 2);
    assert_eq!(pagina["siguiente"], 2);
    let error = falla(&mut s, "buscar_manos", json!({"filtro": {"posicion": "BTN"}}));
    assert!(error.contains("Filtro inválido"), "{error}");
    assert!(falla(&mut s, "buscar_manos", json!({"regla": "custom-000000000000000000000000"})).contains("listar_reglas"));
}

#[test]
fn numeros_curva_sesiones_y_torneos() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let numeros = ok(&mut s, "leer_numeros", json!({"agrupar_por": "game"}));
    assert_eq!(numeros["manos"], 5);
    let vpip = numeros["estadisticas"].as_array().unwrap().iter().find(|m| m["id"] == "vpip").unwrap().clone();
    assert!(vpip["oportunidades"].as_u64().unwrap() > 0);
    assert!(vpip["descripcion"].as_str().unwrap().len() > 10);
    assert!(numeros["grupos"].as_array().unwrap().iter().any(|g| g["game"] == "PLO4"));
    let pedidas = ok(&mut s, "leer_numeros", json!({"estadisticas": ["pfr"], "filtro": {"format": "cash"}}));
    assert_eq!(pedidas["estadisticas"].as_array().unwrap().len(), 1);
    assert_eq!(pedidas["manos"], 4);
    assert!(falla(&mut s, "leer_numeros", json!({"estadisticas": ["inventada"]})).contains("desconocida"));

    let mezcla = ok(&mut s, "curva_resultados", json!({}));
    assert_eq!(mezcla["tipo"], "choose");
    assert!(mezcla["aviso"].as_str().unwrap().contains("unidades"));
    let cash = ok(&mut s, "curva_resultados", json!({"filtro": {"format": "cash", "currency": "USD"}}));
    assert_eq!(cash["unidad"], "USD");
    assert!(!cash["puntos"].as_array().unwrap().is_empty());

    let sesiones = ok(&mut s, "listar_sesiones", json!({}));
    let lista = sesiones["sesiones"].as_array().unwrap();
    assert!(!lista.is_empty());
    // El filtro de una sesión sirve tal cual en las demás herramientas.
    let manos: u64 = lista.iter().map(|x| x["manos"].as_u64().unwrap()).sum();
    assert_eq!(manos, 5);
    let primera = ok(&mut s, "buscar_manos", json!({"filtro": lista[0]["filtro"]}));
    assert_eq!(primera["total"], lista[0]["manos"]);
    // Cada sesión trae también su resultado en bb (cada mano con su ciega grande).
    let torneo = lista.iter().find(|x| x["formato"] == "tournament").unwrap();
    assert_eq!((torneo["resultado"].as_f64(), torneo["resultadoBb"].as_f64(), torneo["manosSinBb"].as_u64()), (Some(330.0), Some(11.0), Some(0)));

    let torneos = ok(&mut s, "listar_torneos", json!({}));
    assert_eq!(torneos["torneos"][0]["id"], "8001");
}

#[test]
fn ver_una_mano_paso_a_paso() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let id = ok(&mut s, "buscar_manos", json!({"filtro": {"riverCallLost": true, "game": "NLHE"}}))["manos"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mano = ok(&mut s, "ver_mano", json!({"id": id}));
    let pasos = mano["pasos"].as_array().unwrap();
    assert!(pasos.len() > 5);
    assert_eq!(pasos[0]["paso"], 0);
    assert_eq!(mano["mano"]["cartas"], json!(["As", "Ad"]));
    assert!(pasos.iter().any(|p| p["mesa"].as_array().unwrap().len() == 5));
    let texto = mano["texto"].as_str().unwrap();
    assert!(texto.contains("Hero") && texto.contains("[2c 3d 5s Th Kc]"), "{texto}");
    assert!(falla(&mut s, "ver_mano", json!({"id": "h0-0"})).contains("no está en la biblioteca"));
    assert!(falla(&mut s, "ver_mano", json!({})).contains("Falta «id»"));
}

#[test]
fn ver_una_mano_da_tambien_los_montos_en_bb_sin_cambiar_los_de_siempre() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let id = ok(&mut s, "buscar_manos", json!({"filtro": {"format": "tournament"}}))["manos"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mano = ok(&mut s, "ver_mano", json!({"id": id}));
    // Lo de siempre sigue igual: montos en fichas y el mismo texto.
    assert_eq!((mano["mano"]["ciegaGrande"].as_f64(), mano["mano"]["bbSupuesta"].as_bool()), (Some(30.0), Some(false)));
    let hero = mano["asientos"].as_array().unwrap().iter().find(|a| a["name"] == "Hero").unwrap();
    assert_eq!((hero["seat"].as_i64(), hero["stack"].as_f64(), hero["stackBb"].as_f64()), (Some(1), Some(1500.0), Some(50.0)));
    let subida = mano["pasos"].as_array().unwrap().iter().find(|p| p["actor"] == "Hero" && p["accion"] == "Sube").unwrap();
    assert_eq!((subida["monto"].as_f64(), subida["montoBb"].as_f64()), (Some(90.0), Some(3.0)));
    assert!(subida["boteBb"].as_f64().is_some());
    let texto = mano["texto"].as_str().unwrap();
    assert!(texto.contains("Asientos: 1 Hero (1500)") && texto.contains("resultado 330 chips"), "{texto}");
    // Con enBb, el texto va en bb y dice de dónde sale.
    let en_bb = ok(&mut s, "ver_mano", json!({"id": id, "enBb": true}));
    let texto = en_bb["texto"].as_str().unwrap();
    assert!(texto.contains("Montos en bb (ciega grande 30)") && texto.contains("1 Hero (50 bb)") && texto.contains("resultado 11 bb"), "{texto}");
    assert_eq!(en_bb["pasos"], mano["pasos"]);
    assert!(falla(&mut s, "ver_mano", json!({"id": id, "enBb": "sí"})).contains("true o false"));
}

#[test]
fn guarda_combina_y_quita_reglas_sin_perder_las_preferencias_de_la_aplicacion() {
    let dir = biblioteca_de_ejemplo();
    Library::open_profile(dir.path())
        .unwrap()
        .set_preferences(&json!({"version": 1, "lang": "pt", "theme": "inkpaper", "metricIds": ["vpip"], "rules": []}))
        .unwrap();
    let mut s = servidor(&dir);
    let filtro = json!({"schema": "aiSuited.study-rule/v1", "kind": "filter", "name": "River pagado en NLHE",
        "author": "agente", "filter": {"all": ["oficial-river-pagado-perdido"], "game": "NLHE"}});
    let probado = ok(&mut s, "probar_regla", json!({"regla": filtro}));
    assert_eq!(probado["muestra"]["manos"], 1);
    let guardado = ok(&mut s, "guardar_regla", json!({"regla": filtro}));
    let id_filtro = guardado["id"].as_str().unwrap().to_owned();
    assert!(id_filtro.starts_with("custom-") && id_filtro.len() == 31);
    // Se guarda expandido, como lo guardaría la aplicación.
    assert_eq!(guardado["regla"]["filter"]["all"][0], json!({"riverCallLost": true}));
    assert_eq!(ok(&mut s, "buscar_manos", json!({"regla": id_filtro}))["total"], 1);

    let stat = json!({"schema": "aiSuited.study-rule/v1", "kind": "stat", "name": "Pago river y pierdo",
        "description": "De las manos en que pagué el river, cuántas perdí.",
        "base": {"streetActions": {"river": "c"}}, "event": {"outcome": "lost"}});
    let id_stat = ok(&mut s, "guardar_regla", json!({"regla": stat}))["id"].as_str().unwrap().to_owned();
    let numeros = ok(&mut s, "leer_numeros", json!({"filtro": {"format": "cash"}}));
    let propia = &numeros["propias"][0];
    assert_eq!(propia["id"], id_stat.as_str());
    assert_eq!((propia["casos"].as_u64(), propia["oportunidades"].as_u64()), (Some(2), Some(4)));
    assert_eq!(propia["porcentaje"], 50.0);
    assert_eq!(ok(&mut s, "buscar_manos", json!({"regla": id_stat, "muestra": "oportunidades"}))["total"], 4);
    // Combinar una regla guardada con otra condición.
    assert_eq!(ok(&mut s, "buscar_manos", json!({"filtro": {"any": [id_filtro.clone(), {"game": "PLO4"}]}}))["total"], 3);

    let reglas = ok(&mut s, "listar_reglas", json!({}));
    assert_eq!(reglas["oficiales"].as_array().unwrap().len(), 3);
    assert_eq!(reglas["propias"].as_array().unwrap().len(), 2);
    assert_eq!(reglas["enResumen"], json!(["vpip", id_stat]));

    let mut cambiada = stat.clone();
    cambiada["name"] = json!("Pago river y pierdo (NLHE)");
    cambiada["base"]["game"] = json!("NLHE");
    ok(&mut s, "guardar_regla", json!({"regla": cambiada, "id": id_stat}));
    assert!(falla(&mut s, "guardar_regla", json!({"regla": filtro, "id": id_stat})).contains("tipo"));
    assert!(falla(&mut s, "guardar_regla", json!({"regla": {"schema": "aiSuited.study-rule/v1", "kind": "filter",
        "name": "ids", "filter": {"handIds": ["h1-1"]}}})).contains("no admitidas"));
    assert!(falla(&mut s, "guardar_regla", json!({"regla": {"schema": "aiSuited.study-rule/v1", "kind": "filter",
        "name": "stat inventada", "filter": {"stat": "inventada"}}})).contains("desconocida"));

    let quitada = ok(&mut s, "quitar_regla", json!({"id": id_filtro}));
    assert_eq!(quitada["quitada"]["name"], "River pagado en NLHE");
    assert!(falla(&mut s, "quitar_regla", json!({"id": "oficial-river-pagado-perdido"})).contains("propias"));

    let p = Library::open_profile(dir.path()).unwrap().get_preferences().unwrap();
    assert_eq!((p["lang"].as_str(), p["theme"].as_str()), (Some("pt"), Some("inkpaper")));
    assert_eq!(p["rules"].as_array().unwrap().len(), 1);
    assert_eq!(p["rules"][0]["name"], "Pago river y pierdo (NLHE)");
    assert_eq!(p["metricIds"], json!(["vpip", id_stat]));
}

#[test]
fn marca_y_anota_decisiones() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let id = ok(&mut s, "buscar_manos", json!({"limite": 1}))["manos"][0]["id"].as_str().unwrap().to_owned();
    assert!(falla(&mut s, "anotar_decision", json!({"id": id, "paso": 3, "nota": "x"})).contains("márcala"));
    let marcada = ok(&mut s, "marcar_decision", json!({"id": id, "paso": 3}));
    assert_eq!(marcada["decision"]["status"], "pending");
    assert!(falla(&mut s, "marcar_decision", json!({"id": id, "paso": 999})).contains("paso"));
    let anotada = ok(&mut s, "anotar_decision", json!({"id": id, "paso": 3, "etiqueta": "Bluff catch", "nota": "Rango de valor fino."}));
    assert_eq!(anotada["decision"]["label"], "Bluff catch");
    assert_eq!(anotada["decision"]["status"], "pending");
    let revisada = ok(&mut s, "anotar_decision", json!({"id": id, "paso": 3, "estado": "reviewed"}));
    assert_eq!(revisada["decision"]["note"], "Rango de valor fino.");
    assert_eq!(revisada["decision"]["status"], "reviewed");
    assert!(falla(&mut s, "anotar_decision", json!({"id": id, "paso": 3, "estado": "borrada"})).contains("estado"));
    let cola = ok(&mut s, "listar_marcas", json!({}));
    assert_eq!((cola["total"].as_i64(), cola["pendientes"].as_i64()), (Some(1), Some(0)));
    assert!(ok(&mut s, "ver_mano", json!({"id": id}))["texto"].as_str().unwrap().contains('★'));
}

#[test]
fn abre_el_replayer_solo_con_la_biblioteca_de_la_aplicacion() {
    let dir = biblioteca_de_ejemplo();
    let mut otra = servidor(&dir);
    let id = ok(&mut otra, "buscar_manos", json!({"limite": 1}))["manos"][0]["id"].as_str().unwrap().to_owned();
    assert!(falla(&mut otra, "abrir_en_replayer", json!({"id": id})).contains("ver_mano"));

    let abiertas = Arc::new(Mutex::new(Vec::new()));
    let registro = abiertas.clone();
    let mut s = Servidor::new(Origen::Aplicacion(dir.path().to_owned()))
        .con_lanzador(Box::new(move |id, paso| {
            registro.lock().unwrap().push((id.to_owned(), paso));
            Ok(())
        }));
    let r = ok(&mut s, "abrir_en_replayer", json!({"id": id, "paso": 2}));
    assert_eq!(r["abierta"], true);
    assert_eq!(*abiertas.lock().unwrap(), [(id.clone(), 2)]);
    assert!(falla(&mut s, "abrir_en_replayer", json!({"id": id, "paso": 500})).contains("pasos"));
    assert!(falla(&mut s, "abrir_en_replayer", json!({"id": "h0-0"})).contains("no está"));
    assert_eq!(abiertas.lock().unwrap().len(), 1);
}

#[test]
fn sigue_al_perfil_activo_y_explica_cuando_no_hay_biblioteca() {
    let raiz = tempfile::tempdir().unwrap();
    let registro = rusqlite::Connection::open(raiz.path().join("perfiles.sqlite3")).unwrap();
    registro
        .execute_batch(
            "CREATE TABLE profiles(id INTEGER PRIMARY KEY, name TEXT NOT NULL COLLATE NOCASE UNIQUE);
             INSERT INTO profiles VALUES(0,'Principal'),(1,'Alumno de prueba');
             CREATE TABLE last_profile(singleton INTEGER PRIMARY KEY CHECK(singleton=1),id INTEGER NOT NULL REFERENCES profiles(id));
             INSERT INTO last_profile VALUES(1,1);",
        )
        .unwrap();
    let mut s = Servidor::new(Origen::carpeta(raiz.path().to_owned()));
    let sin = ok(&mut s, "estado", json!({}));
    assert_eq!(sin["perfil"]["nombre"], "Alumno de prueba");
    assert!(sin["biblioteca"].is_null());
    assert!(sin["aviso"].as_str().unwrap().contains("--ejemplo"));
    assert!(falla(&mut s, "buscar_manos", json!({})).contains("todavía no tiene biblioteca"));
    // El conector no crea perfiles ni bibliotecas.
    assert!(!raiz.path().join("jugadores").exists());

    let carpeta = raiz.path().join("jugadores").join("1");
    std::fs::create_dir_all(&carpeta).unwrap();
    let mano = carpeta.join("cash.txt");
    std::fs::write(&mano, CASH).unwrap();
    Library::open_profile(&carpeta).unwrap().import_paths(&[mano]).unwrap();
    assert_eq!(ok(&mut s, "estado", json!({}))["manos"], 4);

    registro.execute("UPDATE last_profile SET id=0", []).unwrap();
    assert!(falla(&mut s, "buscar_manos", json!({})).contains("«Principal»"));
}

#[test]
fn la_biblioteca_de_ejemplo_es_temporal() {
    let mut s = Servidor::new(Origen::ejemplo());
    let estado = ok(&mut s, "estado", json!({}));
    assert_eq!(estado["manos"], 5);
    assert_eq!(estado["modo"], "ejemplo");
    let ruta = std::path::PathBuf::from(estado["biblioteca"].as_str().unwrap());
    assert!(ruta.is_file());
    drop(s);
    assert!(!ruta.parent().unwrap().exists());
}

#[test]
fn solo_lectura_quita_las_herramientas_de_escritura() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir).solo_lectura(true);
    let lista = rpc(&mut s, "tools/list", json!({}));
    let nombres: Vec<&str> =
        lista["result"]["tools"].as_array().unwrap().iter().map(|h| h["name"].as_str().unwrap()).collect();
    assert!(DE_ESCRITURA.iter().all(|n| !nombres.contains(n)));
    assert_eq!(nombres.len(), TODAS.len() - DE_ESCRITURA.len());
    let r = rpc(&mut s, "tools/call", json!({"name": "marcar_decision", "arguments": {"id": "x", "paso": 0}}));
    assert_eq!(r["error"]["code"], -32602);
}

#[test]
fn usa_las_reglas_de_la_carpeta_de_personalizacion_sin_cambiarlas() {
    let dir = biblioteca_de_ejemplo();
    let reglas_dir = dir.path().join("personalizacion").join("reglas");
    std::fs::create_dir_all(&reglas_dir).unwrap();
    let river = json!({"schema": "aiSuited.study-rule/v1", "kind": "stat", "name": "Pago river y pierdo",
                       "base": {"streetActions": {"river": "c"}}, "event": {"outcome": "lost"}});
    std::fs::write(reglas_dir.join("river.json"), river.to_string()).unwrap();
    // La interfaz rechaza un «id» dentro del archivo, y un nombre con espacios no se lee.
    let mut con_id = river.clone();
    con_id["id"] = json!("custom-000000000000000000000000");
    std::fs::write(reglas_dir.join("con-id.json"), con_id.to_string()).unwrap();
    std::fs::write(reglas_dir.join("con espacio.json"), river.to_string()).unwrap();
    let id = "custom-1658f9e634cf1195e3fdc4ee"; // personalId("reglas/river.json"), ver reglas-paridad.json
    let mut s = servidor(&dir);

    let lista = ok(&mut s, "listar_reglas", json!({}));
    assert_eq!(lista["propias"], json!([]));
    let de_la_carpeta = lista["deLaCarpeta"].as_array().unwrap();
    assert_eq!(de_la_carpeta.len(), 1, "{lista}");
    assert_eq!(de_la_carpeta[0]["id"], id);
    assert_eq!(de_la_carpeta[0]["carpeta"], "reglas/river.json");
    assert!(lista["carpeta"].as_str().unwrap().ends_with("personalizacion"));
    let avisos = lista["avisosDeLaCarpeta"].as_array().unwrap();
    assert_eq!(avisos.len(), 2, "{avisos:?}");
    assert!(avisos.iter().any(|a| a.as_str().unwrap().starts_with("reglas/con-id.json")));

    // Se usa como una regla guardada: sola, dentro de un filtro y en los números.
    assert_eq!(ok(&mut s, "buscar_manos", json!({"regla": id}))["total"], 2);
    assert_eq!(ok(&mut s, "buscar_manos", json!({"regla": id, "muestra": "oportunidades"}))["total"], 4);
    assert_eq!(ok(&mut s, "buscar_manos", json!({"filtro": {"exclude": [id]}}))["total"], 3);
    let numeros = ok(&mut s, "leer_numeros", json!({"estadisticas": [id]}));
    let propia = &numeros["propias"][0];
    assert_eq!((propia["casos"].as_u64(), propia["oportunidades"].as_u64()), (Some(2), Some(4)), "{numeros}");
    assert_eq!(propia["carpeta"], "reglas/river.json");
    let filtro = json!({"schema": "aiSuited.study-rule/v1", "kind": "filter", "name": "River pagado y perdido en NLHE",
                        "filter": {"all": [id, {"game": "NLHE"}]}});
    assert_eq!(ok(&mut s, "probar_regla", json!({"regla": filtro}))["muestra"]["manos"], 1);
    let guardada = ok(&mut s, "guardar_regla", json!({"regla": filtro}));
    assert_eq!(guardada["muestra"]["manos"], 1);

    // Se cambia en su archivo: el conector no la reemplaza ni la quita.
    let error = falla(&mut s, "guardar_regla", json!({"id": id, "regla": river}));
    assert!(error.contains("reglas/river.json"), "{error}");
    assert!(falla(&mut s, "quitar_regla", json!({"id": id})).contains("reglas/river.json"));
    let lista = ok(&mut s, "listar_reglas", json!({}));
    assert_eq!(lista["propias"].as_array().unwrap().len(), 1);
    assert_eq!(lista["deLaCarpeta"][0]["id"], id);
    let archivo: Value = serde_json::from_str(&std::fs::read_to_string(reglas_dir.join("river.json")).unwrap()).unwrap();
    assert_eq!(archivo, river);
}

#[test]
fn la_biblioteca_de_ejemplo_no_mira_la_carpeta_de_personalizacion() {
    assert_eq!(Origen::ejemplo().personalizacion(), None);
    let raiz = std::path::PathBuf::from("datos");
    assert_eq!(Origen::carpeta(raiz.clone()).personalizacion(), Some(raiz.join("personalizacion")));
}

#[test]
fn escenarios_descubre_la_guia_y_prueba_sus_ejemplos_sin_escribir() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir).solo_lectura(true);
    let init = rpc(&mut s, "initialize", json!({}));
    assert!(init["result"]["capabilities"]["resources"].is_object());
    let list = rpc(&mut s, "resources/list", json!({}));
    let uri = &list["result"]["resources"][0]["uri"];
    assert_eq!(uri, "aisuited://skills/aisuited-escenarios/SKILL.md");
    let lectura = rpc(&mut s, "resources/read", json!({"uri":uri}));
    let guia = lectura["result"]["contents"][0]["text"].as_str().unwrap();
    assert_eq!(ok(&mut s, "catalogo", json!({"guia":"escenarios"}))["markdown"], guia);
    assert_eq!(rpc(&mut s, "resources/read", json!({"uri":"file:///otra"}))["error"]["code"], -32002);
    assert_eq!(rpc(&mut s, "resources/read", json!({}))["error"]["code"], -32602);
    assert_eq!(rpc(&mut s, "resources/templates/list", json!({}))["result"]["resourceTemplates"], json!([]));
    let examples: Vec<Value> = guia.split("```json\n").skip(1)
        .map(|p| serde_json::from_str(p.split("```").next().unwrap()).unwrap()).collect();
    assert_eq!(examples.len(), 2);
    for (i, args) in examples.into_iter().enumerate() {
        let prueba = ok(&mut s, "probar_regla", args.clone());
        assert_eq!(prueba["regla"], args["regla"]);
        if i == 0 { assert_eq!(prueba["muestra"]["manos"], 1); }
    }
    assert_eq!(ok(&mut s, "listar_reglas", json!({}))["propias"], json!([]));
}

#[test]
fn busca_escenarios_sin_acentos_por_nombre_autor_y_condiciones() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let regla = json!({"schema":"aiSuited.study-rule/v1","kind":"filter",
        "name":"Mi línea del río","author":"Círculo local","filter":{"game":"NLHE","riverCallLost":true}});
    ok(&mut s, "guardar_regla", json!({"regla":regla}));
    let mut s = s.solo_lectura(true);
    let encontradas = ok(&mut s, "listar_reglas", json!({"buscar":"RIO circulo nlhe"}));
    assert_eq!(encontradas["propias"].as_array().unwrap().len(),1);
    assert_eq!(encontradas["oficiales"],json!([]));
    assert_eq!(ok(&mut s, "listar_reglas", json!({"buscar":"sin coincidencia"}))["propias"],json!([]));
    assert!(!ok(&mut s, "listar_reglas", json!({}))["oficiales"].as_array().unwrap().is_empty());
}

#[test]
fn ensena_prueba_y_quita_frases_sin_pisar_las_de_fabrica() {
    let dir = biblioteca_de_ejemplo();
    let mut s = servidor(&dir);
    let filtro = json!({"streetActions":{"turn":"xr"},"position":"BB"});
    for frase in ["Pagué en el river y perdí.", "call", "河牌跟注", "all-in", "BTN", "call river"] {
        assert!(falla(&mut s,"guardar_frase",json!({"frase":frase,"filtro":filtro})).contains("reconoce"));
    }
    for f in [json!({}), json!({"stat":"inventada"}),json!({"handIds":["privada"]}),json!({"wager":"call:flop:2%"})] {
        falla(&mut s,"guardar_frase",json!({"frase":"mi jugada","filtro":f}));
    }
    let alta = ok(&mut s,"guardar_frase",json!({"frase":"Mi trampa favorita","filtro":filtro}));
    let id = &alta["id"];
    assert!(falla(&mut s,"guardar_frase",json!({"frase":" MI trampa  favoríta. ","filtro":filtro})).contains("tienes"));
    drop(s);
    let mut s = servidor(&dir);
    assert_eq!(ok(&mut s,"listar_vocabulario",json!({}))["propias"][0]["id"],*id);
    assert_eq!(ok(&mut s,"probar_frase",json!({"frase":"mi trampa favorita!"}))["filtro"],filtro);
    assert_eq!(ok(&mut s,"probar_frase",json!({"frase":"mi trampa favorita burbuja"}))["filtro"],Value::Null);
    let parcial = ok(&mut s,"probar_frase",json!({"frase":"manos con poca ficha en la burbuja de un torneo"}));
    assert_eq!((parcial["origen"].as_str(),&parcial["noEntendido"]),(Some("parcial"),&json!(["burbuja"])));
    assert_eq!(parcial["filtro"],json!({"stackBb":[0,20],"format":"tournament"}));
    ok(&mut s,"guardar_frase",json!({"id":id,"frase":"Mi misil","filtro":{"wager":"shove:any"}}));
    assert_eq!(ok(&mut s,"probar_frase",json!({"frase":"mi misil"}))["filtro"],json!({"wager":"shove:any"}));
    assert_eq!(ok(&mut s,"probar_frase",json!({"frase":"mi trampa favorita"}))["filtro"],Value::Null);
    ok(&mut s,"quitar_frase",json!({"id":id}));
    assert_eq!(ok(&mut s,"probar_frase",json!({"frase":"mi misil"}))["filtro"],Value::Null);
    falla(&mut s,"quitar_frase",json!({"id":id}));
}
