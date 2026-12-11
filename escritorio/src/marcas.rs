use super::{Library, LibraryResult, Mark};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub(crate) fn init(db: &Connection) -> LibraryResult<()> {
    db.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS review_marks (
            hand_id TEXT NOT NULL REFERENCES hands(id), step INTEGER NOT NULL CHECK(step>=0),
            label TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','later','reviewed')),
            changed INTEGER NOT NULL, PRIMARY KEY(hand_id,step)
        );
        CREATE INDEX IF NOT EXISTS review_status ON review_marks(status,changed DESC);
        INSERT OR IGNORE INTO review_marks(hand_id,step,changed)
          SELECT hand_id,step,0 FROM study_mark;
    ",
    )?;
    Ok(())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Later,
    Reviewed,
}
impl Status {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Later => "later",
            Self::Reviewed => "reviewed",
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub id: String,
    pub step: u32,
    pub game: String,
    pub label: String,
    pub note: String,
    pub status: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPage {
    pub items: Vec<Decision>,
    pub total: i64,
    pub pending: i64,
}

impl Library {
    pub fn review_marks(&self, offset: u32, limit: u32) -> LibraryResult<ReviewPage> {
        let (total, pending) = self.connection.query_row(
            "SELECT COUNT(*),COUNT(*) FILTER(WHERE status!='reviewed') FROM review_marks",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let mut stmt = self.connection.prepare_cached(
            "SELECT m.hand_id,m.step,h.game,m.label,m.note,m.status FROM review_marks m
             JOIN hands h ON h.id=m.hand_id
             ORDER BY CASE m.status WHEN 'pending' THEN 0 WHEN 'later' THEN 1 ELSE 2 END,
                 m.changed DESC,m.hand_id,m.step LIMIT ?1 OFFSET ?2",
        )?;
        let items = stmt
            .query_map(params![limit.clamp(1, 100), offset], |row| {
                Ok(Decision {
                    id: row.get(0)?,
                    step: row.get(1)?,
                    game: row.get(2)?,
                    label: row.get(3)?,
                    note: row.get(4)?,
                    status: row.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(ReviewPage {
            items,
            total,
            pending,
        })
    }
    pub fn update_review(
        &self,
        id: &str,
        step: u32,
        label: &str,
        note: &str,
        status: Status,
    ) -> LibraryResult<()> {
        if label.chars().count() > 100 || note.chars().count() > 3000 {
            return Err("Etiqueta o nota demasiado extensa.".into());
        }
        self.auto_backup_if_due()?;
        let changed=self.connection.execute(
            "UPDATE review_marks SET label=?3,note=?4,status=?5,
             changed=(SELECT COALESCE(MAX(changed),0)+1 FROM review_marks) WHERE hand_id=?1 AND step=?2",
            params![id,step,label.trim(),note.trim(),status.as_str()])?;
        if changed == 0 {
            return Err("Primero marca esta decisión.".into());
        }
        Ok(())
    }
    pub fn decision(&self, id: &str, step: u32) -> LibraryResult<Option<Decision>> {
        Ok(self
            .connection
            .query_row(
                "SELECT m.hand_id,m.step,h.game,m.label,m.note,m.status
            FROM review_marks m JOIN hands h ON h.id=m.hand_id WHERE m.hand_id=?1 AND m.step=?2",
                params![id, step],
                |r| {
                    Ok(Decision {
                        id: r.get(0)?,
                        step: r.get(1)?,
                        game: r.get(2)?,
                        label: r.get(3)?,
                        note: r.get(4)?,
                        status: r.get(5)?,
                    })
                },
            )
            .optional()?)
    }
    pub fn resume_mark(&self) -> LibraryResult<Option<Mark>> {
        Ok(self.connection.query_row("SELECT hand_id,step FROM review_marks WHERE status!='reviewed'
            ORDER BY CASE status WHEN 'pending' THEN 0 ELSE 1 END, changed DESC,hand_id,step LIMIT 1",[],
            |r| Ok(Mark{id:r.get(0)?,step:r.get(1)?})).optional()?)
    }
}
