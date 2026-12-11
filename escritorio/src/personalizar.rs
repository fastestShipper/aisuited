//! Puente del escritorio con la capa de personalización (`aisuited::personalizacion`).
//!
//! Al arrancar se resuelve y prepara la carpeta. La interfaz pide el inventario con el
//! comando `personalizacion` y carga `estilos/` y `scripts/` por el protocolo
//! `aisuited-personal`, que solo entrega esas dos subcarpetas.
use aisuited::personalizacion::{self, Inventario};
use std::path::PathBuf;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager, Runtime, UriSchemeContext};

/// La carpeta elegida al arrancar; `None` en modo seguro o sin datos de la app.
pub struct Carpeta(pub Option<PathBuf>);

pub fn iniciar<R: Runtime>(app: &AppHandle<R>) -> Carpeta {
    let carpeta = app.path().app_data_dir().ok().and_then(|datos| personalizacion::carpeta(&datos));
    if let Some(carpeta) = &carpeta {
        // Si no se puede crear (disco de solo lectura), la app sigue sin personalización.
        let _ = personalizacion::preparar(carpeta);
    }
    Carpeta(carpeta)
}

#[tauri::command]
pub async fn personalizacion(app: AppHandle) -> Inventario {
    let carpeta = app.state::<Carpeta>().0.clone();
    tauri::async_runtime::spawn_blocking(move || personalizacion::inventario(carpeta.as_deref()))
        .await
        .unwrap_or_default()
}

pub fn servir<R: Runtime>(contexto: UriSchemeContext<'_, R>, peticion: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let carpeta = contexto.app_handle().state::<Carpeta>().0.clone();
    let archivo = carpeta
        .as_deref()
        .and_then(|c| personalizacion::archivo_servible(c, peticion.uri().path()))
        .and_then(|(ruta, mime)| std::fs::read(ruta).ok().map(|bytes| (bytes, mime)));
    let respuesta = match archivo {
        Some((bytes, mime)) => Response::builder()
            .header(header::CONTENT_TYPE, mime)
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .body(bytes),
        None => Response::builder().status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    respuesta.unwrap_or_else(|_| Response::new(Vec::new()))
}
