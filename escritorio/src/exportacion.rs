//! Exporta la misma selección mostrada en el escritorio a un CSV local.
use crate::{library_at, practica};
use aisuited::Library;
use aisuited::library::{LibraryResult, analisis::StudyFilter};
use std::io::{BufWriter, Write};
use std::path::Path;
use tauri::{AppHandle, WebviewWindow};

fn text_cell(text: &str) -> String {
    let unpadded = text.trim_start();
    let formula =
        unpadded.starts_with(['=', '+', '-', '@']) || text.starts_with(['\t', '\r', '\n']);
    let escaped = text.replace('"', "\"\"");
    if formula {
        format!("\"'{escaped}\"")
    } else {
        format!("\"{escaped}\"")
    }
}

#[tauri::command]
pub async fn export_study_csv(
    app: AppHandle,
    window: WebviewWindow,
    filter: StudyFilter,
) -> Result<Option<u64>, String> {
    let generation = practica::personal(&app)?;
    let Some(destination) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Exportar las manos de la selección")
        .set_file_name("aisuited-manos.csv")
        .add_filter("CSV", &["csv"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let destination = destination.path().to_path_buf();
    library_at(app, generation, move |db| write_csv(db, &filter, &destination).map(Some)).await
}

/// Escribe la selección en un temporal y lo pone en el destino de una vez. El diálogo
/// nativo de guardar ya pidió confirmación para reemplazar un archivo existente
/// (GTK, Windows y macOS lo hacen), así que aquí se reemplaza en lugar de fallar.
fn write_csv(db: &Library, filter: &StudyFilter, destination: &Path) -> LibraryResult<u64> {
    let directory = destination
        .parent()
        .ok_or("Elige un directorio de destino.")?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    let mut count = 0;
    {
        let mut writer = BufWriter::new(temporary.as_file_mut());
        writer.write_all(b"id,game,hero,hero_cards,result\r\n")?;
        db.for_each_study_hand(filter, |hand| {
            write!(
                writer,
                "{},{},{},{},{}\r\n",
                text_cell(&hand.id),
                text_cell(&hand.game),
                text_cell(&hand.hero),
                text_cell(&hand.hero_cards.join(" ")),
                hand.result
            )?;
            count += 1;
            Ok(())
        })?;
        writer.flush()?;
    }
    temporary.as_file().sync_all()?;
    temporary.persist(destination).map_err(|error| error.error)?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_cells_preserve_quotes_and_neutralize_spreadsheet_formulas() {
        assert_eq!(text_cell("Hero, \"Q\""), "\"Hero, \"\"Q\"\"\"");
        assert_eq!(text_cell("  =1+2"), "\"'  =1+2\"");
        assert_eq!(text_cell("\tcmd"), "\"'\tcmd\"");
        assert_eq!(text_cell("Suited"), "\"Suited\"");
    }

    #[test]
    fn export_replaces_a_file_the_save_dialog_already_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Library::open_profile(dir.path()).unwrap();
        let fixture = dir.path().join("ejemplo.txt");
        std::fs::write(&fixture, include_bytes!("../../qa/fixtures/sesion-sintetica.txt")).unwrap();
        db.import_paths(&[fixture]).unwrap();
        let destination = dir.path().join("aisuited-manos.csv");
        std::fs::write(&destination, "anterior").unwrap();
        assert_eq!(write_csv(&db, &StudyFilter::default(), &destination).unwrap(), 4);
        let csv = std::fs::read_to_string(&destination).unwrap();
        assert!(csv.starts_with("id,game,hero,hero_cards,result\r\n"));
        assert_eq!(csv.lines().count(), 5);
    }
}
