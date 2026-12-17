#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Mutex;

use aisuited::library::{IDENTITY_MISMATCH, LibraryResult};
use aisuited::{HandSummary, HandView, ImportCounts, Library, Mark};
use tauri::{
    AppHandle, DragDropEvent, Emitter, Manager, Url, WebviewWindow, WindowEvent,
    WebviewWindowBuilder, webview::NewWindowResponse,
};

#[cfg(target_os = "linux")]
mod linux_compositing;

mod practica;
mod perfiles;
mod estudio;
mod exportacion;
mod historia;
mod personalizar;
mod navegador;

const MAIN_WINDOW: &str = "main";
/// aiSuited Lite se compila con `tauri.lite.conf.json`, que cambia el identificador.
/// Comparte el código y la interfaz; ui/edicion.js fija la interfaz Ultra Light.
const LITE_IDENTIFIER: &str = "app.aisuited.lite";

fn edition(identifier: &str) -> &'static str {
    if identifier == LITE_IDENTIFIER { "lite" } else { "aisuited" }
}

/// Corre al crear cada documento de la ventana, antes que index.html. aiSuited solo recibe su
/// edición. Lite, además, fija Ultra Light en `<html>` desde que existe (edicion_lite.js): al
/// recargar por idioma, perfil, copia o práctica no hay un instante con el tema regular.
fn edition_script(identifier: &str) -> String {
    let edition = edition(identifier);
    let script = format!("window.__AISUITED_EDICION__ = '{edition}';");
    if edition == "lite" {
        format!("{script}\n{}", include_str!("edicion_lite.js"))
    } else {
        script
    }
}

async fn library<T: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&mut Library) -> LibraryResult<T> + Send + 'static,
) -> Result<T, String> {
    let generation = practica::generation(&app);
    library_at(app, generation, operation).await
}

async fn library_at<T: Send + 'static>(
    app: AppHandle, generation: u64,
    operation: impl FnOnce(&mut Library) -> LibraryResult<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<practica::Perfiles>>();
        let mut library = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if practica::generation(&app) != generation { return Err("La biblioteca seleccionada ha cambiado.".into()); }
        operation(library.current()).map_err(|error| error.to_string())
    })
    .await
    .map_err(|_| "No se pudo completar la operación en la biblioteca.".to_owned())?
}

async fn import_paths(app: AppHandle, generation: u64, paths: Vec<PathBuf>) -> Result<ImportCounts, String> {
    library_at(app, generation, move |library| library.import_paths(&paths))
        .await
        .map_err(|error| {
            if error == IDENTITY_MISMATCH {
                error
            } else {
                "No se pudo importar la sesión.".to_owned()
            }
        })
}

#[tauri::command]
async fn import_files(app: AppHandle, window: WebviewWindow) -> Result<ImportCounts, String> {
    let generation = practica::personal(&app)?;
    let Some(files) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Importar historiales de una sesión terminada")
        .add_filter("Historiales de poker", &["txt", "xml", "log", "hh", "dat", "zip", "rar"])
        .pick_files()
        .await
    else {
        return Ok(ImportCounts::default());
    };
    let paths = files.iter().map(|file| file.path().to_owned()).collect();
    import_paths(app, generation, paths).await
}

