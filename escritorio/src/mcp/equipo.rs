//! Especificaciones locales para orientar la elección de edición desde `mcp config`.

const GIB: u64 = 1024 * 1024 * 1024;
// El sistema puede reservar parte de la RAM de un equipo vendido con 8 GiB.
const RAM_PARA_COMPLETA: u64 = 7 * GIB;
const CPU_PARA_COMPLETA: usize = 4;

pub fn resumen() -> String {
    let ram = ram_bytes();
    let cpu = std::thread::available_parallelism().ok().map(usize::from);
    let memoria = ram.map_or_else(
        || "sin detectar".into(),
        |bytes| format!("{:.1} GiB", bytes as f64 / GIB as f64),
    );
    let procesadores = cpu.map_or_else(|| "sin detectar".into(), |n| n.to_string());
    format!(
        "Equipo local: {} ({}), RAM total: {memoria}, procesadores lógicos disponibles: {procesadores}.\n{}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        sugerencia(ram, cpu)
    )
}

fn sugerencia(ram: Option<u64>, cpu: Option<usize>) -> &'static str {
    if ram.is_some_and(|memoria| memoria < RAM_PARA_COMPLETA)
        || cpu.is_some_and(|n| n < CPU_PARA_COMPLETA)
    {
        "Edición sugerida: aiSuited Lite (menos de 7 GiB de RAM o de 4 procesadores lógicos disponibles)."
    } else if ram.is_some() && cpu.is_some() {
        "Edición sugerida: aiSuited (al menos 7 GiB de RAM y 4 procesadores lógicos disponibles)."
    } else {
        "Edición sugerida: aiSuited Lite (faltan datos del equipo para recomendar la edición completa)."
    }
}

#[cfg(target_os = "linux")]
fn ram_bytes() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let total = info
        .lines()
        .find_map(|linea| linea.strip_prefix("MemTotal:"))?;
    total
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

#[cfg(target_os = "macos")]
fn ram_bytes() -> Option<u64> {
    let salida = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    if !salida.status.success() {
        return None;
    }
    std::str::from_utf8(&salida.stdout)
        .ok()?
        .trim()
        .parse()
        .ok()
}

#[cfg(windows)]
fn ram_bytes() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut memoria = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // La estructura vive durante toda la llamada y dwLength incluye su tamaño en bytes.
    (unsafe { GlobalMemoryStatusEx(&mut memoria) } != 0).then_some(memoria.ullTotalPhys)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn ram_bytes() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recomienda_una_edicion_segun_ram_y_cpu() {
        assert!(sugerencia(Some(7 * GIB), Some(4)).starts_with("Edición sugerida: aiSuited ("));
        assert!(sugerencia(Some(7 * GIB - 1), Some(8)).contains("aiSuited Lite"));
        assert!(sugerencia(Some(16 * GIB), Some(3)).contains("aiSuited Lite"));
        assert!(sugerencia(None, Some(8)).contains("faltan datos"));
        assert!(sugerencia(Some(16 * GIB), None).contains("faltan datos"));
        assert!(sugerencia(None, Some(2)).contains("menos de"));
    }
}
