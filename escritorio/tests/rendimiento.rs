use aisuited::Library;
use serde_json::json;
use std::fmt::Write as _;
use std::fs;
use std::time::{Duration, Instant};

const SESSION: &str = include_str!("../../qa/fixtures/sesion-sintetica.txt");

#[test]
#[ignore = "ensayo de capacidad sobre manos sintéticas"]
fn biblioteca_personal_sintetica() {
    let volume = std::env::var("AISUITED_MANOS_PRUEBA")
        .ok()
        .map(|value| value.parse::<usize>().expect("cantidad de manos"))
        .unwrap_or(100_000);
    assert!((1_000..=1_000_000).contains(&volume) && volume % 1_000 == 0);
    let template: Vec<_> = SESSION.split("PokerStars Hand #").skip(1)
        .map(|hand| hand.split_once(':').unwrap().1.trim_end()).collect();
    assert_eq!(template.len(), 4);

    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("sesion.txt");
    // Optionally retain a new synthetic database for the native desktop measurements.
    let retained = std::env::var_os("AISUITED_BIBLIOTECA_PRUEBA").map(std::path::PathBuf::from);
    let db = retained.unwrap_or_else(|| temp.path().join("biblioteca.sqlite3"));
    fs::OpenOptions::new().write(true).create_new(true).open(&db).unwrap();
    let mut library = Library::open(&db).unwrap();
    let mut importing = Duration::ZERO;
    let mut last_batch = String::new();
    for first in (0..volume).step_by(1_000) {
        last_batch.clear();
        for index in first..first + 1_000 {
            writeln!(last_batch, "PokerStars Hand #{}:{}\n", 700_000_000_001_u64 + index as u64, template[index % 4]).unwrap();
        }
        fs::write(&input, &last_batch).unwrap();
        let start = Instant::now();
        let count = library.import_paths(std::slice::from_ref(&input)).unwrap();
        importing += start.elapsed();
        assert_eq!((count.added,count.duplicates,count.skipped), (1_000,0,0));
    }
    let start = Instant::now();
    let duplicates = library.import_paths(std::slice::from_ref(&input)).unwrap();
    let duplicate_seconds = start.elapsed().as_secs_f64();
    assert_eq!((duplicates.added, duplicates.duplicates, duplicates.skipped), (0,1_000,0));
    drop(library);

    let start = Instant::now();
    let library = Library::open(&db).unwrap();
    let first = library.list_hands(false, None, None).unwrap();
    let reopen_ms = start.elapsed().as_secs_f64()*1_000.0;
    assert_eq!(first.len(),100);
    assert_eq!(library.list_hands(true,Some((volume/2) as u32),Some(1)).unwrap().len(),0);
    assert_eq!(library.list_hands(true,Some((volume/2-1) as u32),Some(1)).unwrap().len(),1);
    let mut pages = vec![];
    let mut hands = vec![];
    for _ in 0..100 {
        let start = Instant::now();
        let filtered = library.list_hands(true,None,None).unwrap();
        pages.push(start.elapsed().as_micros());
        let start = Instant::now();
        let replay = library.get_hand(&filtered[0].id).unwrap();
        hands.push(start.elapsed().as_micros());
        assert!(!replay.steps.is_empty());
    }
    pages.sort_unstable();
    hands.sort_unstable();
    let filter = serde_json::from_value(serde_json::json!({"groupBy":"game"})).unwrap();
    let start = Instant::now();
    let analysis = library.study_report(&filter).unwrap();
    let summary_ms = start.elapsed().as_secs_f64() * 1_000.0;
    assert_eq!(analysis.hands, volume as u64);
    assert_eq!(analysis.groups.len(), 2);
    let vpip = analysis.stats.iter().find(|metric| metric.id == "vpip").unwrap();
    assert_eq!((vpip.cases, vpip.opportunities), (volume as u64, volume as u64));
    let data = json!({
        "ms_resumen_personal_por_modalidad":summary_ms,"estadisticas":analysis.stats.len(),
        "manos_sinteticas":volume, "coincidencias_filtro":volume/2,
        "segundos_importar":importing.as_secs_f64(),
        "manos_por_segundo":volume as f64/importing.as_secs_f64(),
        "segundos_reimportar_1000":duplicate_seconds,
        "bytes_sqlite":fs::metadata(&db).unwrap().len(),
        "ms_reabrir_y_leer_100":reopen_ms,
        "ms_filtro_motor_p95":pages[94] as f64/1_000.0,
        "ms_leer_replay_motor_p95":hands[94] as f64/1_000.0
    });
    let report = serde_json::to_string_pretty(&data).unwrap();
    println!("{report}");
    if let Some(out) = std::env::var_os("AISUITED_METRICAS_JSON") {
        fs::write(out, report+"\n").unwrap();
    }
}

