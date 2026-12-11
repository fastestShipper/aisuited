use aisuited::Library;
use aisuited::library::analisis::{StudyFilter, StudyReport};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

const SESSION: &str = include_str!("../../qa/fixtures/sesion-sintetica.txt");
const FIRST: &str = include_str!("fixtures/river-nlhe.txt");

fn filter(v: Value) -> StudyFilter {
    serde_json::from_value(v).unwrap()
}

fn fixture(content: &str) -> (tempfile::TempDir, Library, PathBuf) {
    let profile = tempfile::tempdir().unwrap();
    let path = profile.path().join("sesion.txt");
    fs::write(&path, content).unwrap();
    let mut db = Library::open(&profile.path().join("test.sqlite3")).unwrap();
    assert!(db.import_paths(std::slice::from_ref(&path)).unwrap().added > 0);
    (profile, db, path)
}

fn stat(report: &StudyReport, id: &str) -> (u64, u64) {
    let stat = report.stats.iter().find(|s| s.id == id).unwrap();
    (stat.cases, stat.opportunities)
}

#[test]
fn sample_and_replay_match_hero_actions_and_real_denominators() {
    let (_dir, library, _file) = fixture(SESSION);
    let report = library.study_report(&StudyFilter::default()).unwrap();
    assert_eq!(report.hands, 4);
    assert_eq!(report.legacy_hands, 0);
    assert_eq!(stat(&report, "vpip"), (4, 4));
    assert_eq!(stat(&report, "pfr"), (0, 4));
    assert_eq!(stat(&report, "threeBet"), (0, 0));
    assert_eq!(stat(&report, "btnOpen"), (0, 4)); // En heads-up la SB es el botón.
    assert_eq!(stat(&report, "paga_river"), (4, 4));
    for metric in &report.stats {
        for (sample, expected) in [
            ("cases", metric.cases),
            ("opportunities", metric.opportunities),
        ] {
            let selection = filter(json!({"stat":metric.id,"sample":sample}));
            assert_eq!(
                library.study_count(&selection).unwrap(),
                expected,
                "{}",
                metric.id
            );
            assert_eq!(
                library.study_hands(&selection, None, None).unwrap().len() as u64,
                expected
            );
        }
    }
    for (value, count) in [
        (
            json!({"format":"cash","game":"NLHE","streetActions":{"river":"c"}}),
            2,
        ),
        (json!({"streetActions":{"river":"b"}}), 0), // La apuesta fue del rival.
        (
            json!({"streetActions":{"flop":"x","turn":"x","river":"c"},"outcome":"lost"}),
            2,
        ),
        (json!({"riverCallLost":true}), 2),
        (json!({"startingHand":"AA"}), 2),
        (
            json!({"any":[{"startingHand":"KK"},{"startingHand":"AA"}],"exclude":[{"outcome":"won"}]}),
            1,
        ),
        (
            json!({"all":[{"stat":"pfr","sample":"opportunities"},{"outcome":"even"}]}),
            0,
        ),
        (json!({"from":1767225600,"to":1767312000}), 4), // 1 de enero de 2026 UTC.
        (json!({"from":1767312000}), 0),
    ] {
        let selection = filter(value);
        let mut streamed = Vec::new();
        library
            .for_each_study_hand(&selection, |hand| {
                streamed.push(hand.id);
                Ok(())
            })
            .unwrap();
        let listed = library.study_hands(&selection, None, None).unwrap();
        assert_eq!(
            streamed,
            listed.iter().map(|h| h.id.clone()).collect::<Vec<_>>()
        );
        assert_eq!(streamed.len(), count);
        assert_eq!(
            library.study_report(&selection).unwrap().hands,
            count as u64
        );
    }
    let invalid = filter(json!({"streetActions":{"sideways":"r"}}));
    assert!(library.study_hands(&invalid, None, None).is_err());
    assert!(
        library
            .study_count(&filter(json!({"stat":"populationVpip"})))
            .is_err()
    );
    let group = library
        .study_report(&filter(json!({"groupBy":"currency"})))
        .unwrap();
    assert_eq!(group.groups.len(), 1);
    assert_eq!(group.groups[0].currency, "USD");
    assert_eq!(group.groups[0].result, Some(0.0));
    assert_eq!(group.groups[0].aggression_factor, Some(0.0));
    assert_eq!(group.groups[0].aggression_frequency, Some(0.0));
    assert_eq!(group.groups[0].net_bb, Some(0.0));
    let monthly = library
        .study_report(&filter(json!({"groupBy":"period"})))
        .unwrap();
    assert_eq!(monthly.groups[0].period, "2026-01");
    assert_eq!(
        library
            .study_count(&filter(json!({"period":"2026-01"})))
            .unwrap(),
        4
    );
    assert!(
        library
            .study_count(&filter(json!({"period":"2026-13"})))
            .is_err()
    );
}

