//! Montos de las manos en su unidad y en bb: lo que la biblioteca entrega a la interfaz (unidad,
//! ciega grande y mesa en cada paso del replayer) y el resultado en bb de las sesiones. La
//! interfaz lee el mismo JSON en `qa/montos-ui.test.cjs` (`qa/fixtures/replayer-montos.json`).
use aisuited::Library;
use std::path::Path;

const MANOS: &str = include_str!("fixtures/montos.txt");
const TORNEO: &str = "h1-3d006abc01";
const CASH: &str = "h1-3d006abc65";

fn biblioteca(dir: &Path) -> Library {
    let mut db = Library::open(&dir.join("biblioteca.sqlite3")).unwrap();
    let archivo = dir.join("montos.txt");
    std::fs::write(&archivo, MANOS).unwrap();
    let r = db.import_paths(&[archivo]).unwrap();
    assert_eq!((r.added, r.issues.len()), (2, 0), "{:?}", r.issues);
    db
}

fn nombres(view: &serde_json::Value) -> Vec<String> {
    view["seats"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn cada_mano_dice_su_unidad_y_su_ciega_grande_en_las_listas() {
    let dir = tempfile::tempdir().unwrap();
    let db = biblioteca(dir.path());
    let lista = serde_json::to_value(db.list_hands(false, None, None).unwrap()).unwrap();
    let unidades: Vec<_> = lista
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["id"].as_str().unwrap(), m["format"].as_str().unwrap(), m["currency"].as_str().unwrap(), m["bb"].as_f64(), m["bbAssumed"].as_bool().unwrap(), m["result"].as_f64().unwrap()))
        .collect();
    assert_eq!(
        unidades,
        [(TORNEO, "tournament", "chips", Some(2000.0), false, 49750.0), (CASH, "cash", "USD", Some(1.0), false, 3.0)]
    );
    // La lista filtrada por la selección de estudio lleva lo mismo.
    let filtro = aisuited::library::analisis::StudyFilter { format: Some("cash".into()), ..Default::default() };
    let estudio = serde_json::to_value(db.study_hands(&filtro, None, None).unwrap()).unwrap();
    assert_eq!(estudio[0]["id"], CASH);
    assert_eq!((estudio[0]["currency"].as_str(), estudio[0]["bb"].as_f64()), (Some("USD"), Some(1.0)));
}

