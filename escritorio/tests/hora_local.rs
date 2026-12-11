//! Todo en la hora de la PC. Las salas que escriben la hora sin zona (iPoker, GG sin el nombre
//! de la sesión) se leen con la zona de este equipo y se guardan en UTC; los días y los meses
//! que ve el jugador (sesiones, filtros de fecha, curva y reportes) son los de esa misma zona.
//!
//! `en_lima_y_en_madrid` vuelve a correr este binario con `TZ=America/Lima` y con
//! `TZ=Europe/Madrid` (con el cambio de hora de marzo y el de octubre en medio). En Windows la
//! zona sale del sistema y `TZ` no cuenta: allí corre solo `la_hora_sin_zona_es_la_de_este_equipo`.

use aisuited::Library;
use aisuited::library::analisis::StudyFilter;
use rusqlite::Connection;
use serde_json::json;
use std::path::{Path, PathBuf};

const IPOKER: &str = include_str!("fixtures/matriz-ipoker.xml");
const GG: &str = include_str!("fixtures/gg-cash-nlhe-plo4.txt");
/// 0001-01-01 -> 1970-01-01 en microsegundos
const EPOCH: i64 = 62_135_596_800_000_000;
const HORA: i64 = 3600;

/// Segundos Unix de una fecha y hora UTC.
fn utc(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
    // días desde 1970-01-01 (algoritmo de Howard Hinnant)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + h * HORA + mi * 60
}

fn micros(seconds: i64) -> i64 {
    seconds * 1_000_000 + EPOCH
}

/// Un XML de iPoker de torneo con estas manos: (número, `AAAA-MM-DD HH:MM:SS` sin zona).
fn ipoker(torneo: i64, manos: &[(i64, &str)]) -> String {
    let inicio = IPOKER.find("<game gamecode=\"100\">").unwrap();
    let fin = IPOKER.find("<game gamecode=\"101\">").unwrap();
    let (cabecera, plantilla) = (&IPOKER[..inicio], &IPOKER[inicio..fin]);
    let mut xml = cabecera.replace("2000000001", &torneo.to_string());
    for (numero, fecha) in manos {
        xml += &plantilla
            .replace("gamecode=\"100\"", &format!("gamecode=\"{numero}\""))
            .replace("08-06-2026 19:15:41", fecha);
    }
    xml + "</session>\n"
}

/// Manos de GG cash con la hora de la pared (`AAAA/MM/DD HH:MM:SS`), sin la zona, del mismo
/// jugador que las de iPoker (una biblioteca es de un solo jugador).
fn gg(manos: &[(i64, &str)]) -> String {
    let plantilla = GG.split("\n\n\n").next().unwrap().replace("Hero", "tango");
    manos
        .iter()
        .map(|(numero, fecha)| {
            plantilla.replace("RC98040001", &format!("RC{numero}")).replace("2026/12/08 10:00:00", fecha)
        })
        .collect::<Vec<_>>()
        .join("\n\n\n")
}

fn escribir(dir: &Path, nombre: &str, texto: &str) -> PathBuf {
    let ruta = dir.join(nombre);
    std::fs::write(&ruta, texto).unwrap();
    ruta
}

fn filtro(valor: serde_json::Value) -> StudyFilter {
    serde_json::from_value(valor).unwrap()
}

/// (id, played_at en segundos Unix) de las manos de una sala, por orden de id.
fn horas(db: &Path, prefijo: &str) -> Vec<(String, i64)> {
    let c = Connection::open(db).unwrap();
    let mut q = c
        .prepare("SELECT id, played_at FROM hands WHERE id LIKE ?1 || '%' ORDER BY played_at, id")
        .unwrap();
    q.query_map([prefijo], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, i64>(1)? - EPOCH).div_euclid(1_000_000))))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn meses(db: &Library, sala: &str) -> Vec<(String, u64)> {
    let report = db.study_report(&filtro(json!({"site": sala, "groupBy": "period"}))).unwrap();
    let mut meses: Vec<_> = report.groups.iter().map(|g| (g.period.clone(), g.hands)).collect();
    meses.sort();
    meses
}

fn cuenta(db: &Library, valor: serde_json::Value) -> u64 {
    db.study_count(&filtro(valor)).unwrap()
}

/// Las sesiones (desde, hasta) de una sala, de la más antigua a la más reciente.
fn sesiones(db: &Library, sala: &str) -> Vec<(i64, i64)> {
    let mut s: Vec<_> = db
        .study_sessions(None, None)
        .unwrap()
        .into_iter()
        .filter(|s| s.site == sala)
        .map(|s| (s.from, s.to))
        .collect();
    s.sort();
    s
}

