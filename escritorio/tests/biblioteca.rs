use aisuited::Library;
use aisuited::library::analisis::StudyFilter;
use rusqlite::Connection;
use serde_json::json;
use std::fs;
use std::path::Path;

const HANDS: &str = include_str!("../../qa/fixtures/sesion-sintetica.txt");
const RAR: &[u8] = include_bytes!("fixtures/sesion-stored.rar");
const PKO: &str = "PokerStars Tournament #8001, No Limit Hold'em\nBuy-In: $5.00/$5.00/$1.00 USD\n180 players\nTotal Prize Pool: $900.00 USD\n  2: Hero [2] (Peru), $160.00 (17.777%)\nYou finished in 2nd place and received $160.00.\nYou made 1 re-entries for a total of $11.00.\nYou collected 7 bounties for a total of USD 42.50.\n";
const UNKNOWN: &str = "Tournament #8002, Demo, Hold'em No Limit\nBuy-in: $5+$0.50\n300 Players\nYou finished in 180th place.\n";
const ZERO: &str = "Tournament #8003, Demo, Hold'em No Limit\nBuy-in: $5+$0.50\n300 Players\n180th : Hero, $0\nYou finished in 180th place.\n";

#[test]
fn distingue_pko_identificados_de_otros_torneos_con_bounty() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Library::open(&dir.path().join("pko.sqlite")).unwrap();
    let muestra = include_str!("fixtures/matriz-gg.txt").split("\nPoker Hand").next().unwrap();
    let filtro = serde_json::from_value(json!({"namedPko":true})).unwrap();
    for (i, (nombre, total)) in [("Mystery Bounty", 0), ("PKO", 1), ("Progressive Knockout", 2), ("KO", 2)].iter().enumerate() {
        let p = dir.path().join(format!("t{i}.txt"));
        let texto = muestra.replace("Daily Practice", nombre)
            .replace("5000000101", &(5000000101_u64+i as u64).to_string())
            .replace("300000001", &(300000001+i).to_string());
        fs::write(&p, texto).unwrap();
        assert_eq!(db.import_paths(&[p]).unwrap().added, 1);
        assert_eq!(db.study_count(&filtro).unwrap(), *total, "{nombre}");
    }
}

#[test]
fn seleccion_por_pila_bote_y_subidas() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Library::open(&dir.path().join("test.sqlite")).unwrap();
    let p = dir.path().join("gg.txt");
    fs::write(&p, include_str!("fixtures/gg-cash-nlhe-plo4.txt").split("\nPoker Hand").next().unwrap()).unwrap();
    assert_eq!(db.import_paths(&[p]).unwrap().added, 1);
    let contar = |valor| db.study_count(&serde_json::from_value(valor).unwrap()).unwrap();
    assert_eq!(contar(json!({"stackBb":[100,100],"potMinBb":5,"threeBetPot":false})), 1);
    for f in [json!({"stackBb":[1,99]}), json!({"potMinBb":201}), json!({"threeBetPot":true})] {
        assert_eq!(contar(f), 0);
    }
}

