//! «Acerca de aiSuited»: la versión que corre, de cuándo es y adónde ir a ver si hay otra.
//!
//! Nada de esto se conecta a internet. La fecha de la versión es la del commit con el que se
//! compiló (la deja `build.rs`), y la app compara esa fecha con la de la computadora. Los enlaces
//! no se abren en la app: se le pasan al navegador del jugador, y solo los de esta lista fija.

use serde::Serialize;

/// Variable solo para pruebas: hace como si hoy fuera esa fecha (AAAA-MM-DD) para ver el aviso
/// de versión vieja sin cambiar el reloj del equipo.
pub const PRUEBA_HOY: &str = "AISUITED_PRUEBA_HOY";

/// Fecha de esta versión (AAAA-MM-DD), si se compiló desde git o con `SOURCE_DATE_EPOCH`.
pub fn fecha_version() -> Option<&'static str> {
    option_env!("AISUITED_FECHA_VERSION").filter(|f| fecha_valida(f))
}

/// Commit corto con el que se compiló, si se compiló desde git.
pub fn commit() -> Option<&'static str> {
    option_env!("AISUITED_COMMIT")
        .filter(|c| (4..=40).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Fecha simulada por la variable de pruebas, si es una fecha válida.
pub fn hoy_de_prueba() -> Option<String> {
    std::env::var(PRUEBA_HOY).ok().filter(|f| fecha_valida(f))
}

/// AAAA-MM-DD con un mes y un día posibles para ese mes.
pub fn fecha_valida(fecha: &str) -> bool {
    let b = fecha.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let numero = |r: std::ops::Range<usize>| fecha.get(r).and_then(|s| s.parse::<u32>().ok());
    let (Some(anio), Some(mes), Some(dia)) = (numero(0..4), numero(5..7), numero(8..10)) else {
        return false;
    };
    if !fecha.bytes().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let bisiesto = anio % 4 == 0 && (anio % 100 != 0 || anio % 400 == 0);
    let dias = match mes {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if bisiesto => 29,
        2 => 28,
        _ => return false,
    };
    anio >= 2000 && (1..=dias).contains(&dia)
}

/// El sistema en palabras: «Linux x86_64», «Windows x86_64», «macOS aarch64».
pub fn sistema() -> String {
    let nombre = match std::env::consts::OS {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        otro => otro,
    };
    format!("{nombre} {}", std::env::consts::ARCH)
}

/// Lo que muestra «Acerca de aiSuited».
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Acerca {
    pub version: String,
    /// "aisuited" o "lite".
    pub edicion: String,
    pub sistema: String,
    pub commit: Option<String>,
    pub fecha: Option<String>,
    /// Solo en pruebas (`AISUITED_PRUEBA_HOY`): la fecha que la app usa como hoy.
    pub hoy_prueba: Option<String>,
}

pub fn acerca(version: &str, edicion: &str) -> Acerca {
    Acerca {
        version: version.to_owned(),
        edicion: edicion.to_owned(),
        sistema: sistema(),
        commit: commit().map(str::to_owned),
        fecha: fecha_version().map(str::to_owned),
        hoy_prueba: hoy_de_prueba(),
    }
}

/// Las únicas páginas que la app le pide abrir al navegador.
pub fn pagina(destino: &str, idioma: &str) -> Option<&'static str> {
    let ingles = idioma != "es" && idioma != "pt";
    Some(match (destino, idioma) {
        ("web", "pt") => "https://aisuited.net/pt/",
        ("web", _) if ingles => "https://aisuited.net/en/",
        ("web", _) => "https://aisuited.net/",
        ("descargas", "pt") => "https://aisuited.net/pt/baixar",
        ("descargas", _) if ingles => "https://aisuited.net/en/download",
        ("descargas", _) => "https://aisuited.net/descargar",
        ("codigo", _) => "https://github.com/fastestShipper/aisuited",
        ("licencia", _) => "https://github.com/fastestShipper/aisuited/blob/main/LICENSE",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_fecha_tiene_que_existir() {
        for ok in ["2026-12-20", "2028-02-29", "2027-01-01"] {
            assert!(fecha_valida(ok), "{ok}");
        }
        for mal in ["2026-02-29", "2026-13-01", "2026-12-32", "2026-12-2", "20261220", "2026-1a-20", "", "1999-01-01"] {
            assert!(!fecha_valida(mal), "{mal}");
        }
    }

    #[test]
    fn solo_abre_paginas_de_la_lista() {
        assert_eq!(pagina("descargas", "es"), Some("https://aisuited.net/descargar"));
        assert_eq!(pagina("descargas", "en"), Some("https://aisuited.net/en/download"));
        assert_eq!(pagina("descargas", "ru"), Some("https://aisuited.net/en/download"));
        assert_eq!(pagina("descargas", "pt"), Some("https://aisuited.net/pt/baixar"));
        assert_eq!(pagina("licencia", "zh"), Some("https://github.com/fastestShipper/aisuited/blob/main/LICENSE"));
        assert_eq!(pagina("https://example.test/", "es"), None);
        assert_eq!(pagina("", "es"), None);
        for destino in ["web", "descargas", "codigo", "licencia"] {
            for idioma in ["es", "en", "pt", "de", "zh", "ru"] {
                let url = pagina(destino, idioma).unwrap();
                assert!(url.starts_with("https://aisuited.net/") || url.starts_with("https://github.com/fastestShipper/aisuited"), "{url}");
            }
        }
    }

    #[test]
    fn la_version_trae_su_fecha_y_su_commit() {
        // Este crate se compila desde git: build.rs deja la fecha del commit y su hash corto.
        let datos = acerca("9.9.9", "lite");
        assert_eq!(datos.version, "9.9.9");
        assert_eq!(datos.edicion, "lite");
        if let Some(fecha) = &datos.fecha {
            assert!(fecha_valida(fecha), "{fecha}");
        }
        if let Some(commit) = &datos.commit {
            assert!((4..=40).contains(&commit.len()), "{commit}");
        }
        assert!(!datos.sistema.is_empty());
    }
}
