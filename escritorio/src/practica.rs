//! Un perfil sintético independiente permite aprender con los controles reales.
use aisuited::{Library, library::LibraryResult};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
use tauri::{AppHandle, Manager};

pub struct Perfiles {
    pub real: Library,
    practice: Option<(Library, tempfile::TempDir)>,
}
impl Perfiles {
    pub fn new(real: Library) -> Self {
        Self {
            real,
            practice: None,
        }
    }

    pub fn current(&mut self) -> &mut Library {
        match &mut self.practice {
            Some((db, _)) => db,
            None => &mut self.real,
        }
    }

    fn enter(&mut self) -> LibraryResult<()> {
        let dir = tempfile::Builder::new()
            .prefix("aisuited-practica-")
            .tempdir()?;
        let fixture = dir.path().join("ejemplo.txt");
        std::fs::write(
            &fixture,
            include_bytes!("../../qa/fixtures/sesion-sintetica.txt"),
        )?;
        let mut db = Library::open_profile(dir.path())?;
        let sample = db.import_paths(&[fixture])?;
        if sample.added != 4 {
            return Err("No se pudo preparar la sesión de ejemplo.".into());
        }
        self.practice = Some((db, dir));
        Ok(())
    }
}

// Pares = biblioteca personal, impares = ejemplos. El número también invalida un diálogo antiguo.
pub fn generation(app: &AppHandle) -> u64 {
    app.state::<AtomicU64>().load(Ordering::Acquire)
}
pub fn personal(app: &AppHandle) -> Result<u64, String> {
    let value = generation(app);
    if value % 2 == 0 {
        Ok(value)
    } else {
        Err("Vuelve a tu biblioteca para realizar esta operación.".into())
    }
}

async fn select(app: AppHandle, active: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Perfiles>>();
        let mut profiles = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if profiles.practice.is_some() == active {
            return Ok(active);
        }
        if active {
            Library::ensure_study_session().map_err(|e| e.to_string())?;
            profiles.enter().map_err(|e| e.to_string())?;
        } else {
            profiles.practice.take();
        }
        app.state::<AtomicU64>().fetch_add(1, Ordering::Release);
        Ok(active)
    })
    .await
    .map_err(|_| "No se pudo cambiar de biblioteca.".to_owned())?
}
#[tauri::command]
pub async fn start_practice(app: AppHandle) -> Result<bool, String> {
    select(app, true).await
}
#[tauri::command]
pub async fn end_practice(app: AppHandle) -> Result<bool, String> {
    select(app, false).await
}
#[tauri::command]
pub fn practice_active(app: AppHandle) -> bool {
    generation(&app) % 2 == 1
}
#[tauri::command]
pub async fn study_available() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| Library::ensure_study_session().is_ok())
        .await
        .map_err(|_| "No se pudo comprobar la disponibilidad para estudiar.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_hands_and_mark_are_isolated_from_personal_hands() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Perfiles::new(Library::open_profile(dir.path()).unwrap());
        profiles.enter().unwrap();
        let hands = profiles.current().list_hands(false, None, None).unwrap();
        assert_eq!(hands.len(), 4);
        profiles.current().save_mark(&hands[0].id, 0).unwrap();
        profiles.practice.take();
        assert!(
            profiles
                .real
                .list_hands(false, None, None)
                .unwrap()
                .is_empty()
        );
        assert!(profiles.real.resume_mark().unwrap().is_none());
    }
}