// Los filtros de pila, bote y bote 3bet leen `hand_spot`; una mano de una biblioteca anterior,
// aún sin su fila, lee su repetición. Los dos caminos y el recálculo por lotes dan lo mismo.
#[test]
fn pila_bote_y_subidas_guardados_coinciden_con_la_repeticion() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spot.sqlite");
    let manos = dir.path().join("manos");
    fs::create_dir(&manos).unwrap();
    for (name, text) in [
        ("gg.txt", include_str!("fixtures/gg-cash-nlhe-plo4.txt")),
        ("matriz-gg.txt", include_str!("fixtures/matriz-gg.txt")),
        ("matriz-omaha.txt", include_str!("fixtures/matriz-omaha.txt")),
        ("montos.txt", include_str!("fixtures/montos.txt")),
        ("pko.txt", include_str!("fixtures/pko-personal.txt")),
        ("sesion.txt", HANDS),
    ] {
        fs::write(manos.join(name), text).unwrap();
    }
    let mut db = Library::open(&path).unwrap();
    let total = db.import_paths(&[manos]).unwrap().added as u64;
    let filas = |sql: &str| Connection::open(&path).unwrap().query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap() as u64;
    assert_eq!(filas("SELECT COUNT(*) FROM hand_spot"), total);
    let filtros = [
        json!({"stackBb":[1,100000]}), json!({"stackBb":[0,40]}), json!({"stackBb":[41,99]}),
        json!({"stackBb":[100,100]}), json!({"stackBb":[101,100000]}), json!({"potMinBb":1}),
        json!({"potMinBb":5}), json!({"potMinBb":20}), json!({"potMinBb":200}),
        json!({"threeBetPot":true}), json!({"threeBetPot":false}),
        json!({"stackBb":[20,150],"potMinBb":5,"threeBetPot":false}),
        json!({"exclude":[{"threeBetPot":false}]}), json!({"exclude":[{"stackBb":[1,100000]}]}),
        json!({"any":[{"potMinBb":50},{"threeBetPot":true}],"game":"NLHE"}),
    ];
    let contar = |db: &Library| filtros.iter()
        .map(|f| db.study_count(&serde_json::from_value::<StudyFilter>(f.clone()).unwrap()).unwrap())
        .collect::<Vec<_>>();
    let guardado = contar(&db);
    assert_eq!(guardado, [14, 3, 2, 9, 0, 14, 13, 3, 0, 2, 12, 10, 2, 0, 2]);
    // Como una biblioteca de la 0.3.2: sin filas ni versión del componente.
    drop(db);
    Connection::open(&path).unwrap().execute_batch(
        "DELETE FROM hand_spot; DELETE FROM library_migrations WHERE name GLOB 'spot-*';").unwrap();
    let mut db = Library::open(&path).unwrap();
    let status = db.recalc_status().unwrap();
    assert_eq!((status.pending, status.total, status.component.as_deref()), (true, total, Some("spot")));
    assert_eq!(contar(&db), guardado);
    let status = db.recalc_all().unwrap();
    assert_eq!((status.pending, status.done, status.updated, status.component), (false, total, 0, None));
    assert_eq!(filas("SELECT COUNT(*) FROM hand_spot"), total);
    assert_eq!(contar(&db), guardado);
    assert_eq!(filas("SELECT COUNT(*) FROM library_migrations WHERE name='spot-1'"), 1);
}

#[test]
fn folders_reopen_and_advance_only_after_completed_history() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("input");
    let nested = root.join("sala");
    fs::create_dir_all(&nested).unwrap();
    let hands = nested.join("sesion.txt");
    fs::write(&hands, HANDS.lines().take(9).collect::<Vec<_>>().join("\n")).unwrap();
    let db = dir.path().join("estudio.sqlite3");
    let mut library = Library::open(&db).unwrap();
    assert_eq!(library.add_source(&root).unwrap().added, 0);
    drop(library);
    fs::write(&hands, HANDS).unwrap();
    let mut library = Library::open(&db).unwrap();
    assert_eq!(library.sources().unwrap().len(), 1);
    assert_eq!(library.refresh_sources().unwrap().added, 4);
    let unchanged = library.refresh_sources().unwrap();
    assert_eq!((unchanged.added, unchanged.duplicates), (0, 0));
    fs::write(nested.join("archivo.rar"), RAR).unwrap();
    let again = library.refresh_sources().unwrap();
    assert_eq!((again.added, again.duplicates, again.skipped), (0, 4, 0));
    library.remove_source(&root).unwrap();
    assert!(library.sources().unwrap().is_empty());
    assert_eq!(library.list_hands(false, None, None).unwrap().len(), 4);
}

