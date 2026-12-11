//! Interbloqueo pospartida. Solo se compara el nombre exacto de ejecutables
//! conocidos. Nunca se abre una ventana, una mesa ni el historial del cliente.
use crate::library::LibraryResult;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CLIENTS: &[&str] = &[
    "pokerstars",
    "pokerstars.exe",
    "pokerstars.eu.exe",
    "pokerstars.fr.exe",
    "ggpoker",
    "ggpoker.exe",
    "ggnet.exe",
    "natural8.exe",
    "coinpoker",
    "coinpoker.exe",
    "americascardroom.exe",
    "americas cardroom.exe",
    "blackchippoker.exe",
    "black chip poker.exe",
    "acrpoker",
    "acrpoker.exe",
    "bet365poker.exe",
    "williamhillpoker.exe",
    "titanpoker.exe",
    "partypoker.exe",
    "888poker.exe",
];

fn is_client(name: &str) -> bool {
    CLIENTS.iter().any(|known| name.eq_ignore_ascii_case(known))
}

#[cfg(target_os = "linux")]
fn client_open() -> std::io::Result<bool> {
    use std::fs;
    for proc in fs::read_dir("/proc")? {
        let proc = proc?;
        let name = proc.file_name();
        if !name.as_encoded_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        // Desaparición de un proceso entre la enumeración y la lectura es normal.
        let Ok(comm) = fs::read_to_string(proc.path().join("comm")) else {
            continue;
        };
        let comm = comm.trim_end_matches('\n');
        if is_client(comm) {
            return Ok(true);
        }
        let maybe_truncated = CLIENTS
            .iter()
            .any(|c| c.len() > 15 && comm.eq_ignore_ascii_case(&c[..15]));
        if maybe_truncated
            || matches!(
                comm,
                "wine" | "wine64" | "wine64-preloader" | "wine-preloader"
            )
        {
            if let Ok(bytes) = fs::read(proc.path().join("cmdline")) {
                // Wine identifica el ejecutable invitado en argv[0] o, con un
                // cargador explícito, en argv[1]. Una ruta de documento no basta.
                let mut args = bytes
                    .split(|b| *b == 0)
                    .filter_map(|b| std::str::from_utf8(b).ok());
                let base = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or("").to_owned();
                if let Some(first) = args.next().map(base) {
                    if is_client(&first) {
                        return Ok(true);
                    }
                    if matches!(
                        first.as_str(),
                        "wine" | "wine64" | "wine-preloader" | "wine64-preloader"
                    ) && args.next().is_some_and(|s| is_client(&base(s)))
                    {
                        return Ok(true);
                    }
                }
            }
        }
    }
    Ok(false)
}

#[cfg(windows)]
fn client_open() -> std::io::Result<bool> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    // Snapshot de solo lectura; se cierra en todas las rutas tras crearlo.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut has = Process32FirstW(snapshot, &mut entry);
        let result = loop {
            if has == 0 {
                let err = std::io::Error::last_os_error();
                break if err.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                    Ok(false)
                } else {
                    Err(err)
                };
            }
            let end = entry
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.szExeFile.len());
            if is_client(&String::from_utf16_lossy(&entry.szExeFile[..end])) {
                break Ok(true);
            }
            has = Process32NextW(snapshot, &mut entry);
        };
        CloseHandle(snapshot);
        result
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn client_open() -> std::io::Result<bool> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Plataforma sin verificación de clientes.",
    ))
}

fn check(open: bool) -> LibraryResult<()> {
    if open {
        Err("Cierra el cliente de poker para estudiar tus manos terminadas.".into())
    } else {
        Ok(())
    }
}

pub(crate) fn ensure_study_session() -> LibraryResult<()> {
    let open =
        client_open().map_err(|_| "No se pudo comprobar si hay un cliente de poker abierto.")?;
    check(open)
}

pub(crate) fn cached_check() -> LibraryResult<()> {
    static STATE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut state = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((time, open)) = *state {
        if time.elapsed() < Duration::from_millis(500) {
            return check(open);
        }
    }
    let open =
        client_open().map_err(|_| "No se pudo comprobar si hay un cliente de poker abierto.")?;
    *state = Some((Instant::now(), open));
    check(open)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_full_known_client_names_match() {
        assert!(is_client("PokerStars.EXE"));
        assert!(is_client("ggnet.exe"));
        assert!(!is_client("PokerStars hand.txt"));
        assert!(!is_client("casino.exe"));
        assert!(!is_client("check-PokerStars.exe"));
    }
}