/// Los tramos (desde, hasta, manos) de la curva de una sala.
fn curva(db: &Library, sala: &str) -> Vec<(i64, i64, u64)> {
    let g = db.result_graph(&filtro(json!({"site": sala}))).unwrap();
    assert_eq!(g.kind, "data");
    g.points.iter().map(|p| (p.from, p.to, p.hands)).collect()
}

/// Deja la biblioteca como la dejaba la versión anterior: cada mano de iPoker y de GG con la hora
/// de la pared guardada como UTC, las sesiones calculadas con esas horas y sin la marca de la
/// corrección. `pared` da la hora de la pared de cada instante bien guardado.
fn como_antes(db: &Path, pared: impl Fn(i64) -> i64) {
    let c = Connection::open(db).unwrap();
    for prefijo in ["h3-", "h16-"] {
        for (id, t) in horas(db, prefijo) {
            c.execute("UPDATE hands SET played_at = ?2 WHERE id = ?1", rusqlite::params![id, micros(pared(t))]).unwrap();
        }
    }
    // sin la tabla, la biblioteca vuelve a calcular las sesiones con esas horas al abrirse
    c.execute_batch("DROP TABLE study_sessions; DELETE FROM library_migrations;").unwrap();
}

// ---------------------------------------------------------------------------------------------

#[test]
fn la_hora_sin_zona_es_la_de_este_equipo() {
    // En cualquier sistema (también en Windows): la hora de iPoker y la de GG sin el nombre de
    // la sesión se leen con la zona del equipo, como la entiende chrono.
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("biblioteca.sqlite3");
    let mut db = Library::open(&db_path).unwrap();
    let a = escribir(dir.path(), "ipoker.xml", &ipoker(2000000001, &[(100, "2026-07-15 21:30:00"), (101, "2026-07-15 21:40:00")]));
    let b = escribir(dir.path(), "manos-gg.txt", &gg(&[(98040001, "2026/01/15 21:30:00")]));
    assert_eq!(db.import_paths(&[a, b]).unwrap().added, 3);
    let esperado = |y, m, d, h, mi| {
        use chrono::TimeZone;
        let pared = chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap();
        chrono::Local.from_local_datetime(&pared).earliest().unwrap().timestamp()
    };
    assert_eq!(horas(&db_path, "h3-")[0].1, esperado(2026, 7, 15, 21, 30));
    assert_eq!(horas(&db_path, "h16-")[0].1, esperado(2026, 1, 15, 21, 30));
    // los meses son los de la pared, cualquiera que sea la zona
    assert_eq!(meses(&db, "ipoker"), [("2026-07".to_owned(), 2)]);
    assert_eq!(meses(&db, "gg"), [("2026-01".to_owned(), 1)]);
}

#[cfg(unix)]
#[test]
fn en_lima_y_en_madrid() {
    if std::env::var_os("AISUITED_PRUEBA_TZ").is_some() {
        return;
    }
    for tz in ["America/Lima", "Europe/Madrid"] {
        let salida = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["hijo_en_la_zona", "--exact", "--include-ignored", "--test-threads=1"])
            .env("TZ", tz)
            .env("AISUITED_PRUEBA_TZ", tz)
            .output()
            .unwrap();
        let texto = String::from_utf8_lossy(&salida.stdout).into_owned() + &String::from_utf8_lossy(&salida.stderr);
        assert!(salida.status.success() && texto.contains("1 passed"), "TZ={tz}:\n{texto}");
    }
}

#[test]
#[ignore = "lo corre en_lima_y_en_madrid con TZ"]
fn hijo_en_la_zona() {
    match std::env::var("AISUITED_PRUEBA_TZ").as_deref() {
        Ok("America/Lima") => lima(),
        Ok("Europe/Madrid") => madrid(),
        otro => panic!("zona inesperada: {otro:?}"),
    }
}

