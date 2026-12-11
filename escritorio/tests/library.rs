use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use aisuited::{ImportCounts, Library, Mark};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const NLHE: &str = include_str!("fixtures/river-nlhe.txt");
const PLO4: &str = include_str!("fixtures/side-pot-plo4.txt");

fn counts(result: ImportCounts) -> (usize, usize, usize, usize) {
    assert_eq!(result.issues.is_empty(), result.skipped == 0);
    (result.added, result.duplicates, result.skipped, result.summaries)
}

fn write_file(directory: &Path, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
    let path = directory.join(name);
    fs::write(&path, content).unwrap();
    path
}

fn zip(contents: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for &(name, content) in contents {
        writer.start_file(name, options).unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn imports_chronologically_and_excludes_a_losing_side_pot_winner() {
    let directory = tempfile::tempdir().unwrap();
    let session = write_file(directory.path(), "sesion.txt", format!("{PLO4}\n{NLHE}"));
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    assert_eq!(
        counts(library.import_paths(std::slice::from_ref(&session)).unwrap()),
        (2, 0, 0, 0),
    );
    let all = library.list_hands(false, None, None).unwrap();
    assert_eq!(all.iter().map(|hand| hand.game.as_str()).collect::<Vec<_>>(), ["NLHE", "PLO4"]);
    assert_eq!(all.iter().map(|hand| hand.result).collect::<Vec<_>>(), [-2.25, -1.5]);
    assert_eq!(all[0].hero_cards, ["As", "Kd"]);
    assert_eq!(all[1].hero_cards, ["As", "Kd", "Qh", "Jc"]);

    let filtered = library.list_hands(true, None, None).unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, all[0].id);
    let hand = library.get_hand(&filtered[0].id).unwrap();
    assert_eq!(hand.hero, "Jugador Demo");
    assert_eq!(hand.seats.len(), 2);
    for step in &hand.steps {
        let expected_board = match step.street.as_str() {
            "preflop" => 0,
            "flop" => 3,
            "turn" => 4,
            "river" => 5,
            _ => panic!("calle no reconocida"),
        };
        assert_eq!(step.board.len(), expected_board);
    }
    let river_call = hand.steps.iter().find(|step| {
        step.street == "river" && step.actor == "Jugador Demo" && step.action == "Iguala"
    }).unwrap();
    assert_eq!(river_call.amount, 1.25);
    assert_eq!(river_call.pot, 4.50);
    assert_eq!(hand.steps.last().unwrap().pot, 0.0);
}

#[test]
fn excludes_splits_and_includes_plo4_river_losses() {
    let directory = tempfile::tempdir().unwrap();
    let split_nlhe = NLHE
        .replace("#810001", "#810003")
        .replace("Rival Demo collected $4.50 from pot", "Jugador Demo collected $2.00 from pot\nRival Demo collected $2.00 from pot")
        .replace("Rake $0.00", "Rake $0.50")
        .replace("mucks hand", "shows [As Kd]")
        .replace("Qs Qd", "Ah Ks")
        .replace("won ($4.50) with a pair of Queens", "won ($2.00)");
    let loss_plo = PLO4
        .replace("\r\n", "\n")
        .replace("#810002", "#810004")
        .replace("Jugador Demo collected $1.00 from side pot\nRival Demo collected $1.00 from side pot", "Rival Demo collected $2.00 from side pot")
        .replace("Ah Ks Qd Jh", "Ah Ks Qd 9s");
    let session_text = format!("{split_nlhe}\n{loss_plo}").replace("\r\n", "\n").replace('\n', "\r\n");
    let session = write_file(directory.path(), "sesion.txt", session_text);
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    assert_eq!(library.import_paths(&[session]).unwrap().added, 2);
    assert_eq!(library.list_hands(false, None, None).unwrap()[0].result, -0.25);
    let filtered = library.list_hands(true, None, None).unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].game, "PLO4");
    assert_eq!(filtered[0].result, -2.5);
}