fn open_on_button(number: u32, hero_stack: u32, reraises: bool) -> String {
    let actions = if reraises {
        "Hero: raises $6 to $9\nButton: folds\nUncalled bet ($6) returned to Hero\nHero collected $6.50 from pot\n*** SUMMARY ***\nTotal pot $6.50 | Rake $0.00"
    } else {
        "Hero: calls $2 and is all-in\n*** FLOP *** [2c 3h 7d]\n*** TURN *** [2c 3h 7d] [8s]\n*** RIVER *** [2c 3h 7d 8s] [9c]\n*** SHOW DOWN ***\nButton: shows [Qs Qd]\nHero: shows [As Kd]\nButton collected $6.50 from pot\n*** SUMMARY ***\nTotal pot $6.50 | Rake $0.00"
    };
    format!(
        "PokerStars Hand #{number}: Hold'em No Limit ($0.50/$1.00 USD) - 2026/12/07 08:00:00 ET\nTable 'Mesa Ficticia' 3-max Seat #1 is the button\nSeat 1: Button ($20.00 in chips)\nSeat 2: Small ($20.00 in chips)\nSeat 3: Hero (${hero_stack}.00 in chips)\nSmall: posts small blind $0.50\nHero: posts big blind $1.00\n*** HOLE CARDS ***\nDealt to Hero [As Kd]\nButton: raises $2 to $3\nSmall: folds\n{actions}\n"
    )
}

#[test]
fn capped_call_is_a_defense_but_cannot_be_a_three_bet_opportunity() {
    let content = format!(
        "{}\n{}",
        open_on_button(22001, 20, true),
        open_on_button(22002, 3, false)
    );
    let (_dir, db, _path) = fixture(&content);
    let report = db.study_report(&StudyFilter::default()).unwrap();
    assert_eq!(report.hands, 2);
    assert_eq!(stat(&report, "threeBet"), (1, 1));
    assert_eq!(stat(&report, "bbCallBtnSteal"), (1, 2));
    assert_eq!(stat(&report, "bbDefend"), (2, 2));
}

#[test]
fn old_library_keeps_results_and_mark_reimport_enriches_once() {
    let (dir, mut db, path) = fixture(FIRST);
    let id = db.list_hands(false, None, None).unwrap()[0].id.clone();
    db.save_mark(&id, 1).unwrap();
    drop(db);
    let db_path = dir.path().join("test.sqlite3");
    let old = rusqlite::Connection::open(&db_path).unwrap();
    old.execute("DROP TABLE hero_study", []).unwrap();
    drop(old);
    db = Library::open(&db_path).unwrap();
    let pending = db.study_report(&StudyFilter::default()).unwrap();
    assert_eq!((pending.hands, pending.legacy_hands), (1, 1));
    assert_eq!(pending.groups[0].result, None);
    assert_eq!(db.resume_mark().unwrap().unwrap().id, id);
    fs::write(&path, FIRST.replace("As Kd", "Ah Kh")).unwrap();
    assert_eq!(
        db.import_paths(std::slice::from_ref(&path))
            .unwrap()
            .duplicates,
        1
    );
    assert_eq!(
        db.study_report(&StudyFilter::default())
            .unwrap()
            .legacy_hands,
        1
    );
    fs::write(&path, FIRST).unwrap();
    assert_eq!(
        db.import_paths(std::slice::from_ref(&path))
            .unwrap()
            .duplicates,
        1
    );
    assert_eq!(db.import_paths(&[path]).unwrap().duplicates, 1);
    let upgraded = db.study_report(&StudyFilter::default()).unwrap();
    assert_eq!((upgraded.hands, upgraded.legacy_hands), (1, 0));
    assert_eq!(stat(&upgraded, "vpip"), (1, 1));
}

#[test]
fn group_results_are_separated_by_currency_even_when_grouped_by_game() {
    let euro = FIRST
        .replace("810001", "810002")
        .replace("USD", "EUR")
        .replace('$', "€");
    let (_dir, db, _path) = fixture(&format!("{FIRST}\n{euro}"));
    let report = db.study_report(&filter(json!({"groupBy":"game"}))).unwrap();
    assert_eq!(report.hands, 2);
    assert_eq!(
        report
            .groups
            .iter()
            .map(|g| g.currency.as_str())
            .collect::<Vec<_>>(),
        ["EUR", "USD"]
    );
    for group in report.groups {
        assert_eq!(group.result, Some(-2.25));
        assert_eq!(group.bb100, Some(-225.0));
    }
}

#[test]
fn matches_check_call_then_check_raise_only_for_the_hero() {
    // Hero habla primero posflop (es BB); la misma secuencia hecha por el rival se excluye.
    let own=FIRST
        .replace("Jugador Demo: posts small blind $0.50\nRival Demo: posts big blind $1.00","Rival Demo: posts small blind $0.50\nJugador Demo: posts big blind $1.00")
        .replace("Jugador Demo: calls $0.50\nRival Demo: checks","Rival Demo: calls $0.50\nJugador Demo: checks")
        .replacen("Rival Demo: checks\nJugador Demo: checks","Jugador Demo: checks\nRival Demo: bets $1\nJugador Demo: calls $1",1)
        .replacen("Rival Demo: checks\nJugador Demo: checks","Jugador Demo: checks\nRival Demo: bets $1\nJugador Demo: raises $1 to $2\nRival Demo: calls $1",1)
        .replace("Rival Demo: bets $1.25\nJugador Demo: calls $1.25","Jugador Demo: checks\nRival Demo: bets $1.25\nJugador Demo: calls $1.25")
        .replace("$4.50","$10.50");
    let opposing = own
        .replace("810001", "810002")
        .replace("Rival Demo", "Temporal")
        .replace("Jugador Demo", "Rival Demo")
        .replace("Temporal", "Jugador Demo")
        .replace("Dealt to Rival Demo", "Dealt to Jugador Demo");
    let (_dir, db, _) = fixture(&format!("{own}\n{opposing}"));
    let report = db.study_report(&StudyFilter::default()).unwrap();
    assert_eq!(report.hands, 2);
    let selection = filter(json!({"streetActions":{"flop":"xc","turn":"xr"}}));
    assert_eq!(db.study_count(&selection).unwrap(), 1);
}