#[test]
fn summary_late_duplicate_zero_unknown_and_reentry() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("estudio.sqlite3");
    let h = dir.path().join("torneo.txt");
    fs::write(&h, include_str!("fixtures/pko-personal.txt")).unwrap();
    let mut l = Library::open(&db).unwrap();
    let imported = l.import_paths(&[h]).unwrap();
    assert_eq!(imported.added, 1);
    let baseline = l.tournament_report().unwrap();
    assert_eq!(baseline.len(), 1);
    assert!(baseline[0].roi.is_none());
    let p = dir.path().join("summary.txt");
    fs::write(&p, PKO).unwrap();
    assert_eq!(
        l.import_paths(std::slice::from_ref(&p)).unwrap().summaries,
        1
    );
    assert_eq!(
        l.import_paths(std::slice::from_ref(&p)).unwrap().summaries,
        0
    );
    let entries = l.tournament_report().unwrap();
    assert_eq!(entries.len(), 1);
    let t = &entries[0];
    assert_eq!(
        (t.investment, t.returned, t.entries),
        (Some(22.0), Some(202.5), Some(2))
    );
    assert!((t.roi.unwrap() - 820.454545).abs() < 1e-5);

    fs::write(&p, format!("{UNKNOWN}\n{ZERO}")).unwrap();
    assert_eq!(l.import_paths(&[p]).unwrap().summaries, 2);
    let entries = l.tournament_report().unwrap();
    let un = entries.iter().find(|r| r.id == "8002").unwrap();
    assert!(un.roi.is_none() && un.returned.is_none());
    let zero = entries.iter().find(|r| r.id == "8003").unwrap();
    assert_eq!((zero.returned, zero.roi), (Some(0.0), Some(-100.0)));
}