#[test]
fn deduplicates_nested_zip_and_keeps_mark_after_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("study.sqlite3");
    let session = write_file(directory.path(), "sesion.txt", NLHE);
    let nested_zip = zip(&[("omaha.txt", PLO4.as_bytes())]);
    let session_zip = write_file(directory.path(), "sesion.zip", zip(&[
        ("holdem.txt", NLHE.as_bytes()),
        ("sesion-anidada.zip", &nested_zip),
        ("invalido.zip", b"no es un zip"),
    ]));
    let mark = {
        let mut library = Library::open(&database).unwrap();
        assert_eq!(library.resume_mark().unwrap(), None);
        assert_eq!(
            counts(library.import_paths(&[session, session_zip.clone()]).unwrap()),
            (2, 1, 1, 0),
        );
        let id = library.list_hands(true, None, None).unwrap().pop().unwrap().id;
        library.save_mark(&id, 6).unwrap();
        assert!(library.save_mark(&id, 999).is_err());
        assert!(library.save_mark("desconocida", 0).is_err());
        Mark { id, step: 6 }
    };
    let mut reopened = Library::open(&database).unwrap();
    assert_eq!(reopened.resume_mark().unwrap(), Some(mark.clone()));
    assert_eq!(reopened.get_hand(&mark.id).unwrap().id, mark.id);
    assert_eq!(
        counts(reopened.import_paths(&[session_zip]).unwrap()),
        (0, 2, 1, 0),
    );
    assert_eq!(reopened.resume_mark().unwrap(), Some(mark));
}

#[test]
fn skips_hands_without_completion_personal_cards_or_supported_game() {
    let directory = tempfile::tempdir().unwrap();
    let truncated = NLHE.split("*** SUMMARY ***").next().unwrap();
    let missing_award = NLHE.lines()
        .filter(|line| !line.contains("collected") && !line.contains(" and won "))
        .collect::<Vec<_>>().join("\n").replace("#810001", "#810005");
    let missing_hero = NLHE.lines()
        .filter(|line| !line.starts_with("Dealt to"))
        .collect::<Vec<_>>().join("\n").replace("#810001", "#810006");
    let unsupported = PLO4.replace("Omaha Pot Limit", "Omaha No Limit");
    let session = write_file(directory.path(), "sesion.txt", format!("{truncated}\n{missing_award}\n{missing_hero}\n{unsupported}"));
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    assert_eq!(counts(library.import_paths(&[session]).unwrap()), (0, 0, 4, 0));
    assert!(library.list_hands(false, None, None).unwrap().is_empty());
}

#[test]
fn returns_uncalled_bets_before_showing_the_payout() {
    let directory = tempfile::tempdir().unwrap();
    let before_flop = NLHE.split("*** FLOP ***").next().unwrap();
    let uncalled = format!("{before_flop}*** FLOP *** [2c 3h 7d]\nRival Demo: bets $1.25\nJugador Demo: folds\nUncalled bet ($1.25) returned to Rival Demo\nRival Demo collected $2.00 from pot\n*** SUMMARY ***\nTotal pot $2.00 | Rake $0.00\n");
    let session = write_file(directory.path(), "sesion.txt", uncalled);
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    assert_eq!(library.import_paths(&[session]).unwrap().added, 1);
    assert!(library.list_hands(true, None, None).unwrap().is_empty());
    let id = library.list_hands(false, None, None).unwrap().pop().unwrap().id;
    let replay = library.get_hand(&id).unwrap();
    let refund = replay.steps.iter().find(|step| step.action == "Recupera la apuesta no igualada").unwrap();
    assert_eq!(refund.actor, "Rival Demo");
    assert_eq!(refund.amount, 1.25);
    assert_eq!(refund.pot, 2.0);
}

#[test]
fn refuses_an_archive_entry_that_exceeds_the_expansion_ratio() {
    let directory = tempfile::tempdir().unwrap();
    let text = " ".repeat(2 << 20);
    let archive = write_file(directory.path(), "sesion.zip", zip(&[
        ("entrada-larga.txt", text.as_bytes()),
        ("holdem.txt", NLHE.as_bytes()),
    ]));
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    assert_eq!(counts(library.import_paths(&[archive]).unwrap()), (1, 0, 1, 0));
}

#[test]
fn paginates_in_stable_order() {
    let directory = tempfile::tempdir().unwrap();
    let session = write_file(directory.path(), "sesion.txt", format!("{PLO4}\n{NLHE}"));
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    library.import_paths(&[session]).unwrap();
    let first = library.list_hands(false, Some(0), Some(1)).unwrap();
    let second = library.list_hands(false, Some(1), Some(1)).unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert_eq!(first[0].game, "NLHE");
    assert_eq!(second[0].game, "PLO4");
    assert!(library.list_hands(false, Some(2), Some(1)).unwrap().is_empty());
    assert!(library.list_hands(true, Some(1), Some(1)).unwrap().is_empty());
}

