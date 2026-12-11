use aisuited::Library;
use aisuited::library::analisis::StudyFilter;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::path::Path;

const SESSION: &str = include_str!("../../qa/fixtures/sesion-sintetica.txt");

/// Una condición vacía anidada mantiene la muestra, pero exige el recorrido
/// general de las manos. La comparación incluye las 50 frecuencias, unidades,
/// denominadores, importes y el orden de cada página.
fn equivalent(db: &Library) {
    for base in [
        json!({"groupBy":"game"}),
        json!({"groupBy":"currency","groupOffset":1,"groupLimit":1}),
        json!({"groupBy":"site","game":"NLHE"}),
        json!({"groupBy":"format","currency":"EUR"}),
        json!({"groupBy":"tournament","currency":"unknown"}),
        json!({"groupBy":"game","groupLimit":1}),
    ] {
        let mut generic = base.clone();
        generic["all"] = json!([{}]);
        let report = |filter: Value| {
            let filter: StudyFilter = serde_json::from_value(filter).unwrap();
            serde_json::to_value(db.study_report(&filter).unwrap()).unwrap()
        };
        assert_eq!(report(base), report(generic));
    }
}

#[test]
fn equivalent_after_duplicate_legacy_backfill_migration_mutation_and_restore() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sesion.txt");
    let db_path = dir.path().join("datos.sqlite3");
    let mut lib = Library::open(&db_path).unwrap();
    let mut hands = SESSION.to_owned();
    hands.push_str("\n\n");
    hands.push_str(
        &SESSION
            .replace("7000000000", "7200000000")
            .replace("USD", "EUR"),
    );
    std::fs::write(&file, hands).unwrap();
    assert_eq!(
        lib.import_paths(std::slice::from_ref(&file)).unwrap().added,
        8
    );
    assert_eq!(
        lib.import_paths(std::slice::from_ref(&file))
            .unwrap()
            .duplicates,
        8
    );
    equivalent(&lib);
    let backup = lib.backup_to(dir.path()).unwrap();
    drop(lib);
    let db = Connection::open(&db_path).unwrap();
    db.execute(
        "DELETE FROM hero_study WHERE hand_id=(SELECT MIN(hand_id) FROM hero_study)",
        [],
    )
    .unwrap();
    db.execute_batch("DROP TRIGGER study_fact_insert_v1;")
        .unwrap();
    drop(db);
    let mut lib = Library::open(&db_path).unwrap();
    equivalent(&lib);
    let all: StudyFilter = serde_json::from_value(json!({"groupBy":"game"})).unwrap();
    assert_eq!(lib.study_report(&all).unwrap().legacy_hands, 1);
    lib.import_paths(std::slice::from_ref(&file)).unwrap();
    assert_eq!(lib.study_report(&all).unwrap().legacy_hands, 0);
    equivalent(&lib);
    let db = Connection::open(&db_path).unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=ON;
        DELETE FROM hands WHERE id=(SELECT MIN(id) FROM hands);
        UPDATE hands SET result=result+3 WHERE id=(SELECT MIN(id) FROM hands);
        UPDATE hero_study SET currency='CHF' WHERE hand_id=(SELECT MIN(hand_id) FROM hero_study);",
    )
    .unwrap();
    assert_eq!(lib.study_report(&all).unwrap().hands, 7);
    equivalent(&lib);
    drop(db);
    lib.restore_from(Path::new(&backup.file)).unwrap();
    assert_eq!(lib.study_report(&all).unwrap().hands, 8);
    equivalent(&lib);
}