#[test]
fn backup_restores_preferences_mark_and_tournaments_in_another_installation() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("historiales");
    fs::create_dir(&input).unwrap();
    fs::write(input.join("h.txt"), HANDS).unwrap();
    fs::write(input.join("s.txt"), PKO).unwrap();
    let mut first = Library::open(&dir.path().join("primera.db")).unwrap();
    let c = first.add_source(&input).unwrap();
    assert_eq!((c.added, c.summaries), (4, 1));
    let id = first.list_hands(false, None, None).unwrap()[0].id.clone();
    first.save_mark(&id, 2).unwrap();
    let prefs = json!({"lang":"pt","theme":"inkpaper","spots":["river"]});
    first.set_preferences(&prefs).unwrap();
    let backup = first.backup_to(dir.path()).unwrap();
    assert_eq!(backup.hands, 4);
    let mut second = Library::open(&dir.path().join("segunda.db")).unwrap();
    let restore = second.restore_from(Path::new(&backup.file)).unwrap();
    assert_eq!(restore.hands, 4);
    assert_eq!(second.get_preferences().unwrap(), prefs);
    let mark = second.resume_mark().unwrap().unwrap();
    assert_eq!((mark.id, mark.step), (id, 2));
    assert_eq!(second.tournament_report().unwrap()[0].returned, Some(202.5));
    assert!(second.sources().unwrap().is_empty());
    assert!(
        fs::read_dir(dir.path().join("segunda-copias"))
            .unwrap()
            .any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("antes-de-restaurar"))
    );
    // Una copia de la 0.2.3 o la 0.2.4 no tiene el registro de migraciones ni los datos
    // complementarios de cada mano; una de la 0.3.0 con la hora de la PC tiene el registro, pero
    // no la versión de las definiciones. Las dos se restauran, se migran y quedan recalculadas.
    let stats = |library: &Library| {
        library.study_report(&StudyFilter::default()).unwrap().stats.iter()
            .map(|s| (s.id, s.cases, s.opportunities)).collect::<Vec<_>>()
    };
    let older = dir.path().join("previa.sqlite3");
    // Esquema publicado en la 0.3.3, sin la tabla de frases.
    fs::copy(&backup.file, &older).unwrap();
    Connection::open(&older).unwrap().execute_batch("DROP TABLE vocabulary;").unwrap();
    assert_eq!(second.restore_from(&older).unwrap().hands, 4);
    assert_eq!(second.get_preferences().unwrap(), prefs);
    assert_eq!(stats(&second), stats(&first));
    let sin_spot = "DROP TABLE vocabulary; DROP TABLE hand_spot; DELETE FROM library_migrations WHERE name GLOB 'spot-*';";
    fs::copy(&backup.file, &older).unwrap();
    Connection::open(&older).unwrap().execute_batch(&format!("DROP TABLE gg_legacy_ids; {sin_spot}")).unwrap();
    assert_eq!(second.restore_from(&older).unwrap().hands, 4);
    // Una copia de una compilación de prueba de la 0.3.3, sin la pila y el bote de cada mano.
    fs::copy(&backup.file, &older).unwrap();
    Connection::open(&older).unwrap().execute_batch(sin_spot).unwrap();
    assert_eq!(second.restore_from(&older).unwrap().hands, 4);
    assert_eq!(second.recalc_status().unwrap().component.as_deref(), Some("spot"));
    assert_eq!(second.recalc_all().unwrap().done, 4);
    assert_eq!(stats(&second), stats(&first));
    for change in [
        "DROP TABLE library_migrations;",
        "DELETE FROM library_migrations WHERE name GLOB 'definiciones-*';",
    ] {
        fs::copy(&backup.file, &older).unwrap();
        Connection::open(&older)
            .unwrap()
            .execute_batch(&format!(
                "DROP TABLE gg_legacy_ids; {sin_spot} DROP TABLE hand_extras; DROP TABLE derived_progress; DROP TABLE derived_kept; {change}"
            ))
            .unwrap();
        assert_eq!(second.restore_from(&older).unwrap().hands, 4, "{change}");
        assert_eq!(second.get_preferences().unwrap(), prefs);
        let status = second.recalc_status().unwrap();
        assert_eq!((status.pending, status.total, status.version), (true, 4, 0));
        let status = second.recalc_all().unwrap();
        assert_eq!((status.pending, status.done, status.kept, status.version), (false, 4, 0, 1));
        assert_eq!(stats(&second), stats(&first));
    }
    // El archivo elegido permanece intacto, migramos solo la copia aislada.
    assert!(
        Connection::open(&older)
            .unwrap()
            .prepare("SELECT * FROM hand_extras")
            .is_err()
    );
    // Solo se aceptan los esquemas publicados: a una copia de desarrollo previa a la 0.2.1 le
    // falta la tabla de conflictos monetarios, y a una manipulada le sobra una tabla.
    for change in ["DROP TABLE tournament_currency_conflicts;", "CREATE TABLE extra(x);"] {
        let other = dir.path().join("otra.sqlite3");
        fs::copy(&older, &other).unwrap();
        Connection::open(&other).unwrap().execute_batch(change).unwrap();
        assert!(second.restore_from(&other).is_err(), "{change}");
        fs::remove_file(&other).unwrap();
    }
    assert_eq!(second.study_report(&StudyFilter::default()).unwrap().hands, 4);
    let tampered = Connection::open(&backup.file).unwrap();
    tampered
        .execute_batch("CREATE TRIGGER sqliteXextra AFTER DELETE ON hands BEGIN SELECT 1; END;")
        .unwrap();
    drop(tampered);
    assert!(second.restore_from(Path::new(&backup.file)).is_err());
    assert_eq!(second.resume_mark().unwrap().unwrap().step, 2);
}

