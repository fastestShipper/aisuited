use aisuited::{Library, library::analisis::StudyFilter};

#[test]
fn curve_separates_units_and_retains_hands_for_drilldown() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original.txt");
    let t = include_str!("../../qa/fixtures/sesion-sintetica.txt");
    std::fs::write(&path, t).unwrap();
    let mut db = Library::open_profile(dir.path()).unwrap();
    assert_eq!(
        db.result_graph(&StudyFilter::default()).unwrap().kind,
        "empty"
    );
    db.import_paths(std::slice::from_ref(&path)).unwrap();
    let graph = db.result_graph(&StudyFilter::default()).unwrap();
    assert_eq!((graph.kind, graph.unit.as_str()), ("data", "USD"));
    let whole_period = serde_json::from_value(serde_json::json!({"from":0})).unwrap();
    assert_eq!(
        serde_json::to_value(&graph).unwrap(),
        serde_json::to_value(db.result_graph(&whole_period).unwrap()).unwrap()
    );
    let cash_usd = serde_json::from_value(serde_json::json!({"format":"cash","currency":"USD"})).unwrap();
    assert_eq!(
        serde_json::to_value(&graph).unwrap(),
        serde_json::to_value(db.result_graph(&cash_usd).unwrap()).unwrap()
    );
    let point = &graph.points[0];
    assert_eq!((point.hands, point.net), (4, 0.0));
    assert_eq!((point.covered, point.sampled, point.adjusted), (4, 0, Some(point.net)));
    let interval =
        serde_json::from_value(serde_json::json!({"from":point.from,"to":point.to})).unwrap();
    assert_eq!(db.study_count(&interval).unwrap(), 4);
    std::fs::write(
        &path,
        t.replace("70000000000", "80000000000")
            .replace("USD", "EUR")
            .replace('$', "€"),
    )
    .unwrap();
    assert_eq!(db.import_paths(&[path]).unwrap().added, 4);
    assert_eq!(
        db.result_graph(&StudyFilter::default()).unwrap().kind,
        "choose"
    );
    assert_eq!(db.result_graph(&cash_usd).unwrap().points[0].hands, 4);
    assert_eq!(
        db.result_graph(&serde_json::from_value(serde_json::json!({"currency":"EUR"})).unwrap())
            .unwrap()
            .unit,
        "EUR"
    );
}

#[test]
fn all_in_line_continues_past_hands_that_cannot_be_adjusted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original.txt");
    std::fs::write(&path, include_str!("../../qa/fixtures/sesion-sintetica.txt")).unwrap();
    let db_path = dir.path().join("estudio.sqlite3");
    let mut db = Library::open(&db_path).unwrap();
    db.import_paths(&[path]).unwrap();
    // Una mano sin ajuste posible (por ejemplo, PLO5 o un seguro de GG) suma su
    // resultado real; antes cortaba la línea y el KPI quedaba en «—».
    let raw = rusqlite::Connection::open(&db_path).unwrap();
    raw.execute(
        "UPDATE hero_allin_ev SET status=3 WHERE hand_id=(SELECT id FROM hands ORDER BY played_at LIMIT 1)",
        [],
    )
    .unwrap();
    let graph = db.result_graph(&StudyFilter::default()).unwrap();
    let last = graph.points.last().unwrap();
    assert_eq!(graph.points.iter().map(|p| p.covered).sum::<u64>(), 3);
    assert_eq!(last.adjusted, Some(last.net));
    // Sin ninguna mano evaluada (biblioteca anterior al ajuste) no hay línea.
    raw.execute("DELETE FROM hero_allin_ev", []).unwrap();
    let legacy = db.result_graph(&StudyFilter::default()).unwrap();
    assert!(legacy.points.iter().all(|p| p.adjusted.is_none() && p.covered == 0));
}

#[test]
fn excluding_a_stat_keeps_legacy_hands_without_study_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original.txt");
    std::fs::write(&path, include_str!("../../qa/fixtures/sesion-sintetica.txt")).unwrap();
    let db_path = dir.path().join("estudio.sqlite3");
    let mut db = Library::open(&db_path).unwrap();
    db.import_paths(&[path]).unwrap();
    // Una mano del primer hito no tiene fila de estudio.
    rusqlite::Connection::open(&db_path)
        .unwrap()
        .execute("DELETE FROM hero_study WHERE hand_id=(SELECT id FROM hands ORDER BY played_at LIMIT 1)", [])
        .unwrap();
    let filter = |value: serde_json::Value| -> StudyFilter { serde_json::from_value(value).unwrap() };
    let all = db.study_count(&StudyFilter::default()).unwrap();
    let vpip = db.study_count(&filter(serde_json::json!({"stat":"vpip"}))).unwrap();
    let rest = db.study_count(&filter(serde_json::json!({"exclude":[{"stat":"vpip"}]}))).unwrap();
    assert_eq!((all, vpip + rest), (4, 4));
}
