use aisuited::personalizacion::{
    MAX_ARCHIVOS, MAX_BYTES, archivo_servible, inventario, preparar, resolver,
};
use std::fs;
use std::path::Path;

const TEMA: &str = r##"{"schema":"aiSuited.palette/v1","name":"Noche","author":"Yo","license":"CC0-1.0","version":"1",
  "colors":{"background":"#101010","foreground":"#f0f0f0","accent":"#ffaa00"}}"##;
const REGLA: &str = r#"{"schema":"aiSuited.study-rule/v1","kind":"filter","name":"River pagado","filter":{"riverCallLost":true}}"#;

fn escribir(carpeta: &Path, relativa: &str, contenido: &[u8]) {
    let ruta = carpeta.join(relativa);
    fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    fs::write(ruta, contenido).unwrap();
}

#[test]
fn prepara_la_carpeta_sin_pisar_lo_que_el_usuario_ya_tiene() {
    let tmp = tempfile::tempdir().unwrap();
    let carpeta = tmp.path().join("personalizacion");
    preparar(&carpeta).unwrap();
    for sub in ["temas", "reglas", "estilos", "scripts"] {
        assert!(carpeta.join(sub).is_dir(), "{sub}");
    }
    assert!(fs::read_to_string(carpeta.join("LEEME.txt")).unwrap().contains("Ni las actualizaciones"));
    // Lo que escribió el usuario se conserva aunque la app vuelva a preparar la carpeta
    // (otro arranque, otra versión o una reinstalación sobre los mismos datos).
    fs::write(carpeta.join("LEEME.txt"), "mis notas").unwrap();
    escribir(&carpeta, "temas/noche.json", TEMA.as_bytes());
    preparar(&carpeta).unwrap();
    assert_eq!(fs::read_to_string(carpeta.join("LEEME.txt")).unwrap(), "mis notas");
    assert_eq!(fs::read_to_string(carpeta.join("temas/noche.json")).unwrap(), TEMA);
}

#[test]
fn lee_temas_reglas_estilos_y_scripts_en_orden_y_explica_lo_omitido() {
    let tmp = tempfile::tempdir().unwrap();
    let c = tmp.path();
    escribir(c, "temas/noche.json", TEMA.as_bytes());
    escribir(c, "temas/roto.json", b"{\"schema\": ");
    escribir(c, "temas/con espacio.json", TEMA.as_bytes());
    escribir(c, "temas/.oculto.json", TEMA.as_bytes());
    escribir(c, "reglas/river.json", format!("\u{feff}{REGLA}").as_bytes());
    escribir(c, "estilos/20-tarjetas.css", b".stat-card{border-radius:2px}");
    escribir(c, "estilos/10-base.css", b":root{--x:1}");
    escribir(c, "estilos/nota.txt", b"no es css");
    escribir(c, "scripts/contador.js", b"aiSuited.alListo(()=>{});");
    escribir(c, "scripts/grande.js", &vec![b' '; MAX_BYTES as usize + 1]);
    fs::create_dir_all(c.join("scripts/carpeta.js")).unwrap();

    let inv = inventario(Some(c));
    assert!(inv.activa);
    assert_eq!(inv.temas.len(), 1);
    assert_eq!(inv.temas[0].archivo, "temas/noche.json");
    assert_eq!(inv.temas[0].datos["name"], "Noche");
    assert_eq!(inv.reglas.len(), 1, "el BOM de los editores de Windows no impide leer la regla");
    assert_eq!(inv.reglas[0].datos["kind"], "filter");
    assert_eq!(inv.estilos, ["10-base.css", "20-tarjetas.css"]);
    assert_eq!(inv.scripts, ["contador.js"]);
    let avisos = inv.avisos.join("\n");
    assert!(avisos.contains("temas/roto.json: JSON inválido"), "{avisos}");
    assert!(avisos.contains("temas/con espacio.json"), "{avisos}");
    assert!(avisos.contains("estilos/nota.txt"), "{avisos}");
    assert!(avisos.contains("scripts/grande.js: se omite; pesa más de 256 KB"), "{avisos}");
    assert!(!avisos.contains(".oculto"), "{avisos}");
}

#[test]
fn sin_carpeta_o_en_modo_seguro_no_carga_nada() {
    let tmp = tempfile::tempdir().unwrap();
    let inv = inventario(None);
    assert!(!inv.activa && inv.temas.is_empty() && inv.scripts.is_empty());
    let apagada = resolver(tmp.path(), Some(tmp.path().to_str().unwrap()), Some("1"));
    assert!(inventario(apagada.as_deref()).scripts.is_empty());
    let inexistente = inventario(Some(&tmp.path().join("no-existe")));
    assert!(inexistente.activa && inexistente.avisos.is_empty());
}

#[test]
fn limita_la_cantidad_de_archivos_por_subcarpeta() {
    let tmp = tempfile::tempdir().unwrap();
    for i in 0..MAX_ARCHIVOS + 3 {
        escribir(tmp.path(), &format!("estilos/{i:03}.css"), b"");
    }
    let inv = inventario(Some(tmp.path()));
    assert_eq!(inv.estilos.len(), MAX_ARCHIVOS);
    assert_eq!(inv.estilos[0], "000.css");
    assert!(inv.avisos.iter().any(|a| a.starts_with("estilos: se leen los primeros")));
}

#[test]
fn el_protocolo_solo_sirve_estilos_y_scripts_de_la_carpeta() {
    let tmp = tempfile::tempdir().unwrap();
    let c = tmp.path().join("personalizacion");
    escribir(&c, "estilos/a.css", b"body{}");
    escribir(&c, "scripts/b.js", b"1");
    escribir(&c, "temas/t.json", TEMA.as_bytes());
    escribir(tmp.path(), "secreto.js", b"fuera");
    let (ruta, mime) = archivo_servible(&c, "/estilos/a.css").unwrap();
    assert_eq!((ruta, mime), (c.join("estilos/a.css"), "text/css; charset=utf-8"));
    assert_eq!(archivo_servible(&c, "scripts/b.js").unwrap().1, "text/javascript; charset=utf-8");
    for malo in [
        "/temas/t.json",
        "/scripts/../../secreto.js",
        "/scripts/..%2F..%2Fsecreto.js",
        "/scripts/sub/b.js",
        "/scripts/b.css",
        "/estilos/no-existe.css",
        "/LEEME.txt",
        "/",
        "",
    ] {
        assert!(archivo_servible(&c, malo).is_none(), "{malo}");
    }
}

#[cfg(unix)]
#[test]
fn un_enlace_en_la_carpeta_se_trata_como_el_archivo_al_que_apunta() {
    // Quien enlaza un archivo de su propio repo a la carpeta lo ve cargado; un enlace a
    // una carpeta o a algo que ya no existe no se sirve.
    let tmp = tempfile::tempdir().unwrap();
    let c = tmp.path().join("p");
    escribir(tmp.path(), "repo/mio.css", b"a{}");
    fs::create_dir_all(c.join("estilos")).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("repo/mio.css"), c.join("estilos/mio.css")).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("repo"), c.join("estilos/dir.css")).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("nada.css"), c.join("estilos/roto.css")).unwrap();
    let inv = inventario(Some(&c));
    assert_eq!(inv.estilos, ["mio.css"]);
    assert!(archivo_servible(&c, "/estilos/mio.css").is_some());
    assert!(archivo_servible(&c, "/estilos/dir.css").is_none());
    assert!(archivo_servible(&c, "/estilos/roto.css").is_none());
}
