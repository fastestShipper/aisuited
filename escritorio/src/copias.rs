use super::super::{Library, LibraryResult};
use rusqlite::{Connection, OpenFlags, OptionalExtension, backup::Backup};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const APPLICATION_ID: i64 = 0x41535549;
/// Copias automáticas (una por día de uso) que se conservan en su carpeta.
const AUTO_KEEP: usize = 14;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file: String,
    /// Segundos desde Unix epoch.
    pub created_at: u64,
    pub hands: i64,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub destination: Option<String>,
    pub last_file: Option<String>,
    pub last_at: Option<i64>,
    pub error: Option<String>,
}

fn now() -> LibraryResult<Duration> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?)
}

/// Solo se elimina un fichero de trabajo que creamos con create_new. Las copias
/// entregadas y las bases existentes quedan siempre fuera de esta ruta.
struct Staging(PathBuf);

impl Staging {
    fn create(dir: &Path, stamp: u128) -> LibraryResult<Self> {
        let path = dir.join(format!(".aisuited-{}-{stamp}.partial", std::process::id()));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        opts.open(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn copy(src: &Connection, dst: &mut Connection) -> LibraryResult<()> {
    Backup::new(src, dst)?.run_to_completion(256, Duration::from_millis(2), None)?;
    Ok(())
}

/// Orden de una copia automática por su nombre `aiSuited-auto-<día>-<nanos>.sqlite3`.
fn auto_copy_order(name: &str) -> Option<(u64, u128)> {
    let (day, nanos) = name
        .strip_prefix("aiSuited-auto-")?
        .strip_suffix(".sqlite3")?
        .split_once('-')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(day) || !digits(nanos) {
        return None;
    }
    Some((day.parse().ok()?, nanos.parse().ok()?))
}

/// Sin tope, una copia completa por día de uso termina llenando el disco. Solo se
/// retiran las copias automáticas más antiguas; las manuales, las previas a una
/// restauración y cualquier otro archivo de la carpeta no se tocan.
fn prune_auto_copies(dir: &Path) -> std::io::Result<()> {
    let mut copies = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let Some(order) = entry.file_name().to_str().and_then(auto_copy_order) else {
            continue;
        };
        if entry.file_type()?.is_file() {
            copies.push((order, entry.path()));
        }
    }
    copies.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in copies.into_iter().skip(AUTO_KEEP) {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn connect(path: &Path, readonly: bool) -> LibraryResult<Connection> {
    let flags = if readonly {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    let db = Connection::open_with_flags(path, flags)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")?;
    Ok(db)
}

fn structure(db: &Connection) -> LibraryResult<Vec<(String, String, String)>> {
    let mut q=db.prepare("SELECT type,name,sql FROM sqlite_schema WHERE sql IS NOT NULL AND name NOT GLOB 'sqlite_*' ORDER BY type,name")?;
    Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Objetos de la biblioteca de la 0.2.1 a la 0.3.0.
const ESQUEMA_021: &[&str] = &[
    "backup_config", "hands", "hands_chronological", "hands_river_call_lost",
    "hands_study_sample", "hero_allin_ev", "hero_study", "review_marks", "review_status",
    "study_contributions_v1", "study_fact_delete_after_v1", "study_fact_delete_before_v1",
    "study_fact_insert_v1", "study_fact_update_after_v1", "study_fact_update_before_v1",
    "study_files", "study_hand_delete_v1", "study_hand_insert_v1",
    "study_hand_update_after_v1", "study_hand_update_before_v1", "study_mark",
    "study_preferences", "study_rollup_v1", "study_sessions", "study_sessions_recent",
    "study_sources", "tournament_adjustments", "tournament_currency_conflicts", "tournaments",
];

/// Esquemas de las versiones publicadas que se pueden restaurar, como objetos base más los
/// añadidos: al abrirlas, la biblioteca las migra al esquema actual (hora de la PC y recálculo
/// de las estadísticas). Una copia con cualquier otro conjunto de objetos se rechaza.
const ESQUEMAS_ANTERIORES: &[(&str, &[&str], &[&str])] = &[
    // La 0.3.3 aún no guardaba atajos del jugador.
    ("0.3.3", ESQUEMA_021, &["library_migrations", "hand_extras", "derived_progress", "derived_kept", "gg_legacy_ids", "hand_spot"]),
    // Compilaciones de prueba de la 0.3.3, antes de guardar la pila y el bote de cada mano
    // (`hand_spot`, que se llena por lotes al abrirla).
    ("0.3.3 previa", ESQUEMA_021, &["library_migrations", "hand_extras", "derived_progress", "derived_kept", "gg_legacy_ids"]),
    // 0.3.1–0.3.2, antes de distinguir los prefijos de los ID de GG.
    ("0.3.2", ESQUEMA_021, &["library_migrations", "hand_extras", "derived_progress", "derived_kept"]),
    // Primer hito (0.1.0 y 0.2.0): la base sin copias, que se restaura tal cual.
    ("0.1.0", &["hands", "hands_chronological", "hands_river_call_lost", "study_mark"], &[]),
    // De la 0.2.1 a la 0.3.0 (incluidas la 0.2.3 y la 0.2.4).
    ("0.2.1", ESQUEMA_021, &[]),
    // Con la hora de la PC, antes de anotar la versión de las definiciones.
    ("hora local", ESQUEMA_021, &["library_migrations"]),
];

fn verify(db: &Connection, current: &Connection, allow_previous: bool) -> LibraryResult<i64> {
    let app: i64 = db.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    let objects = structure(db)?;
    let known = structure(current)?;
    let mut names: Vec<&str> = objects.iter().map(|(_, name, _)| name.as_str()).collect();
    names.sort_unstable();
    // Una versión anterior conocida, con el SQL de cada objeto (vistas, triggers e índices
    // incluidos) igual al de hoy. Las copias del primer hito no llevaban identificador.
    let previous = allow_previous
        && ESQUEMAS_ANTERIORES.iter().any(|(version, base, added)| {
            let mut expected = [*base, *added].concat();
            expected.sort_unstable();
            names == expected && (app == APPLICATION_ID || (app == 0 && *version == "0.1.0"))
        })
        && objects
            .iter()
            .all(|object| known.binary_search(object).is_ok());
    if !(app == APPLICATION_ID && objects == known || previous) {
        return Err("La copia no corresponde al esquema de esta versión de aiSuited.".into());
    }
    let ok: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if ok != "ok"
        || db
            .query_row("SELECT 1 FROM pragma_foreign_key_check LIMIT 1", [], |_| {
                Ok(())
            })
            .optional()?
            .is_some()
    {
        return Err("SQLite detectó daños en esta copia.".into());
    }
    Ok(db.query_row("SELECT COUNT(*) FROM hands", [], |r| r.get(0))?)
}

impl Library {
    fn snapshots_dir(&self) -> LibraryResult<PathBuf> {
        let db = Path::new(
            self.connection
                .path()
                .ok_or("Biblioteca sin ubicación local.")?,
        );
        let name = db
            .file_stem()
            .ok_or("Biblioteca sin nombre.")?
            .to_string_lossy();
        Ok(db.with_file_name(format!("{name}-copias")))
    }

    fn write_backup(&self, dir: &Path, prefix: &str) -> LibraryResult<BackupInfo> {
        if !dir.is_dir() {
            return Err("El destino de copias no está disponible.".into());
        }
        let stamp = now()?;
        let tmp = Staging::create(dir, stamp.as_nanos())?;
        let mut snapshot = connect(&tmp.0, false)?;
        copy(&self.connection, &mut snapshot)?;
        snapshot.pragma_update(None, "application_id", APPLICATION_ID)?;
        // Las rutas autorizadas pertenecen a esta instalación, no se transfieren.
        snapshot.execute_batch(
            "DELETE FROM study_sources; DELETE FROM study_files; DELETE FROM backup_config;",
        )?;
        let hands = verify(&snapshot, &self.connection, false)?;
        drop(snapshot);
        let filename = dir.join(format!("aiSuited-{prefix}-{}.sqlite3", stamp.as_nanos()));
        if filename.try_exists()? {
            return Err("Ya existe una copia con ese nombre.".into());
        }
        // FlushFileBuffers requires a handle opened for writing on Windows.
        OpenOptions::new().write(true).open(&tmp.0)?.sync_all()?;
        fs::rename(&tmp.0, &filename)?;
        #[cfg(unix)]
        fs::File::open(dir)?.sync_all()?;
        Ok(BackupInfo {
            file: filename.to_string_lossy().into_owned(),
            created_at: stamp.as_secs(),
            hands,
        })
    }

    pub fn backup_status(&self) -> LibraryResult<BackupStatus> {
        Ok(self.connection.query_row("SELECT destination,last_file,last_at,last_error FROM backup_config WHERE singleton=1",[],|r|Ok(BackupStatus{
            destination:r.get(0)?,last_file:r.get(1)?,last_at:r.get(2)?,error:r.get(3)?
        })).optional()?.unwrap_or_default())
    }

    fn remember_backup(&self, destination: Option<&str>, saved: &BackupInfo) -> LibraryResult<()> {
        self.connection.execute("INSERT INTO backup_config(singleton,destination,last_file,last_at) VALUES(1,?1,?2,?3)
           ON CONFLICT(singleton) DO UPDATE SET destination=excluded.destination,last_file=excluded.last_file,last_at=excluded.last_at,last_error=NULL",
           rusqlite::params![destination,saved.file,saved.created_at as i64])?;
        Ok(())
    }

    pub fn backup_to(&self, dir: &Path) -> LibraryResult<BackupInfo> {
        let dir = dir.canonicalize()?;
        let value = dir
            .to_str()
            .ok_or("La ubicación elegida no se puede guardar.")?;
        let saved = self.write_backup(&dir, "manual")?;
        self.remember_backup(Some(value), &saved)?;
        Ok(saved)
    }

    pub fn auto_backup_if_due(&self) -> LibraryResult<()> {
        if self.connection.path().is_none_or(str::is_empty) {
            return Ok(());
        }
        let used:bool = self.connection.query_row("SELECT EXISTS(SELECT 1 FROM hands) OR EXISTS(SELECT 1 FROM tournaments) OR EXISTS(SELECT 1 FROM study_preferences) OR EXISTS(SELECT 1 FROM vocabulary)",[],|r|r.get(0))?;
        if !used {
            return Ok(());
        }
        let settings = self.backup_status()?;
        let stamp = now()?.as_secs() as i64;
        if settings.last_at.is_some_and(|t| t / 86400 == stamp / 86400) {
            return Ok(());
        }
        let attempt = (|| -> LibraryResult<_> {
            let dir = match settings.destination.as_deref() {
                Some(p) => PathBuf::from(p),
                None => {
                    let d = self.snapshots_dir()?;
                    super::super::create_profile(&d)?;
                    d
                }
            };
            let saved = self.write_backup(&dir, &format!("auto-{}", stamp / 86400))?;
            Ok((dir, saved))
        })();
        match attempt {
            Ok((dir, saved)) => {
                self.remember_backup(settings.destination.as_deref(), &saved)?;
                // Un fallo al retirar copias viejas no debe impedir la operación del jugador.
                let _ = prune_auto_copies(&dir);
            }
            Err(_) => {
                self.connection.execute("INSERT INTO backup_config(singleton,last_error) VALUES(1,?1)
                ON CONFLICT(singleton) DO UPDATE SET last_error=excluded.last_error",
                ["No se pudo escribir la copia automática. Comprueba el destino y el espacio libre."])?;
            }
        }
        Ok(())
    }
    pub fn restore_from(&mut self, path: &Path) -> LibraryResult<BackupInfo> {
        if !path.symlink_metadata()?.is_file() {
            return Err("Selecciona una copia local de aiSuited.".into());
        }
        if self
            .connection
            .path()
            .and_then(|p| fs::canonicalize(p).ok())
            == Some(path.canonicalize()?)
        {
            return Err("Selecciona una copia distinta de la biblioteca abierta.".into());
        }
        let src = connect(path, true)?;
        let read = src.unchecked_transaction()?;
        verify(&read, &self.connection, true)?;
        let dir = self.snapshots_dir()?;
        super::super::create_profile(&dir)?;
        // Preparar y limpiar primero: ningún fallo de una copia externa modifica
        // la biblioteca activa. La API Backup confirma el reemplazo en una transacción.
        let tmp = Staging::create(&dir, now()?.as_nanos())?;
        let mut candidate = connect(&tmp.0, false)?;
        copy(&read, &mut candidate)?;
        read.commit()?;
        let candidate = Self::from_connection(candidate)?.connection;
        candidate.pragma_update(None, "application_id", APPLICATION_ID)?;
        let hands = verify(&candidate, &self.connection, false)?;
        candidate.execute_batch(
            "DELETE FROM study_sources; DELETE FROM study_files; DELETE FROM backup_config;",
        )?;
        let previous = self.write_backup(&dir, "antes-de-restaurar")?;
        let settings = self.backup_status()?;
        candidate.execute(
            "INSERT INTO backup_config(singleton,destination,last_file,last_at) VALUES(1,?1,?2,?3)",
            rusqlite::params![
                settings.destination,
                previous.file,
                previous.created_at as i64
            ],
        )?;
        copy(&candidate, &mut self.connection)?;
        Ok(BackupInfo {
            file: path.to_string_lossy().into_owned(),
            created_at: now()?.as_secs(),
            hands,
        })
    }
}