/// Lima (UTC-5, sin horario de verano): una sesión de noche que en UTC ya es otro día y otro mes.
fn lima() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("biblioteca.sqlite3");
    let mut db = Library::open(&db_path).unwrap();
    // 30 de noviembre, 23:30 y 23:45 en Lima = 1 de diciembre, 4:30 y 4:45 UTC
    let xml = escribir(dir.path(), "ipoker.xml", &ipoker(2000000001, &[(100, "2026-11-30 23:30:00"), (101, "2026-11-30 23:45:00")]));
    // 5 de diciembre, 23:30 y 23:50 en Lima, en un archivo de GG sin el nombre de la sesión
    let txt = escribir(dir.path(), "manos-gg.txt", &gg(&[(98040001, "2026/12/05 23:30:00"), (98040002, "2026/12/05 23:50:00")]));
    let r = db.import_paths(&[xml.clone(), txt.clone()]).unwrap();
    assert_eq!((r.added, r.retimed), (4, 0));
    let ip = horas(&db_path, "h3-");
    assert_eq!(ip.iter().map(|x| x.1).collect::<Vec<_>>(), [utc(2026, 12, 1, 4, 30), utc(2026, 12, 1, 4, 45)]);
    let gh = horas(&db_path, "h16-");
    assert_eq!(gh.iter().map(|x| x.1).collect::<Vec<_>>(), [utc(2026, 12, 6, 4, 30), utc(2026, 12, 6, 4, 50)]);

    // reportes por mes y filtro de mes: noviembre, aunque en UTC ya sea diciembre
    assert_eq!(meses(&db, "ipoker"), [("2026-11".to_owned(), 2)]);
    assert_eq!(cuenta(&db, json!({"site": "ipoker", "period": "2026-11"})), 2);
    assert_eq!(cuenta(&db, json!({"site": "ipoker", "period": "2026-12"})), 0);

    // la sesión de noche del 5 de diciembre cae en el 5 en Sesiones, en el filtro de fecha
    // (medianoche de Lima = 5:00 UTC) y en la curva
    let medianoche_5 = utc(2026, 12, 5, 5, 0);
    let medianoche_6 = utc(2026, 12, 6, 5, 0);
    let sesion = sesiones(&db, "gg");
    assert_eq!(sesion, [(utc(2026, 12, 6, 4, 30), utc(2026, 12, 6, 4, 50) + 1)]);
    assert!(sesion[0].0 >= medianoche_5 && sesion[0].1 <= medianoche_6);
    assert_eq!(cuenta(&db, json!({"site": "gg", "from": medianoche_5, "to": medianoche_6})), 2);
    assert_eq!(cuenta(&db, json!({"site": "gg", "from": medianoche_6})), 0);
    assert_eq!(curva(&db, "gg"), [(medianoche_5, medianoche_6, 2)]);
    assert_eq!(curva(&db, "ipoker"), [(utc(2026, 11, 30, 5, 0), utc(2026, 12, 1, 5, 0), 2)]);

    corrige_bibliotecas_anteriores(db, &db_path, |t| t - 5 * HORA, &[xml, txt]);
}