#[tauri::command]
async fn list_hands(
    app: AppHandle,
    river_call_lost: bool,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<Vec<HandSummary>, String> {
    library(app, move |library| library.list_hands(river_call_lost, offset, limit)).await
}

#[tauri::command]
async fn get_hand(app: AppHandle, id: String) -> Result<HandView, String> {
    library(app, move |library| library.hand_view(&id)).await
}

#[tauri::command]
async fn save_mark(app: AppHandle, id: String, step: u32) -> Result<(), String> {
    library(app, move |library| library.save_mark(&id, step)).await
}

#[tauri::command]
async fn resume_mark(app: AppHandle) -> Result<Option<Mark>, String> {
    library(app, |library| library.resume_mark()).await
}

fn is_packaged_url(url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    if url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    matches!(
        (url.scheme(), url.host_str()),
        ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
    )
}

/// «Acerca de aiSuited»: versión (la del empaquetado, que es la de Cargo.toml), edición, sistema,
/// commit y fecha de la versión. No consulta internet.
#[tauri::command]
fn acerca_de(app: AppHandle) -> aisuited::acerca::Acerca {
    aisuited::acerca::acerca(&app.package_info().version.to_string(), edition(&app.config().identifier))
}

/// Abre en el navegador del jugador una página de la lista fija de `acerca::pagina`. Nunca dentro
/// de la ventana de la app, y nunca una dirección que llegue de la interfaz.
#[tauri::command]
fn abrir_pagina(destino: String, idioma: String) -> Result<(), String> {
    // Si el sistema no puede abrirla, la interfaz muestra la dirección para escribirla a mano.
    let url = aisuited::acerca::pagina(&destino, &idioma).ok_or_else(String::new)?;
    navegador::abrir(url).map_err(|_| url.to_owned())
}

#[tauri::command]
fn pedidos_demo_local() -> bool {
    option_env!("AISUITED_PEDIDOS_DEMO") == Some("1")
}

/// `aisuited --mano ID [--paso N]`: el conector MCP abre así una mano en el replayer.
fn requested_hand(args: &[std::ffi::OsString]) -> Option<(String, u32)> {
    let position = args.iter().position(|a| a == "--mano")?;
    let id = args.get(position + 1)?.to_str()?;
    let valid = (1..=128).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b));
    if !valid {
        return None;
    }
    let step = args
        .iter()
        .position(|a| a == "--paso")
        .and_then(|p| args.get(p + 1)?.to_str()?.parse().ok())
        .unwrap_or(0);
    Some((id.to_owned(), step))
}