#[test]
fn el_replayer_recibe_la_mesa_de_cada_paso_con_los_montos_guardados() {
    let dir = tempfile::tempdir().unwrap();
    let db = biblioteca(dir.path());
    let torneo = serde_json::to_value(db.hand_view(TORNEO).unwrap()).unwrap();
    assert_eq!((torneo["format"].as_str(), torneo["bb"].as_f64(), torneo["bbAssumed"].as_bool()), (Some("tournament"), Some(2000.0), Some(false)));
    assert_eq!(nombres(&torneo), ["Hero", "Nube_7", "Caracol", "Faro"]);
    let pasos = torneo["steps"].as_array().unwrap();
    let mesa = torneo["table"].as_array().unwrap();
    assert_eq!(pasos.len(), mesa.len());
    let en = |paso: &str, actor: &str| {
        let i = pasos.iter().position(|p| p["action"] == paso && p["actor"] == actor).unwrap();
        (mesa[i]["stacks"].clone(), mesa[i]["bets"].clone())
    };
    // Las antes van directo al bote: no quedan como apuesta delante del asiento.
    let antes = pasos.iter().rposition(|p| p["action"] == "Pone el ante").unwrap();
    assert_eq!(mesa[antes]["stacks"], serde_json::json!([48000.0, 125150.0, 1249750.0, 96050.0]));
    assert_eq!(mesa[antes]["bets"], serde_json::json!([0.0, 0.0, 0.0, 0.0]));
    // La 3-bet: el stack baja y lo puesto en la calle es el total (14 000), no lo agregado.
    assert_eq!(en("Sube", "Hero"), (serde_json::json!([34000.0, 120650.0, 1249750.0, 95050.0]), serde_json::json!([14000.0, 4500.0, 0.0, 1000.0])));
    // Al repartir el flop lo puesto pasa al bote.
    let flop = pasos.iter().position(|p| p["street"] == "flop").unwrap();
    assert_eq!(mesa[flop]["bets"], serde_json::json!([0.0, 0.0, 0.0, 0.0]));
    assert_eq!(en("Apuesta (all-in)", "Hero").0[0], 0.0);
    // Cobra el bote: el stack final es el inicial más lo ganado neto.
    let fin = mesa.last().unwrap();
    assert_eq!(fin["stacks"], serde_json::json!([98000.0, 77150.0, 1249750.0, 95050.0]));
    assert_eq!(fin["bets"], serde_json::json!([0.0, 0.0, 0.0, 0.0]));

    let cash = serde_json::to_value(db.hand_view(CASH).unwrap()).unwrap();
    assert_eq!((cash["format"].as_str(), cash["currency"].as_str(), cash["bb"].as_f64()), (Some("cash"), Some("USD"), Some(1.0)));
    let pasos = cash["steps"].as_array().unwrap();
    let mesa = cash["table"].as_array().unwrap();
    let devuelta = pasos.iter().position(|p| p["action"] == "Recupera la apuesta no igualada").unwrap();
    // La apuesta no igualada vuelve al stack y deja de estar delante del asiento.
    assert_eq!(mesa[devuelta - 1]["bets"][0], 3.4);
    assert_eq!(mesa[devuelta]["bets"][0], 0.0);
    assert_eq!(mesa[devuelta]["stacks"][0], 84.85);
    assert_eq!(mesa.last().unwrap()["stacks"], serde_json::json!([90.35, 99.5, 140.1]));
}

#[test]
fn las_sesiones_dan_su_resultado_tambien_en_bb() {
    let dir = tempfile::tempdir().unwrap();
    let db = biblioteca(dir.path());
    let sesiones = serde_json::to_value(db.study_sessions(None, None).unwrap()).unwrap();
    let resumen: Vec<_> = sesiones
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["format"].as_str().unwrap(), s["result"].as_f64(), s["resultBb"].as_f64(), s["handsWithoutBb"].as_u64()))
        .collect();
    // De la más reciente a la más antigua; cada mano con la ciega grande de su nivel.
    assert_eq!(resumen, [("cash", Some(3.0), Some(3.0), Some(0)), ("tournament", Some(49750.0), Some(24.875), Some(0))]);
}

/// El JSON que la prueba de interfaz usa como respuesta de `get_hand`. Si cambia el formato,
/// `AISUITED_ACTUALIZAR_FIXTURES=1 cargo test --test montos` lo reescribe.
#[test]
fn la_interfaz_prueba_el_replayer_con_la_respuesta_real_de_la_biblioteca() {
    let dir = tempfile::tempdir().unwrap();
    let db = biblioteca(dir.path());
    let actual = serde_json::json!({
        "nota": "Respuesta de get_hand para escritorio/tests/fixtures/montos.txt (manos ficticias). La genera escritorio/tests/montos.rs.",
        "manos": [db.hand_view(TORNEO).unwrap(), db.hand_view(CASH).unwrap()],
        "lista": db.list_hands(false, None, None).unwrap(),
        "sesiones": db.study_sessions(None, None).unwrap(),
    });
    let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../qa/fixtures/replayer-montos.json");
    if std::env::var_os("AISUITED_ACTUALIZAR_FIXTURES").is_some() {
        std::fs::write(&ruta, serde_json::to_string_pretty(&actual).unwrap() + "\n").unwrap();
    }
    let guardado: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    assert_eq!(guardado, actual, "qa/fixtures/replayer-montos.json no coincide con la biblioteca");
}