/// Mide el recálculo de las estadísticas al abrir una biblioteca de la versión anterior.
/// `AISUITED_RECALCULO_BIBLIOTECA` es la base de partida (no se modifica: se trabaja en una
/// copia) o una carpeta de historiales, que se importa antes en una base nueva. Con `AISUITED_RECALCULO_MODO=anterior` se le quitan la versión y los datos
/// complementarios, como a una biblioteca de la 0.3.0 (camino de las manos antiguas); con
/// `reescribir`, se conserva todo y se cambia la fila de estudio de todas las manos, el peor caso
/// de escritura de un cambio de definición.
#[test]
#[ignore = "ensayo de capacidad sobre una biblioteca existente"]
fn recalculo_al_abrir_una_biblioteca_anterior() {
    let source = std::path::PathBuf::from(std::env::var_os("AISUITED_RECALCULO_BIBLIOTECA").expect("base"));
    let mode = std::env::var("AISUITED_RECALCULO_MODO").unwrap_or_else(|_| "anterior".into());
    let temp = tempfile::tempdir_in(source.parent().unwrap()).unwrap();
    let db = temp.path().join("biblioteca.sqlite3");
    if source.is_dir() {
        let mut library = Library::open(&db).unwrap();
        assert!(library.import_paths(&[source.clone()]).unwrap().added > 0);
    } else {
        fs::copy(&source, &db).unwrap();
    }
    // Una base de la 0.2.x se abre primero para migrarla; en ambos modos se parte de un
    // recálculo pendiente con la versión 0.
    drop(Library::open(&db).unwrap());
    let raw = rusqlite::Connection::open(&db).unwrap();
    let start = Instant::now();
    match mode.as_str() {
        "anterior" => raw
            .execute_batch(
                "DROP TABLE hand_extras; DROP TABLE derived_progress; DROP TABLE derived_kept;
                 DELETE FROM library_migrations WHERE name GLOB 'definiciones-*';",
            )
            .unwrap(),
        "reescribir" => raw
            .execute_batch(
                "UPDATE hero_study SET opportunities=opportunities&~1,cases=cases&~1;
                 DELETE FROM library_migrations WHERE name GLOB 'definiciones-*';",
            )
            .unwrap(),
        other => panic!("modo desconocido: {other}"),
    }
    let preparation = start.elapsed().as_secs_f64();
    drop(raw);
    let start = Instant::now();
    let mut library = Library::open(&db).unwrap();
    let open_ms = start.elapsed().as_secs_f64() * 1_000.0;
    let pending = library.recalc_status().unwrap();
    assert!(pending.pending);
    // Como la ventana: lotes de 200 ms y lo más lento de cada uno.
    let start = Instant::now();
    let mut slowest = Duration::ZERO;
    let mut batches = 0;
    let status = loop {
        let batch = Instant::now();
        let status = library.recalc_step(Duration::from_millis(200)).unwrap();
        slowest = slowest.max(batch.elapsed());
        batches += 1;
        if !status.pending {
            break status;
        }
    };
    let seconds = start.elapsed().as_secs_f64();
    drop(library);
    // Manos que no se pudieron rehacer con lo guardado (conservan su cálculo).
    let without: i64 = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM derived_kept", [], |r| r.get(0))
        .unwrap();
    let data = json!({
        "sin_reconstruir": without,
        "modo": mode, "manos": pending.total, "revisadas": status.done,
        "actualizadas": status.updated, "conservan_calculo_anterior": status.kept,
        "segundos_preparar_prueba": preparation, "ms_abrir": open_ms,
        "segundos_recalculo": seconds, "manos_por_segundo": status.done as f64 / seconds,
        "lotes": batches, "ms_lote_mas_largo": slowest.as_secs_f64() * 1_000.0,
        "bytes_sqlite": fs::metadata(&db).unwrap().len(),
    });
    let report = serde_json::to_string_pretty(&data).unwrap();
    println!("{report}");
    if let Some(out) = std::env::var_os("AISUITED_METRICAS_JSON") {
        fs::write(out, report + "\n").unwrap();
    }
}
