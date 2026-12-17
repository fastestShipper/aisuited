//! Comandos de escritorio para estudiar la biblioteca del jugador.
use crate::library;
use crate::{library_at, practica};
use aisuited::library::analisis::recalculo::RecalcStatus;
use aisuited::library::analisis::{StudyFilter, StudyReport};
use aisuited::library::biblioteca::{BackupInfo, TournamentRow};
use aisuited::{HandSummary, ImportCounts};
use std::path::Path;
use tauri::{AppHandle, WebviewWindow};

#[tauri::command]
pub async fn study_report(app: AppHandle, filter: StudyFilter) -> Result<StudyReport, String> {
    library(app, move |db| db.study_report(&filter)).await
}

/// El aviso de una sola vez sobre la hora de las manos importadas antes de la 0.3.0.
#[tauri::command]
pub async fn time_notice(app: AppHandle) -> Result<Option<aisuited::library::TimeNotice>, String> {
    library(app, |db| db.time_notice()).await
}

#[tauri::command]
pub async fn dismiss_time_notice(app: AppHandle) -> Result<(), String> {
    library(app, |db| db.dismiss_time_notice()).await
}

#[tauri::command]
pub async fn recalc_status(app: AppHandle) -> Result<RecalcStatus, String> {
    library(app, |db| db.recalc_status()).await
}

/// Un lote corto del recálculo: entre lotes, la biblioteca atiende a las demás vistas.
#[tauri::command]
pub async fn recalc_step(app: AppHandle) -> Result<RecalcStatus, String> {
    library(app, |db| db.recalc_step(std::time::Duration::from_millis(200))).await
}

#[tauri::command]
pub async fn study_count(app: AppHandle, filter: StudyFilter) -> Result<u64, String> {
    library(app, move |db| db.study_count(&filter)).await
}

#[tauri::command]
pub async fn study_hands(
    app: AppHandle,
    filter: StudyFilter,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<Vec<HandSummary>, String> {
    library(app, move |db| db.study_hands(&filter, offset, limit)).await
}

#[tauri::command]
pub async fn library_sources(app: AppHandle) -> Result<Vec<String>, String> {
    library(app, |db| db.sources()).await
}

#[tauri::command]
pub async fn add_source(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<ImportCounts>, String> {
    let generation = practica::personal(&app)?;
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Elegir carpeta de historiales terminados")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    library_at(app, generation, move |db| {
        db.add_source(folder.path()).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn refresh_sources(app: AppHandle) -> Result<ImportCounts, String> {
    let generation = practica::personal(&app)?;
    library_at(app, generation, |db| db.refresh_sources()).await
}

#[tauri::command]
pub async fn remove_source(app: AppHandle, path: String) -> Result<(), String> {
    let generation = practica::personal(&app)?;
    library_at(app, generation, move |db| {
        db.remove_source(Path::new(&path))
    })
    .await
}

#[tauri::command]
pub async fn library_backup(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<BackupInfo>, String> {
    let generation = practica::personal(&app)?;
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Guardar una copia de la biblioteca")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    library_at(app, generation, move |db| {
        db.backup_to(folder.path()).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn library_restore(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<BackupInfo>, String> {
    let generation = practica::personal(&app)?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Restaurar una copia de aiSuited")
        .add_filter("Biblioteca aiSuited", &["sqlite3"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    library_at(app, generation, move |db| {
        db.restore_from(file.path()).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn tournament_report(app: AppHandle) -> Result<Vec<TournamentRow>, String> {
    library(app, |db| db.tournament_report()).await
}

#[tauri::command]
pub async fn get_preferences(app: AppHandle) -> Result<serde_json::Value, String> {
    library(app, |db| db.get_preferences()).await
}

#[tauri::command]
pub async fn set_preferences(app: AppHandle, value: serde_json::Value) -> Result<(), String> {
    library(app, move |db| db.set_preferences(&value)).await
}

#[tauri::command]
pub async fn set_tournament_amounts(
    app: AppHandle,
    site: String,
    id: String,
    currency: String,
    investment: Option<f64>,
    returned: Option<f64>,
) -> Result<(), String> {
    library(app, move |db| {
        db.set_tournament_amounts(&site, &id, &currency, investment, returned)
    })
    .await
}

#[tauri::command]
pub async fn backup_status(
    app: AppHandle,
) -> Result<aisuited::library::biblioteca::BackupStatus, String> {
    library(app, |db| db.backup_status()).await
}

use aisuited::library::marcas::{Decision, ReviewPage, Status};
#[tauri::command]
pub async fn review_marks(app: AppHandle, offset: u32, limit: u32) -> Result<ReviewPage, String> {
    library(app, move |db| db.review_marks(offset, limit)).await
}
#[tauri::command]
pub async fn update_review(
    app: AppHandle,
    id: String,
    step: u32,
    label: String,
    note: String,
    status: Status,
) -> Result<(), String> {
    library(app, move |db| {
        db.update_review(&id, step, &label, &note, status)
    })
    .await
}
#[tauri::command]
pub async fn decision(app: AppHandle, id: String, step: u32) -> Result<Option<Decision>, String> {
    library(app, move |db| db.decision(&id, step)).await
}

#[tauri::command]
pub async fn study_sessions(
    app: AppHandle,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<Vec<aisuited::library::analisis::sesiones::StudySession>, String> {
    library(app, move |db| db.study_sessions(offset, limit)).await
}

#[tauri::command]
pub async fn result_graph(
    app: AppHandle,
    filter: StudyFilter,
) -> Result<aisuited::library::analisis::curva::Graph, String> {
    library(app, move |db| db.result_graph(&filter)).await
}

#[tauri::command]
pub async fn vocabulary(app: AppHandle, operation: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    library(app, move |db| {
        aisuited::mcp::vocabulario::ejecutar(db, &operation, &args).map_err(Into::into)
    }).await
}