#[test]
fn a_first_milestone_library_is_restored_and_keeps_its_hands_without_study_data() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("h.txt");
    fs::write(&input, HANDS).unwrap();
    let hito = dir.path().join("hito.sqlite3");
    let mut first = Library::open(&hito).unwrap();
    assert_eq!(first.import_paths(std::slice::from_ref(&input)).unwrap().added, 4);
    drop(first);
    // El primer hito solo tenía las manos, sus dos índices y la marca, sin identificador.
    let db = Connection::open(&hito).unwrap();
    let mut objects: Vec<(String, String)> = db
        .prepare("SELECT type,name FROM sqlite_schema WHERE sql IS NOT NULL AND name NOT GLOB 'sqlite_*'")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    objects.sort_by_key(|(kind, _)| ["trigger", "view", "index", "table"].iter().position(|k| k == kind));
    for (kind, name) in objects {
        if !["hands", "study_mark", "hands_chronological", "hands_river_call_lost"].contains(&name.as_str()) {
            db.execute_batch(&format!("DROP {} IF EXISTS {name};", kind.to_uppercase())).unwrap();
        }
    }
    db.execute_batch("PRAGMA application_id=0; VACUUM;").unwrap();
    drop(db);

    let mut second = Library::open(&dir.path().join("segunda.db")).unwrap();
    assert_eq!(second.restore_from(&hito).unwrap().hands, 4);
    let report = second.study_report(&StudyFilter::default()).unwrap();
    assert_eq!((report.hands, report.legacy_hands), (4, 4));
    let status = second.recalc_all().unwrap();
    assert_eq!((status.pending, status.done, status.updated, status.kept), (false, 4, 0, 0));
    // Reimportar completa sus datos de estudio, como antes.
    assert_eq!(second.import_paths(std::slice::from_ref(&input)).unwrap().duplicates, 4);
    assert_eq!(second.study_report(&StudyFilter::default()).unwrap().legacy_hands, 0);
}

#[test]
fn monetary_adjustment_is_separate_and_official_conflict_is_visible() {
    let dir = tempfile::tempdir().unwrap();
    let hand = dir.path().join("torneo.txt");
    fs::write(&hand, include_str!("fixtures/pko-personal.txt")).unwrap();
    let mut db = Library::open(&dir.path().join("study.db")).unwrap();
    db.import_paths(&[hand]).unwrap();
    db.set_tournament_amounts("pokerstars", "8001", "USD", Some(22.0), Some(200.0))
        .unwrap();
    let r = db.tournament_report().unwrap().pop().unwrap();
    assert_eq!(r.status, "Completado manualmente");
    let summary = dir.path().join("resumen.txt");
    fs::write(&summary, PKO).unwrap();
    db.import_paths(&[summary]).unwrap();
    let r = db.tournament_report().unwrap().pop().unwrap();
    assert_eq!(r.returned, Some(202.5));
    assert_eq!(r.manual_returned, Some(200.0));
    assert!(r.roi.is_none());
    assert!(r.status.contains("discrepa"));
    db.set_tournament_amounts("pokerstars", "8001", "USD", None, None)
        .unwrap();
    assert_eq!(db.tournament_report().unwrap()[0].status, "Conciliado");
}