#[test]
fn rolls_back_the_entire_batch_if_a_different_hero_is_recognized() {
    let directory = tempfile::tempdir().unwrap();
    let own = write_file(directory.path(), "propia.txt", NLHE);
    let other = PLO4.replace("Jugador Demo", "Otra Cuenta Demo");
    let valid_plo = PLO4.replace("#810002", "#810007");
    let mixed = write_file(directory.path(), "mezclada.txt", format!("{valid_plo}\n{other}"));
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    library.import_paths(&[own]).unwrap();
    assert_eq!(
        library.import_paths(&[mixed]).unwrap_err().to_string(),
        aisuited::library::IDENTITY_MISMATCH,
    );
    let hands = library.list_hands(false, None, None).unwrap();
    assert_eq!(hands.len(), 1);
    assert_eq!(hands[0].game, "NLHE");
}

#[cfg(unix)]
#[test]
fn opens_and_reopens_the_library_with_private_unix_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let profile = directory.path().join("profile");
    let database = profile.join("biblioteca.sqlite3");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let mut library = Library::open_profile(&profile).unwrap();
    assert_eq!(mode(&profile), 0o700);
    assert_eq!(mode(&database), 0o600);

    let session = write_file(directory.path(), "propia.txt", NLHE);
    library.import_paths(&[session]).unwrap();
    drop(library);
    fs::set_permissions(&profile, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&database, fs::Permissions::from_mode(0o644)).unwrap();

    let reopened = Library::open_profile(&profile).unwrap();
    assert_eq!(mode(&profile), 0o700);
    assert_eq!(mode(&database), 0o600);
    assert_eq!(reopened.list_hands(false, None, None).unwrap().len(), 1);
}

#[test]
fn keeps_legacy_text_and_writes_smaller_blobs_in_the_same_database() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("study.sqlite3");
    let old_db = rusqlite::Connection::open(&database).unwrap();
    old_db.execute_batch(
        "CREATE TABLE hands (
            id TEXT PRIMARY KEY, played_at INTEGER NOT NULL, game TEXT NOT NULL,
            hero TEXT NOT NULL, hero_cards TEXT NOT NULL, result REAL NOT NULL,
            river_call_lost INTEGER NOT NULL, step_count INTEGER NOT NULL,
            replay TEXT NOT NULL
        );",
    ).unwrap();

    let mut library = Library::open(&database).unwrap();
    let session = write_file(directory.path(), "propia.txt", format!("{NLHE}\n{PLO4}"));
    assert_eq!(library.import_paths(&[session]).unwrap().added, 2);
    let hands = library.list_hands(false, None, None).unwrap();
    let legacy = &hands[0].id;
    let compressed = &hands[1].id;
    let legacy_json = serde_json::to_string(&library.get_hand(legacy).unwrap()).unwrap();
    let compressed_json = serde_json::to_string(&library.get_hand(compressed).unwrap()).unwrap();
    old_db.execute(
        "UPDATE hands SET replay = ?1 WHERE id = ?2",
        rusqlite::params![legacy_json, legacy],
    ).unwrap();
    let storage_type = |id: &str| {
        old_db.query_row(
            "SELECT typeof(replay), length(CAST(replay AS BLOB)) FROM hands WHERE id = ?1",
            [id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        ).unwrap()
    };
    assert_eq!(storage_type(legacy), ("text".to_owned(), legacy_json.len() as i64));
    let (kind, bytes) = storage_type(compressed);
    assert_eq!(kind, "blob");
    assert!(bytes < compressed_json.len() as i64);
    library.save_mark(legacy, 6).unwrap();
    drop(library);
    drop(old_db);

    let reopened = Library::open(&database).unwrap();
    assert_eq!(serde_json::to_string(&reopened.get_hand(legacy).unwrap()).unwrap(), legacy_json);
    assert_eq!(serde_json::to_string(&reopened.get_hand(compressed).unwrap()).unwrap(), compressed_json);
    assert_eq!(reopened.list_hands(true, None, None).unwrap()[0].id, *legacy);
    assert_eq!(reopened.resume_mark().unwrap().unwrap().id, *legacy);
}

