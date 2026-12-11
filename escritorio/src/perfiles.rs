//! El perfil principal conserva su ruta histórica; cada jugador adicional tiene su propia SQLite.
use crate::practica::Perfiles;
use aisuited::{Library, library::LibraryResult};
use rusqlite::{Connection, params};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{AppHandle, Manager};

pub struct Registry {
    root: PathBuf,
    db: Connection,
    selected: i64,
}

#[derive(Serialize)]
pub struct PlayerProfile {
    id: i64,
    name: String,
    selected: bool,
}

impl Registry {
    pub fn open(root: &Path) -> LibraryResult<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(root)?;
            std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .open(root.join("perfiles.sqlite3"))?;
        }
        #[cfg(not(unix))]
        std::fs::create_dir_all(root)?;
        let db = Connection::open(root.join("perfiles.sqlite3"))?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS profiles(id INTEGER PRIMARY KEY, name TEXT NOT NULL COLLATE NOCASE UNIQUE);
            INSERT OR IGNORE INTO profiles(id,name) VALUES(0,'Principal');
            CREATE TABLE IF NOT EXISTS last_profile(singleton INTEGER PRIMARY KEY CHECK(singleton=1),id INTEGER NOT NULL REFERENCES profiles(id));
            INSERT OR IGNORE INTO last_profile VALUES(1,0);")?;
        let selected = db.query_row("SELECT id FROM last_profile WHERE singleton=1", [], |r| {
            r.get(0)
        })?;
        Ok(Self {
            root: root.to_owned(),
            db,
            selected,
        })
    }
    pub fn selected(&self) -> i64 {
        self.selected
    }
    fn path(root: &Path, id: i64) -> PathBuf {
        if id == 0 {
            root.to_owned()
        } else {
            root.join("jugadores").join(id.to_string())
        }
    }
    pub fn open_selected(&self) -> LibraryResult<Library> {
        Library::open_profile(&Self::path(&self.root, self.selected))
    }
    fn list(&self) -> LibraryResult<Vec<PlayerProfile>> {
        let mut q = self
            .db
            .prepare("SELECT id,name FROM profiles ORDER BY id")?;
        let entries = q.query_map([], |r| {
            let id = r.get(0)?;
            Ok(PlayerProfile {
                id,
                name: r.get(1)?,
                selected: id == self.selected,
            })
        })?;
        Ok(entries.collect::<rusqlite::Result<_>>()?)
    }
    fn choose(&mut self, id: Option<i64>, name: Option<&str>) -> LibraryResult<(Library, i64)> {
        let tx = self.db.transaction()?;
        let id = if let Some(name) = name {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 70 || name.chars().any(char::is_control) {
                return Err("El nombre de perfil debe tener entre 1 y 70 caracteres.".into());
            }
            tx.execute("INSERT INTO profiles(name) VALUES(?1)", [name])
                .map_err(|e| match e.sqlite_error_code() {
                    Some(rusqlite::ErrorCode::ConstraintViolation) => {
                        "Ya existe un perfil con ese nombre.".to_owned()
                    }
                    _ => e.to_string(),
                })?;
            tx.last_insert_rowid()
        } else {
            let id = id.ok_or("Elige un perfil.")?;
            tx.query_row("SELECT id FROM profiles WHERE id=?1", [id], |r| {
                r.get::<_, i64>(0)
            })?
        };
        let db = Library::open_profile(&Self::path(&self.root, id))?;
        tx.execute(
            "UPDATE last_profile SET id=?1 WHERE singleton=1",
            params![id],
        )?;
        tx.commit()?;
        self.selected = id;
        Ok((db, id))
    }
}
#[tauri::command]
pub async fn player_profiles(app: AppHandle) -> Result<Vec<PlayerProfile>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Registry>>();
        let reg = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reg.list().map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "No se pudieron leer los perfiles.".to_string())?
}
#[tauri::command]
pub async fn select_player_profile(
    app: AppHandle,
    id: Option<i64>,
    name: Option<String>,
) -> Result<i64, String> {
    let seen = crate::practica::personal(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let profiles = app.state::<Mutex<Perfiles>>();
        let mut live = profiles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if seen != crate::practica::generation(&app) {
            return Err("La biblioteca ya ha cambiado.".into());
        }
        Library::ensure_study_session().map_err(|e| e.to_string())?;
        let state = app.state::<Mutex<Registry>>();
        let mut reg = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (db, id) = reg.choose(id, name.as_deref()).map_err(|e| e.to_string())?;
        live.real = db;
        app.state::<AtomicU64>().fetch_add(2, Ordering::Release);
        Ok(id)
    })
    .await
    .map_err(|_| "No se pudo cambiar de perfil.".to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles_keep_separate_libraries_and_survive_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let mut reg = Registry::open(tmp.path()).unwrap();
        let mut original = reg.open_selected().unwrap();
        let fixture = tmp.path().join("ejemplo.txt");
        std::fs::write(
            &fixture,
            include_bytes!("../../qa/fixtures/sesion-sintetica.txt"),
        )
        .unwrap();
        original.import_paths(&[fixture]).unwrap();
        let (other, id) = reg.choose(None, Some("Segundo")).unwrap();
        assert!(other.list_hands(false, None, None).unwrap().is_empty());
        assert!(reg.choose(None, Some("segundo")).is_err());
        drop(reg);
        let mut reg = Registry::open(tmp.path()).unwrap();
        assert_eq!(reg.selected(), id);
        let (first, _) = reg.choose(Some(0), None).unwrap();
        assert_eq!(first.list_hands(false, None, None).unwrap().len(), 4);
    }
}