#[test]
fn documented_rooms_import_mark_and_replay_their_native_exports() {
    let sources = [
        ("matriz-coinpoker.txt", 1, "quebec"),
        ("matriz-wpn.txt", 1, "oscar"),
        ("matriz-ipoker.xml", 2, "tango"),
        ("matriz-gg.txt", 2, "Hero"),
        ("matriz-pokerstars.txt", 1, "charlie"),
    ];
    for (name, count, hero) in sources {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(&dir.path().join("estudio.db")).unwrap();
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        let imported = lib.import_paths(std::slice::from_ref(&file)).unwrap();
        assert_eq!(imported.added, count, "{name}");
        if name == "matriz-ipoker.xml" {
            let tour = &lib.tournament_report().unwrap()[0];
            assert_eq!(
                (&*tour.currency, tour.investment, tour.returned, tour.roi),
                ("EUR", Some(10.0), Some(0.0), Some(-100.0))
            );
        }
        let hands = lib.list_hands(false, None, None).unwrap();
        assert_eq!(hands.len(), count, "{name}");
        for h in hands {
            assert_eq!(h.game, "NLHE");
            assert_eq!(h.hero, hero, "{name}");
            assert_eq!(h.hero_cards.len(), 2, "{name}");
            let replay = lib.get_hand(&h.id).unwrap();
            assert_eq!(replay.hero_cards, h.hero_cards);
            if h.id == "h3-65" {
                assert_eq!(h.result, 100.0);
                assert_eq!(
                    replay
                        .steps
                        .iter()
                        .find(|s| s.action == "Cobra del bote")
                        .unwrap()
                        .amount,
                    200.0
                );
                assert!(replay.steps.iter().any(|s| s.action=="Recupera la apuesta no igualada" && s.amount==100.0));
            }
            assert!(replay.steps.iter().any(|s| s.action == "Cobra del bote"));
            lib.save_mark(&h.id, 1).unwrap();
            assert_eq!(lib.resume_mark().unwrap().unwrap().id, h.id);
        }
        assert_eq!(
            lib.import_paths(&[file]).unwrap().duplicates,
            count,
            "{name}"
        );
    }
}

#[test]
fn omaha_variants_keep_cards_net_and_documented_awards() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Library::open(&dir.path().join("estudio.db")).unwrap();
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/matriz-omaha.txt");
    let counts = lib.import_paths(&[file]).unwrap();
    assert_eq!((counts.added, counts.skipped), (3, 0));
    let hands = lib.list_hands(false, None, None).unwrap();
    for (game, cards, net, payout) in [
        ("PLO5", 5, 0.37, 0.67),
        ("PLO6", 6, 0.15, 0.25),
        ("PLO4 Hi/Lo", 4, 0.82, 1.72),
    ] {
        let hand = hands.iter().find(|h| h.game == game).unwrap();
        assert_eq!(hand.hero_cards.len(), cards);
        assert!(
            (hand.result - net).abs() < 1e-8,
            "{game}, net {}",
            hand.result
        );
        let replay = lib.get_hand(&hand.id).unwrap();
        assert_eq!(replay.hero_cards, hand.hero_cards);
        let awards: f64 = replay
            .steps
            .iter()
            .filter(|s| s.actor == "Hero" && s.action == "Cobra del bote")
            .map(|s| s.amount)
            .sum();
        assert!((awards - payout).abs() < 1e-8, "{game}: {awards}");
    }
}

#[test]
fn summaries_do_not_combine_distinct_currencies() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("torneo.txt");
    let mut lib = Library::open(&dir.path().join("study.db")).unwrap();
    fs::write(&file, PKO.replace("USD 42.50", "EUR 42.50")).unwrap();
    lib.import_paths(std::slice::from_ref(&file)).unwrap();
    assert_eq!(lib.tournament_report().unwrap()[0].returned, None);
    fs::write(&file, PKO).unwrap();
    lib.import_paths(std::slice::from_ref(&file)).unwrap();
    fs::write(&file, PKO.replace("USD", "EUR").replace('$', "€")).unwrap();
    assert_eq!(
        lib.import_paths(std::slice::from_ref(&file))
            .unwrap()
            .summaries,
        1
    );
    assert_eq!(lib.import_paths(&[file]).unwrap().summaries, 0);
    let r = lib.tournament_report().unwrap().pop().unwrap();
    assert_eq!(r.currency, "USD");
    assert_eq!(r.roi, None);
    assert!(r.status.contains("monedas"));
}

