//! Además de preparar Tauri, deja dentro del programa la fecha de la versión y su commit corto,
//! que muestra «Acerca de aiSuited» y usa el aviso de versión vieja.
//!
//! La fecha es la del commit con el que se compila (en la zona horaria de quien lo hizo), no el
//! reloj de la máquina que compila: la misma versión dice siempre la misma fecha. Sin git (por
//! ejemplo, desde un paquete de fuentes), se usa `SOURCE_DATE_EPOCH` si existe; si no, el programa
//! no tiene fecha y no avisa.

use std::process::Command;

fn main() {
    #[cfg(feature = "desktop")]
    tauri_build::build();
    version_info();
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
}

/// Fecha civil (AAAA-MM-DD) en UTC de un instante Unix, sin dependencias.
fn utc_date(seconds: i64) -> String {
    // Algoritmo de días civiles de Howard Hinnant (dominio público).
    let days = seconds.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn version_info() {
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    // Se vuelve a calcular al cambiar de commit o de rama (también en un worktree).
    for path in ["HEAD", "logs/HEAD"] {
        if let Some(file) = git(&["rev-parse", "--path-format=absolute", "--git-path", path]) {
            println!("cargo:rerun-if-changed={file}");
        }
    }
    let from_git = git(&["log", "-1", "--format=%cd", "--date=short"]).filter(|d| valid_date(d));
    let date = from_git.or_else(|| {
        std::env::var("SOURCE_DATE_EPOCH")
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .map(utc_date)
    });
    let commit = git(&["rev-parse", "--short=7", "HEAD"])
        .filter(|c| c.len() <= 40 && c.bytes().all(|b| b.is_ascii_hexdigit()));
    println!("cargo:rustc-env=AISUITED_FECHA_VERSION={}", date.unwrap_or_default());
    println!("cargo:rustc-env=AISUITED_COMMIT={}", commit.unwrap_or_default());
}