/// Madrid: el adelanto de marzo y el atraso de octubre en medio de una sesión.
fn madrid() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("biblioteca.sqlite3");
    let mut db = Library::open(&db_path).unwrap();
    // 29 de marzo de 2026: a las 2:00 (CET) el reloj salta a las 3:00 (CEST)
    let marzo = escribir(dir.path(), "marzo.xml", &ipoker(2000000001, &[(100, "2026-03-29 01:50:00"), (101, "2026-03-29 03:10:00")]));
    // 25 de octubre de 2026: a las 3:00 (CEST) el reloj vuelve a las 2:00 (CET); las 2:10 de la
    // última mano son las de después del cambio, por el orden de las manos
    let octubre = escribir(
        dir.path(),
        "octubre.xml",
        &ipoker(2000000009, &[(200, "2026-10-25 02:30:00"), (201, "2026-10-25 02:50:00"), (202, "2026-10-25 02:10:00")]),
    );
    // GG sin el nombre de la sesión: el mismo salto de marzo y el 1 de abril a las 0:30 (CEST)
    let txt = escribir(
        dir.path(),
        "manos-gg.txt",
        &gg(&[(98040001, "2026/03/29 01:50:00"), (98040002, "2026/03/29 03:10:00"), (98040003, "2026/04/01 00:30:00")]),
    );
    let r = db.import_paths(&[marzo.clone(), octubre.clone(), txt.clone()]).unwrap();
    assert_eq!((r.added, r.retimed), (8, 0));
    let ip: Vec<i64> = horas(&db_path, "h3-").iter().map(|x| x.1).collect();
    assert_eq!(
        ip,
        [
            utc(2026, 3, 29, 0, 50), // 1:50 CET
            utc(2026, 3, 29, 1, 10), // 3:10 CEST: veinte minutos después
            utc(2026, 10, 25, 0, 30), // 2:30 CEST
            utc(2026, 10, 25, 0, 50), // 2:50 CEST
            utc(2026, 10, 25, 1, 10), // 2:10 CET, ya atrasado el reloj
        ]
    );
    let gh: Vec<i64> = horas(&db_path, "h16-").iter().map(|x| x.1).collect();
    assert_eq!(gh, [utc(2026, 3, 29, 0, 50), utc(2026, 3, 29, 1, 10), utc(2026, 3, 31, 22, 30)]);

    // el 1 de abril a las 0:30 es abril en Madrid, aunque en UTC aún sea marzo
    assert_eq!(meses(&db, "gg"), [("2026-03".to_owned(), 2), ("2026-04".to_owned(), 1)]);
    assert_eq!(cuenta(&db, json!({"site": "gg", "period": "2026-04"})), 1);
    assert_eq!(meses(&db, "ipoker"), [("2026-03".to_owned(), 2), ("2026-10".to_owned(), 3)]);

    // el 29 de marzo dura 23 horas: de las 23:00 UTC del 28 a las 22:00 UTC del 29
    let (ini, fin) = (utc(2026, 3, 28, 23, 0), utc(2026, 3, 29, 22, 0));
    assert_eq!(cuenta(&db, json!({"site": "gg", "from": ini, "to": fin})), 2);
    let tramos = curva(&db, "gg");
    assert_eq!(tramos.len(), 2);
    assert_eq!(tramos[0], (ini, fin, 2));
    // el 1 de abril empieza a las 22:00 UTC del 31 de marzo
    assert_eq!(tramos[1], (utc(2026, 3, 31, 22, 0), utc(2026, 4, 1, 22, 0), 1));
    let s = sesiones(&db, "gg");
    assert_eq!(s[0], (utc(2026, 3, 29, 0, 50), utc(2026, 3, 29, 1, 10) + 1));

    // una biblioteca anterior: cada mano con su desfase, de invierno (+1) o de verano (+2)
    let verano = |t: i64| t >= utc(2026, 3, 29, 1, 0) && t < utc(2026, 10, 25, 1, 0);
    corrige_bibliotecas_anteriores(db, &db_path, move |t| t + if verano(t) { 2 * HORA } else { HORA }, &[marzo, octubre, txt]);
}

/// Una biblioteca de la versión anterior guardaba la hora de la pared de iPoker y de GG sin el
/// nombre de la sesión como UTC. Al abrirla, las de iPoker se corrigen solas y lo dice el aviso;
/// las de GG se corrigen al reimportar.
fn corrige_bibliotecas_anteriores(db: Library, db_path: &Path, pared: impl Fn(i64) -> i64, archivos: &[PathBuf]) {
    let bien_ip = horas(db_path, "h3-");
    let bien_gg = horas(db_path, "h16-");
    let bien_sesiones = (sesiones(&db, "ipoker"), sesiones(&db, "gg"));
    drop(db);
    como_antes(db_path, pared);

    let db = Library::open(db_path).unwrap();
    assert_eq!(horas(db_path, "h3-"), bien_ip, "iPoker se corrige al abrir la biblioteca");
    assert_ne!(horas(db_path, "h16-"), bien_gg, "GG no se distingue: queda igual hasta reimportar");
    assert_eq!(sesiones(&db, "ipoker"), bien_sesiones.0, "las sesiones se recalculan");
    let aviso = db.time_notice().unwrap().expect("aviso de la corrección");
    assert_eq!((aviso.ipoker, aviso.gg), (bien_ip.len() as u64, bien_gg.len() as u64));
    db.dismiss_time_notice().unwrap();
    assert_eq!(db.time_notice().unwrap(), None);
    drop(db);
    // una sola vez: al volver a abrir no se mueve nada
    let mut db = Library::open(db_path).unwrap();
    assert_eq!(horas(db_path, "h3-"), bien_ip);

    // reimportar corrige GG y sus sesiones, sin duplicar manos
    let r = db.import_paths(archivos).unwrap();
    assert_eq!((r.added, r.retimed), (0, bien_gg.len()));
    assert_eq!(horas(db_path, "h16-"), bien_gg);
    assert_eq!(sesiones(&db, "gg"), bien_sesiones.1);
    // y una segunda reimportación ya no cambia nada
    assert_eq!(db.import_paths(archivos).unwrap().retimed, 0);
}