#[test]
fn ipoker_cash_sessions_keep_their_money_and_are_not_tournaments() {
    // Una sesión de iPoker sin <tournamentcode> es de cash: sus importes son euros.
    const CASH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<session sessioncode="2">
<general>
<gametype>Holdem NL €0.02/€0.04</gametype>
<tablename>Practica Cash</tablename>
<currency>EUR</currency>
<nickname>tango</nickname>
<tablesize>6</tablesize>
</general>
<game gamecode="300"><general><startdate>08-06-2026 19:16:41</startdate>
<players>
<player seat="10" name="tango" chips="€4.00" dealer="0" win="€0.06" bet="€0.04"/>
<player seat="1" name="uniform" chips="€4.00" dealer="1" win="€0" bet="€0"/>
<player seat="3" name="victor" chips="€4.00" dealer="0" win="€0" bet="€0.02"/>
</players></general>
<round no="0">
<action no="1" player="victor" type="1" sum="€0.02"/>
<action no="2" player="tango" type="2" sum="€0.04"/>
</round>
<round no="1">
<cards type="Pocket" player="tango">HA SA</cards>
<action no="3" player="uniform" type="0" sum="€0"/>
<action no="4" player="victor" type="0" sum="€0"/>
</round>
</game>
</session>
"#;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("cash.xml");
    fs::write(&file, CASH).unwrap();
    let mut lib = Library::open(&dir.path().join("estudio.db")).unwrap();
    let imported = lib.import_paths(&[file]).unwrap();
    assert_eq!((imported.added, imported.skipped), (1, 0), "{:?}", imported.issues);
    let hand = &lib.list_hands(false, None, None).unwrap()[0];
    assert_eq!(hand.game, "NLHE");
    assert!((hand.result - 0.02).abs() < 1e-9, "neto {}", hand.result);
    let session = &lib.study_sessions(None, None).unwrap()[0];
    assert_eq!((&*session.format, &*session.currency), ("cash", "EUR"));
    assert!(lib.tournament_report().unwrap().is_empty());
}

#[test]
fn windows_1252_histories_import_whatever_their_length() {
    // Un cliente antiguo de Windows guarda «José» como un solo byte 0xE9. Con longitud
    // par, el archivo se leía antes como UTF-16 y quedaba «sin reconocer».
    let source = include_str!("fixtures/matriz-pokerstars.txt").replace("alpha", "José");
    for padding in ["", "\n"] {
        let mut bytes: Vec<u8> = format!("{source}{padding}")
            .chars()
            .map(|c| if c == 'é' { 0xE9 } else { c as u8 })
            .collect();
        bytes.extend_from_slice(b"\n");
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("historial.txt");
        fs::write(&file, &bytes).unwrap();
        let mut lib = Library::open(&dir.path().join("estudio.db")).unwrap();
        let imported = lib.import_paths(&[file]).unwrap();
        assert_eq!(imported.added, 1, "longitud {}: {:?}", bytes.len(), imported.issues);
    }
}

#[test]
fn wpn_omaha_hi_lo_is_not_published_as_high_only_plo4() {
    // WPN escribe «Omaha Hi/Lo (Pot Limit)». Sin la marca hi/lo se contaba como PLO4.
    let four_cards = include_str!("fixtures/matriz-wpn.txt").replacen("[Ac 3s]", "[Ac 3s Kd 7h]", 1);
    for (game, expected) in [("Omaha (Pot Limit)", Some("PLO4")), ("Omaha Hi/Lo (Pot Limit)", None)] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("wpn.txt");
        fs::write(&file, four_cards.replacen("Holdem (No Limit)", game, 1)).unwrap();
        let mut lib = Library::open(&dir.path().join("estudio.db")).unwrap();
        let imported = lib.import_paths(&[file]).unwrap();
        let hands = lib.list_hands(false, None, None).unwrap();
        assert_eq!(hands.first().map(|h| h.game.as_str()), expected, "{game}: {:?}", imported.issues);
    }
}

