//! Los avisos del lector llegan a «Detalles de importación»: cuántas manos, de qué archivo, qué
//! pasó y qué número puede salir mal. La mano se conserva siempre, y un aviso repetido se cuenta
//! en una sola línea por archivo.

use aisuited::{ImportCounts, Library};
use std::path::{Path, PathBuf};

const NLHE: &str = include_str!("fixtures/river-nlhe.txt");
const IPOKER: &str = include_str!("fixtures/matriz-ipoker.xml");
const LINEA: &str = "Manos con una línea que aiSuited no sabe leer, como un «cashed out»: {0}. Se conservan, pero su resultado puede no incluir ese dinero.";
const CIEGA: &str = "Manos que no dicen la ciega grande del nivel: {0}. Se tomó lo que se pagó; se conservan, pero su resultado en bb y el bb/100 pueden salir inflados.";

fn escribir(dir: &Path, nombre: &str, texto: &str) -> PathBuf {
    let ruta = dir.join(nombre);
    std::fs::write(&ruta, texto).unwrap();
    ruta
}

/// Manos de PokerStars con un «cashed out» del héroe en el river, que el lector no sabe leer.
fn cashed_out(numeros: impl IntoIterator<Item = u32>) -> String {
    numeros
        .into_iter()
        .map(|n| {
            NLHE.replace("#810001", &format!("#{n}")).replace(
                "Jugador Demo: calls $1.25\n",
                "Jugador Demo: calls $1.25\nJugador Demo cashed out the hand for $2.00 | Cash Out Fee $0.02\n",
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Una mano de iPoker sola, sin ciega grande entera: las dos ciegas van all-in más cortas.
fn sin_ciega_grande() -> String {
    let inicio = IPOKER.find("<game gamecode=\"100\">").unwrap();
    let cabecera = &IPOKER[..inicio];
    cabecera.to_owned()
        + r#"<game gamecode="300"><general><startdate>2026-06-08 19:15:41</startdate>
<players>
<player seat="10" name="tango" chips="10,000" dealer="1" win="240" bet="90"/>
<player seat="1" name="uniform" chips="60" dealer="0" win="0" bet="60"/>
<player seat="3" name="victor" chips="90" dealer="0" win="0" bet="90"/>
</players></general>
<round no="0">
<action no="1" player="uniform" type="1" sum="60"/>
<action no="2" player="victor" type="2" sum="90"/>
</round>
<round no="1">
<cards type="Pocket" player="tango">HA SA</cards>
<cards type="Pocket" player="uniform">X X</cards>
<cards type="Pocket" player="victor">X X</cards>
<action no="3" player="tango" type="3" sum="90"/>
</round>
<round no="2">
<cards type="Flop">H2 C3 S4</cards>
</round>
<round no="3">
<cards type="Turn">D9</cards>
</round>
<round no="4">
<cards type="River">CK</cards>
</round>
</game>
</session>
"#
}

fn avisos(r: &ImportCounts) -> Vec<(String, String, Option<usize>, Option<String>)> {
    r.issues.iter().map(|i| (i.file.clone(), i.reason.clone(), i.hands, i.example.clone())).collect()
}

#[test]
fn un_cashed_out_de_pokerstars_se_conserva_y_se_avisa_una_vez_por_archivo() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Library::open(&dir.path().join("biblioteca.sqlite3")).unwrap();
    let archivo = escribir(dir.path(), "sesion.txt", &cashed_out(810001..810004));
    let r = db.import_paths(std::slice::from_ref(&archivo)).unwrap();
    assert_eq!((r.added, r.skipped), (3, 0), "las manos se conservan");
    assert_eq!(
        avisos(&r),
        [(
            "sesion.txt".to_owned(),
            LINEA.to_owned(),
            Some(3),
            // el lector quita el símbolo de la moneda antes de leer la línea
            Some("PokerStars #810001: Jugador Demo: cashed out the hand for 2.00 | Cash Out Fee 0.02".to_owned()),
        )]
    );
    // el aviso sale en JSON con las manos y el ejemplo; un problema sin manos no los trae
    let json = serde_json::to_value(&r).unwrap();
    assert_eq!(json["issues"][0]["hands"], 3);
    // reimportar vuelve a avisar (las manos ya guardadas no tienen los avisos guardados)
    let otra = db.import_paths(&[archivo]).unwrap();
    assert_eq!((otra.added, otra.duplicates), (0, 3));
    assert_eq!(avisos(&otra)[0].2, Some(3));
}

#[test]
fn una_mano_de_ipoker_sin_ciega_grande_se_conserva_y_avisa_del_bb100() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Library::open(&dir.path().join("biblioteca.sqlite3")).unwrap();
    let archivo = escribir(dir.path(), "torneo.xml", &sin_ciega_grande());
    let r = db.import_paths(&[archivo]).unwrap();
    assert_eq!((r.added, r.skipped), (1, 0), "la mano se conserva");
    assert_eq!(avisos(&r), [("torneo.xml".to_owned(), CIEGA.to_owned(), Some(1), Some("iPoker #300".to_owned()))]);
    // La mano guarda el aviso: la lista y el replayer muestran sus bb como supuestos.
    let lista = db.list_hands(false, None, None).unwrap();
    assert!(lista[0].units.bb_assumed, "{:?}", lista[0].units);
    let vista = serde_json::to_value(db.hand_view(&lista[0].id).unwrap()).unwrap();
    assert_eq!(vista["bbAssumed"], true);
    // Reimportarla no cambia nada.
    let archivo = escribir(dir.path(), "torneo.xml", &sin_ciega_grande());
    assert_eq!(db.import_paths(&[archivo]).unwrap().duplicates, 1);
    assert!(db.hand_units(&lista[0].id).unwrap().bb_assumed);
}

#[test]
fn muchos_archivos_con_avisos_no_llenan_la_pantalla() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Library::open(&dir.path().join("biblioteca.sqlite3")).unwrap();
    let archivos: Vec<PathBuf> = (0..20u32)
        .map(|k| escribir(dir.path(), &format!("sesion-{k:02}.txt"), &cashed_out([900000 + 2 * k, 900001 + 2 * k])))
        .collect();
    let r = db.import_paths(&archivos).unwrap();
    assert_eq!((r.added, r.skipped), (40, 0));
    let a = avisos(&r);
    // doce archivos con su línea y una más que suma los otros ocho
    assert_eq!(a.len(), 13);
    assert!(a[..12].iter().all(|x| x.2 == Some(2) && !x.0.is_empty()));
    assert_eq!((a[12].0.as_str(), a[12].2), ("", Some(16)));
    assert_eq!(a.iter().map(|x| x.2.unwrap()).sum::<usize>(), 40);
}
