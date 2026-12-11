use aisuited::{Library, library::marcas::Status};

#[test]
fn keeps_different_actions_notes_and_review_state_after_reopening() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("example.txt");
    std::fs::write(
        &path,
        include_bytes!("../../qa/fixtures/sesion-sintetica.txt"),
    )
    .unwrap();
    let mut db = Library::open_profile(tmp.path()).unwrap();
    db.import_paths(&[path]).unwrap();
    let hands = db.list_hands(false, None, None).unwrap();
    db.save_mark(&hands[0].id, 1).unwrap();
    db.save_mark(&hands[1].id, 3).unwrap();
    db.update_review(
        &hands[1].id,
        3,
        "Revisar",
        "¿Qué representa el call?",
        Status::Later,
    )
    .unwrap();
    assert_eq!(db.resume_mark().unwrap().unwrap().id, hands[0].id);
    db.update_review(&hands[0].id, 1, "Preflop", "", Status::Reviewed)
        .unwrap();
    drop(db);
    let db = Library::open_profile(tmp.path()).unwrap();
    let p = db.review_marks(0, 10).unwrap();
    assert_eq!((p.pending, p.total), (1, 2));
    assert_eq!(p.items[0].note, "¿Qué representa el call?");
    assert_eq!(db.resume_mark().unwrap().unwrap().step, 3);
    db.update_review(&hands[1].id, 3, "", "", Status::Reviewed)
        .unwrap();
    assert!(db.resume_mark().unwrap().is_none());
}