#[test]
fn automatic_backups_keep_the_latest_fourteen_and_never_touch_other_copies() {
    let dir = tempfile::tempdir().unwrap();
    let copies = dir.path().join("estudio-copias");
    fs::create_dir(&copies).unwrap();
    for day in 0..20u64 {
        fs::write(copies.join(format!("aiSuited-auto-{}-{}.sqlite3", 20_000 + day, day * 1_000)), b"vieja").unwrap();
    }
    for other in ["aiSuited-manual-1.sqlite3", "aiSuited-antes-de-restaurar-2.sqlite3", "notas.txt", "aiSuited-auto-x-1.sqlite3"] {
        fs::write(copies.join(other), b"otra").unwrap();
    }
    let input = dir.path().join("h.txt");
    fs::write(&input, HANDS).unwrap();
    let mut lib = Library::open(&dir.path().join("estudio.sqlite3")).unwrap();
    lib.import_paths(&[input]).unwrap();
    let id = lib.list_hands(false, None, None).unwrap()[0].id.clone();
    // La primera escritura del día con manos guarda la copia automática.
    lib.save_mark(&id, 0).unwrap();
    let names: Vec<String> = fs::read_dir(&copies)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let autos: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with("aiSuited-auto-2") && n.ends_with(".sqlite3"))
        .collect();
    assert_eq!(autos.len(), 14, "{names:?}");
    // Quedan la copia de hoy y las trece más recientes; las más antiguas se retiran.
    assert!(!names.iter().any(|n| n.starts_with("aiSuited-auto-20000-")));
    assert!(names.iter().any(|n| n.starts_with("aiSuited-auto-20019-")));
    assert!(lib.backup_status().unwrap().last_file.is_some_and(|f| Path::new(&f).exists()));
    for other in ["aiSuited-manual-1.sqlite3", "aiSuited-antes-de-restaurar-2.sqlite3", "notas.txt", "aiSuited-auto-x-1.sqlite3"] {
        assert!(names.iter().any(|n| n == other), "{other}");
    }
}

#[test]
fn resumen_parcial_no_rebaja_reentradas_ni_bounties() {
    let parcial = PKO.lines().take(6).collect::<Vec<_>>().join("\n");
    for orden in [[PKO, &parcial], [&parcial, PKO]] {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Library::open(&dir.path().join("test.sqlite")).unwrap();
        let p = dir.path().join("summary.txt");
        for texto in orden {
            fs::write(&p, texto).unwrap();
            db.import_paths(std::slice::from_ref(&p)).unwrap();
        }
        let t = db.tournament_report().unwrap().pop().unwrap();
        assert_eq!((t.entries, t.investment, t.returned, t.bounty),
            (Some(2), Some(22.0), Some(202.5), Some(42.5)));
    }
}

#[test]
fn prefijos_gg_separan_manos_y_respetan_marcas_anteriores() {
    let cash = include_str!("fixtures/gg-cash-nlhe-plo4.txt").split("\nPoker Hand").next().unwrap();
    let mtt = include_str!("fixtures/matriz-gg.txt").split("\nPoker Hand").next().unwrap()
        .replace("TM5000000101", "TM98040001");
    for antigua in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Library::open(&dir.path().join("test.sqlite")).unwrap();
        let p = dir.path().join("gg.txt");
        let importar = |texto: &str, db: &mut Library| {
            fs::write(&p, texto).unwrap();
            db.import_paths(std::slice::from_ref(&p)).unwrap().added
        };
        if antigua {
            assert_eq!(importar(&cash.replace("#RC", "#"), &mut db), 1);
            db.save_mark(&format!("h16-{:x}", 98040001), 1).unwrap();
        }
        assert_eq!(importar(&mtt, &mut db), 1);
        assert_eq!(importar(cash, &mut db), usize::from(!antigua));
        assert_eq!(importar(cash, &mut db) + importar(&mtt, &mut db), 0);
        assert_eq!(db.list_hands(false, None, None).unwrap().len(), 2);
        assert_eq!(db.tournament_report().unwrap().len(), 1);
        if antigua {
            assert!(db.get_hand(&format!("h16-{:x}", 98040001)).is_ok());
        }
    }
}
