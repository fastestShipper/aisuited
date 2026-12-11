use std::env;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

const WEBKIT_OVERRIDE: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";

pub(crate) fn configure_before_webkit() {
    let override_present = env::var_os(WEBKIT_OVERRIDE).is_some();
    let explicit_software = matches!(env::var("LIBGL_ALWAYS_SOFTWARE").as_deref(), Ok("1" | "true"))
        || matches!(env::var("GALLIUM_DRIVER").as_deref(), Ok("llvmpipe"));
    if !should_relaunch(override_present, explicit_software, || has_graphics_device(Path::new("/dev"))) {
        return;
    }

    // Wry starts navigation while constructing its WebView. Start with the setting
    // already present, without changing the process environment from Rust.
    let mut arguments = env::args_os();
    let mut command = Command::new("/proc/self/exe");
    if let Some(original_program) = arguments.next() {
        command.arg0(original_program);
    }
    let error = command.args(arguments).env(WEBKIT_OVERRIDE, "1").exec();
    eprintln!("Se conserva la composición predeterminada. {error}");
}

fn should_relaunch(
    override_present: bool,
    explicit_software: bool,
    has_device: impl FnOnce() -> io::Result<bool>,
) -> bool {
    !override_present && (explicit_software || matches!(has_device(), Ok(false)))
}

fn has_graphics_device(dev: &Path) -> io::Result<bool> {
    for name in ["nvidiactl", "dxg", "mali0"] {
        if dev.join(name).try_exists()? {
            return Ok(true);
        }
    }

    let entries = match fs::read_dir(dev.join("dri")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if ["renderD", "card"].into_iter().any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        }) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_explicit_webkit_override_even_when_software_is_requested() {
        assert!(!should_relaunch(true, true, || panic!("no hace falta buscar la GPU")));
    }

    #[test]
    fn enables_the_setting_for_explicit_software_or_known_absence_of_gpu() {
        assert!(should_relaunch(false, true, || panic!("no hace falta buscar la GPU")));
        assert!(should_relaunch(false, false, || Ok(false)));
    }

    #[test]
    fn preserves_default_compositing_with_graphics_hardware_or_unknown_state() {
        assert!(!should_relaunch(false, false, || Ok(true)));
        assert!(!should_relaunch(false, false, || Err(io::ErrorKind::PermissionDenied.into())));
    }

    #[test]
    fn detects_drm_and_non_drm_graphics_devices() {
        let devices = tempfile::tempdir().unwrap();
        let dri = devices.path().join("dri");
        assert!(!has_graphics_device(devices.path()).unwrap());

        fs::create_dir(&dri).unwrap();
        fs::write(dri.join("renderDocs"), []).unwrap();
        assert!(!has_graphics_device(devices.path()).unwrap());

        fs::write(dri.join("renderD128"), []).unwrap();
        assert!(has_graphics_device(devices.path()).unwrap());

        let legacy = tempfile::tempdir().unwrap();
        fs::write(legacy.path().join("nvidiactl"), []).unwrap();
        assert!(has_graphics_device(legacy.path()).unwrap());
    }
}
