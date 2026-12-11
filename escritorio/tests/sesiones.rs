use aisuited::{Library, library::analisis::StudyFilter};
use std::{fs, path::Path};

const SAMPLE: &str = include_str!("../../qa/fixtures/sesion-sintetica.txt");
const TOUR: &str = include_str!("fixtures/pko-personal.txt");

fn cash(id: u32, time: &str) -> String {
    SAMPLE
        .split("\n\n")
        .next()
        .unwrap()
        .replace("700000000001", &id.to_string())
        .replace("12:01:00", time)
}

fn import(db: &mut Library, file: &Path, hands: &[String]) {
    fs::write(file, hands.join("\n\n")).unwrap();
    assert_eq!(
        db.import_paths(&[file.to_owned()]).unwrap().added,
        hands.len()
    );
}

#[test]
fn late_files_bridge_cash_sessions_and_survive_reopening_without_duplicate_hands() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let source = dir.path().join("history.txt");
    let mut db = Library::open(&path).unwrap();
    import(
        &mut db,
        &source,
        &[cash(8001, "10:00:00"), cash(8002, "11:00:00")],
    );
    assert_eq!(db.study_sessions(None, None).unwrap().len(), 2);
    import(&mut db, &source, &[cash(8003, "10:30:00")]);
    assert_eq!(
        db.import_paths(std::slice::from_ref(&source))
            .unwrap()
            .duplicates,
        1
    );
    let get = |db: &Library| {
        let mut groups = db.study_sessions(None, None).unwrap();
        assert_eq!(groups.len(), 1);
        let group = groups.pop().unwrap();
        assert_eq!(group.result, Some(-9.0));
        assert_eq!(group.hands, 3);
        assert_eq!(group.to - group.from, 3601);
        assert_eq!(db.study_count(&group.filter).unwrap(), 3);
        group
    };
    let expected = get(&db);
    drop(db);
    // Reproduce una biblioteca de la tanda previa sin índice de sesiones.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("DROP TABLE study_sessions", [])
        .unwrap();
    let migrated = get(&Library::open(&path).unwrap());
    assert_eq!(migrated.from, expected.from);
}

#[test]
fn rows_are_paginated_including_tournaments_that_span_more_than_one_day() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Library::open(&dir.path().join("db")).unwrap();
    let source = dir.path().join("history.txt");
    import(
        &mut db,
        &source,
        &[
            TOUR.to_owned(),
            TOUR.replace("260000000102", "260000000103")
                .replace("2026/11/04", "2026/11/06"),
            TOUR.replace("260000000102", "260000000104")
                .replace("8001", "8002"),
            cash(8010, "10:00:00"),
        ],
    );
    let groups = db.study_sessions(None, None).unwrap();
    assert_eq!(groups.len(), 3);
    for (offset, row) in groups.iter().enumerate() {
        assert_eq!(
            db.study_sessions(Some(offset as u32), Some(1)).unwrap()[0].hands,
            row.hands
        );
        assert_eq!(db.study_count(&row.filter).unwrap(), row.hands);
    }
    let tour = groups.iter().find(|g| g.tournament == "8001").unwrap();
    assert_eq!(tour.hands, 2);
    assert_eq!(tour.currency, "chips");
    assert!(tour.to - tour.from > 86400);
}

#[test]
fn selected_hands_keep_chronological_order_across_pages() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Library::open(&dir.path().join("db")).unwrap();
    let many: Vec<_> = (10000..10205).map(|id| cash(id, "10:00:00")).collect();
    import(&mut db, &dir.path().join("many.txt"), &many);
    let group = &db.study_sessions(None, None).unwrap()[0];
    assert_eq!(group.hands, 205);
    let first = db.study_hands(&group.filter, None, Some(100)).unwrap();
    let second = db.study_hands(&group.filter, Some(100), Some(100)).unwrap();
    let last = db.study_hands(&group.filter, Some(200), Some(100)).unwrap();
    assert_eq!((first.len(), second.len(), last.len()), (100, 100, 5));
    let ids = vec![
        last[4].id.clone(),
        first[1].id.clone(),
        second[0].id.clone(),
    ];
    let filter = StudyFilter {
        hand_ids: Some(ids.clone()),
        ..StudyFilter::default()
    };
    let selected = db.study_hands(&filter, None, None).unwrap();
    assert_eq!(
        selected.iter().map(|h| &h.id).collect::<Vec<_>>(),
        vec![&ids[1], &ids[2], &ids[0]]
    );
    let empty = StudyFilter {
        hand_ids: Some(vec![]),
        ..StudyFilter::default()
    };
    assert_eq!(db.study_count(&empty).unwrap(), 0);
}