fn main() {
    let context = tauri::generate_context!();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "mcp") {
        // aiSuited Lite se compila con otro identificador: su conector lee la biblioteca de Lite.
        aisuited::mcp::fijar_identificador(&context.config().identifier);
        std::process::exit(aisuited::mcp::principal(&args[1..]));
    }
    // Se entrega una sola vez a la ventana: una recarga no vuelve a abrir la mano.
    let open_hand = requested_hand(&args).map(|(id, step)| {
        let request = serde_json::json!({ "id": id, "paso": step }).to_string();
        format!(
            "if (sessionStorage.getItem('aiSuited.abrirManoLeida') === null) {{ sessionStorage.setItem('aiSuited.abrirManoLeida', '1'); sessionStorage.setItem('aiSuited.abrirMano', {}); }}",
            serde_json::Value::String(request)
        )
    });

    #[cfg(target_os = "linux")]
    linux_compositing::configure_before_webkit();

    tauri::Builder::default()
        .register_uri_scheme_protocol(aisuited::personalizacion::PROTOCOLO, personalizar::servir)
        .setup(move |app| {
            let directory = app.path().app_data_dir()?;
            let registry=perfiles::Registry::open(&directory).map_err(std::io::Error::other)?;
            let profile_id=registry.selected();
            app.manage(Mutex::new(practica::Perfiles::new(registry.open_selected().map_err(std::io::Error::other)?)));
            app.manage(Mutex::new(registry));
            app.manage(std::sync::atomic::AtomicU64::new(0));
            app.manage(historia::SavedSpot::default());
            app.manage(personalizar::iniciar(app.handle()));
            let window = app.config().app.windows.iter()
                .find(|window| window.label == MAIN_WINDOW)
                .ok_or_else(|| std::io::Error::other("Falta la configuración de la ventana principal."))?;
            WebviewWindowBuilder::from_config(app, window)?
                .initialization_script(edition_script(&app.config().identifier))
                .initialization_script(format!("if (sessionStorage.getItem('aiSuited.profileId') === null) sessionStorage.setItem('aiSuited.profileId', '{profile_id}');{}", open_hand.as_deref().unwrap_or_default()))
                .on_navigation(is_packaged_url)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Tauri entrega el arrastre de un WebviewWindow como evento de ventana.
            let (MAIN_WINDOW, WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. })) =
                (window.label(), event)
            else {
                return;
            };
            let app = window.app_handle().clone();
            let Ok(generation) = practica::personal(&app) else { return };
            let paths = paths.clone();
            tauri::async_runtime::spawn(async move {
                match import_paths(app.clone(), generation, paths).await {
                    Ok(counts) => {
                        let _ = app.emit("import-complete", counts);
                    }
                    Err(error) => {
                        let _ = app.emit("import-error", error);
                    }
                }
            });
        })
        .invoke_handler(tauri::generate_handler![
            acerca_de,
            abrir_pagina,
            pedidos_demo_local,
            import_files,
            list_hands,
            get_hand,
            save_mark,
            resume_mark,
            practica::start_practice, practica::end_practice, practica::practice_active,
            estudio::review_marks, estudio::update_review, estudio::decision,
            perfiles::player_profiles, perfiles::select_player_profile,
            estudio::study_report,
            estudio::study_sessions,
            estudio::result_graph,
            estudio::study_count,
            estudio::recalc_status,
            estudio::recalc_step,
            estudio::time_notice, estudio::dismiss_time_notice,
            exportacion::export_study_csv,
            historia::save_spot_png,
            historia::save_spot_series,
            historia::reveal_spot_png,
            historia::copy_spot_png,
            estudio::study_hands,
            estudio::library_sources,
            estudio::add_source,
            estudio::refresh_sources,
            estudio::remove_source,
            estudio::library_backup,
            estudio::backup_status,
            estudio::library_restore,
            estudio::tournament_report,
            estudio::set_tournament_amounts,
            estudio::get_preferences,
            estudio::vocabulary,
            estudio::set_preferences,
            personalizar::personalizacion,
        ])
        .run(context)
        .expect("No se pudo iniciar aiSuited");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_packaged_interface_and_initial_blank_page_can_load() {
        for url in [
            "tauri://localhost/",
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "https://tauri.localhost/index.html",
            "about:blank",
        ] {
            assert!(is_packaged_url(&Url::parse(url).unwrap()), "{url}");
        }
        for url in [
            "https://example.test/",
            "http://localhost:8080/",
            "tauri://other.test/",
            "http://tauri.localhost:8080/",
            "file:///demo/index.html",
            "about:home",
        ] {
            assert!(!is_packaged_url(&Url::parse(url).unwrap()), "{url}");
        }
    }

    /// JSON Merge Patch (RFC 7396), como aplica Tauri `--config`.
    fn merge(base: &mut serde_json::Value, patch: &serde_json::Value) {
        match (base, patch) {
            (serde_json::Value::Object(base), serde_json::Value::Object(patch)) => {
                for (key, value) in patch {
                    if value.is_null() { base.remove(key); }
                    else { merge(base.entry(key.clone()).or_insert(serde_json::Value::Null), value); }
                }
            }
            (base, patch) => *base = patch.clone(),
        }
    }

    #[test]
    fn la_version_que_se_muestra_es_la_de_cargo() {
        // «Acerca de» lee la versión del empaquetado: tiene que ser la misma de Cargo.toml.
        let normal: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(normal["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn actualizar_no_cambia_la_carpeta_de_datos_ni_la_de_instalacion() {
        // El identificador es el nombre de la carpeta de la biblioteca y de la configuración
        // (perfiles, marcas, preferencias, localStorage): si cambia, la versión nueva abre vacía.
        // El nombre del producto fija la carpeta de instalación en Windows, donde el instalador
        // nuevo reemplaza al viejo, y el modo por usuario no pide permisos de administrador.
        let normal: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let lite: serde_json::Value = serde_json::from_str(include_str!("../tauri.lite.conf.json")).unwrap();
        assert_eq!(normal["identifier"], "app.aisuited.solo.hito1");
        assert_eq!(lite["identifier"], LITE_IDENTIFIER);
        assert_ne!(normal["identifier"], lite["identifier"], "aiSuited y Lite no comparten configuración");
        assert_eq!(normal["productName"], "aiSuited");
        assert_eq!(lite["productName"], "aiSuited Lite");
        assert_eq!(normal["bundle"]["windows"]["nsis"]["installMode"], "currentUser");
        assert!(lite["bundle"]["windows"]["nsis"].is_null(), "Lite usa el mismo instalador por usuario");
    }

    #[test]
    fn lite_is_a_separate_app_with_the_same_window_and_security() {
        let normal: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let overlay: serde_json::Value = serde_json::from_str(include_str!("../tauri.lite.conf.json")).unwrap();
        let mut lite = normal.clone();
        merge(&mut lite, &overlay);
        assert_eq!(lite["identifier"], LITE_IDENTIFIER);
        assert_ne!(normal["identifier"], lite["identifier"], "Lite debe instalarse junto a la normal");
        assert_eq!(lite["productName"], "aiSuited Lite");
        assert_eq!(lite["mainBinaryName"], "aisuited-lite");
        assert_eq!(lite["version"], normal["version"]);
        assert_eq!(edition(lite["identifier"].as_str().unwrap()), "lite");
        assert_eq!(edition(normal["identifier"].as_str().unwrap()), "aisuited");
        // La ventana y la seguridad son las mismas; solo cambia el título.
        let mut window = lite["app"]["windows"][0].clone();
        assert_eq!(window["title"], "aiSuited Lite");
        window["title"] = normal["app"]["windows"][0]["title"].clone();
        assert_eq!(window, normal["app"]["windows"][0]);
        assert_eq!(lite["app"]["security"], normal["app"]["security"]);
        assert_eq!(lite["bundle"]["resources"], normal["bundle"]["resources"]);
    }

    #[test]
    fn the_interface_reads_the_edition_before_any_other_script() {
        let index = include_str!("../../ui/index.html");
        let first = index.find("<script src=").unwrap();
        assert!(index[first..].starts_with("<script src=\"edicion.js\""));
        assert!(include_str!("../../ui/edicion.js").contains("__AISUITED_EDICION__ === \"lite\""));
    }

    #[test]
    fn la_edicion_se_aplica_al_crear_cada_documento() {
        // Una recarga (el idioma, por ejemplo) no debe dejar ver el data-theme de index.html en Lite.
        let lite = edition_script(LITE_IDENTIFIER);
        assert!(lite.starts_with("window.__AISUITED_EDICION__ = 'lite';\n"));
        assert!(lite.ends_with(include_str!("edicion_lite.js")));
        // aiSuited recibe exactamente lo de siempre.
        assert_eq!(
            edition_script("app.aisuited.solo.hito1"),
            "window.__AISUITED_EDICION__ = 'aisuited';"
        );
    }

    #[test]
    fn la_ventana_solo_conecta_con_la_app_y_el_formulario_y_la_personalizacion_no_abre_la_red() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let csp = config["app"]["security"]["csp"].as_str().unwrap();
        let directiva = |nombre: &str| {
            csp.split(';').map(str::trim).find(|d| d.split_whitespace().next() == Some(nombre)).unwrap_or("").to_owned()
        };
        // SECURITY.md promete esta lista: si cambia, hay que actualizar el documento.
        assert_eq!(directiva("connect-src"), "connect-src 'self' ipc: http://ipc.localhost https://aisuited.net/api/pedidos");
        assert_eq!(directiva("default-src"), "default-src 'self'");
        for nombre in ["script-src", "style-src"] {
            let d = directiva(nombre);
            assert!(d.contains("aisuited-personal:") && d.contains("http://aisuited-personal.localhost"), "{d}");
            assert!(!d.contains("unsafe") && !d.contains("https:") && !d.contains('*'), "{d}");
        }
    }

    #[test]
    fn only_a_plain_hand_id_from_the_mcp_connector_opens_the_replayer() {
        let args = |list: &[&str]| list.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        assert_eq!(requested_hand(&args(&["--mano", "h1-a2fb", "--paso", "3"])), Some(("h1-a2fb".into(), 3)));
        assert_eq!(requested_hand(&args(&["--mano", "h1-a2fb"])), Some(("h1-a2fb".into(), 0)));
        assert_eq!(requested_hand(&args(&["--mano", "h1');alert(1);//"])), None);
        assert_eq!(requested_hand(&args(&["--mano"])), None);
        assert_eq!(requested_hand(&args(&[])), None);
    }

    #[test]
    fn creates_the_single_local_window_with_the_navigation_handlers_and_native_drop() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let windows = config["app"]["windows"].as_array().unwrap();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0]["label"], MAIN_WINDOW);
        assert_eq!(windows[0]["url"], "index.html");
        assert_eq!(windows[0]["create"], false);
        assert_eq!(windows[0]["dragDropEnabled"], true);
    }
}