#[test]
fn rejects_a_corrupt_replay_size_without_affecting_list_or_mark() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("study.sqlite3");
    let session = write_file(directory.path(), "propia.txt", NLHE);
    let mut library = Library::open(&database).unwrap();
    library.import_paths(&[session]).unwrap();
    let id = library.list_hands(true, None, None).unwrap().remove(0).id;
    library.save_mark(&id, 1).unwrap();

    let connection = rusqlite::Connection::open(&database).unwrap();
    let compressed: Vec<u8> = connection.query_row(
        "SELECT replay FROM hands WHERE id = ?1", [&id], |row| row.get(0),
    ).unwrap();
    for declared in [1_u32, (64 << 20) + 1] {
        let mut invalid = compressed.clone();
        invalid[..4].copy_from_slice(&declared.to_le_bytes());
        connection.execute(
            "UPDATE hands SET replay = ?1 WHERE id = ?2",
            rusqlite::params![invalid, id],
        ).unwrap();
        assert!(library.get_hand(&id).is_err());
        assert_eq!(library.list_hands(true, None, None).unwrap()[0].id, id);
        assert_eq!(library.resume_mark().unwrap(), Some(Mark { id: id.clone(), step: 1 }));
    }
}

#[test]
fn imports_synthetic_gg_nlhe_and_plo4_for_river_review() {
    let directory = tempfile::tempdir().unwrap();
    let session = write_file(
        directory.path(),
        "GG20261208-1500 - Prueba sintetica.txt",
        include_str!("fixtures/gg-cash-nlhe-plo4.txt"),
    );
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    assert_eq!(
        counts(library.import_paths(&[session]).unwrap()),
        (2, 0, 0, 0),
    );

    let hands = library.list_hands(false, None, None).unwrap();
    assert_eq!(hands[0].game, "NLHE");
    assert_eq!(hands[0].hero_cards, ["As", "Qs"]);
    assert_eq!(hands[0].result, -0.95);
    assert_eq!(hands[1].game, "PLO4");
    assert_eq!(hands[1].hero_cards, ["Ad", "Ac", "Kh", "Kc"]);
    assert_eq!(hands[1].result, 0.37);

    let filtered = library.list_hands(true, None, None).unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, hands[0].id);

    for (hand, river_amount, river_pot, river_card) in [
        (&hands[0], 0.40, 1.90, "Jd"),
        (&hands[1], 0.20, 0.80, "Qs"),
    ] {
        let replay = library.get_hand(&hand.id).unwrap();
        assert_eq!(replay.hero, "Hero");
        assert_eq!(replay.hero_cards, hand.hero_cards);
        let preflop = replay.steps.iter().find(|step| step.street == "preflop").unwrap();
        let flop = replay.steps.iter().find(|step| step.street == "flop").unwrap();
        let turn = replay.steps.iter().find(|step| step.street == "turn").unwrap();
        assert!(preflop.board.is_empty());
        assert_eq!(flop.board.len(), 3);
        assert_eq!(turn.board.len(), 4);

        let call = replay.steps.iter().find(|step| {
            step.street == "river" && step.actor == "Hero" && step.action == "Iguala"
        }).unwrap();
        assert_eq!(call.amount, river_amount);
        assert_eq!(call.pot, river_pot);
        assert_eq!(call.board.len(), 5);
        assert_eq!(call.board.last().unwrap(), river_card);
    }
}

#[test]
fn macos_metadata_in_zips_and_folders_is_not_reported_as_an_unknown_format() {
    // Finder añade __MACOSX/._nombre al comprimir y deja ._nombre en discos externos.
    let directory = tempfile::tempdir().unwrap();
    let apple = b"\x00\x05\x16\x07\x00\x02\x00\x00Mac OS X        ".as_slice();
    let archive = write_file(
        directory.path(),
        "sesion.zip",
        zip(&[("sesion.txt", NLHE.as_bytes()), ("__MACOSX/._sesion.txt", apple), ("._otra.txt", apple)]),
    );
    let mut library = Library::open(&directory.path().join("study.sqlite3")).unwrap();
    let imported = library.import_paths(std::slice::from_ref(&archive)).unwrap();
    assert_eq!((imported.added, imported.skipped), (1, 0), "{:?}", imported.issues);
    let folder = directory.path().join("disco");
    fs::create_dir(&folder).unwrap();
    write_file(&folder, "._sesion.txt", apple);
    let again = library.import_paths(&[folder]).unwrap();
    assert_eq!((again.added, again.skipped), (0, 0), "{:?}", again.issues);
}
