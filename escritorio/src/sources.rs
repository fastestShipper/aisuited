use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use crate::lectores::resumenes::{detect_summary, parse_summaries};
use crate::library::biblioteca::TournamentSummary;
use crate::library::{ImportIssue, LibraryResult, import_issue, import_warning};

use crate::lectores::walk::{
    TopesZip, ZIP_MAX_PROPORCION, ZIP_MIN_PROPORCION, file_suffix, looks_like_zip,
    metadatos_de_mac, read_zip_bytes_topes,
};
use crate::lectores::{ParseOptions, ParseStats, decode_bytes, detect_format, parse_named};
use crate::replay::FinishedHand;

#[path = "sesion_estudio.rs"]
mod sesion_estudio;
pub(crate) use sesion_estudio::{cached_check, ensure_study_session};

const MAX_INPUT: u64 = 128 << 20;
const MAX_TEXT: u64 = 32 << 20;
const ZIP_LIMITS: TopesZip = TopesZip {
    entrada: MAX_TEXT,
    total: 256 << 20,
    entradas: 2048,
    proporcion: ZIP_MAX_PROPORCION,
    min_proporcion: ZIP_MIN_PROPORCION,
};

pub(crate) enum Record {
    Hand(FinishedHand),
    Summary(TournamentSummary),
}

pub(crate) struct FilePlan {
    pub files: Vec<PathBuf>,
    pub skipped: usize,
}

pub(crate) fn expand_paths(paths: &[PathBuf]) -> LibraryResult<FilePlan> {
    const MAX_ITEMS: usize = 100_000;
    const MAX_DEPTH: usize = 32;
    let mut files = BTreeSet::new();
    let mut skipped = 0;
    let mut visited = 0;
    let mut pending: Vec<_> = paths.iter().map(|p| (p.clone(), 0usize)).collect();
    while let Some((path, depth)) = pending.pop() {
        visited += 1;
        if visited + pending.len() > MAX_ITEMS {
            return Err(
                "La selección supera 100.000 elementos. Elige subcarpetas más pequeñas.".into(),
            );
        }
        let Ok(info) = path.symlink_metadata() else {
            skipped += 1;
            continue;
        };
        if info.file_type().is_symlink() {
            skipped += 1;
        } else if info.is_file() {
            let suffix = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            // Los «._nombre» que deja macOS en discos externos no son historiales.
            let apple_double = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("._"));
            if depth == 0
                || (!apple_double
                    && (matches!(
                        suffix.as_str(),
                        "" | "txt" | "log" | "hh" | "dat" | "xml" | "zip" | "rar"
                    ) || history_prefix(&path)))
            {
                files.insert(path);
            }
        } else if info.is_dir() && depth < MAX_DEPTH {
            let Ok(entries) = fs::read_dir(&path) else {
                skipped += 1;
                continue;
            };
            for entry in entries {
                match entry {
                    Ok(entry) => pending.push((entry.path(), depth + 1)),
                    Err(_) => skipped += 1,
                }
                if visited + pending.len() > MAX_ITEMS {
                    return Err(
                        "La carpeta supera 100.000 elementos. Elige subcarpetas más pequeñas."
                            .into(),
                    );
                }
            }
        } else {
            skipped += 1;
        }
    }
    Ok(FilePlan {
        files: files.into_iter().collect(),
        skipped,
    })
}

pub(crate) fn read_records(
    path: &Path,
    issues: &mut Vec<ImportIssue>,
    sink: &mut dyn FnMut(Record),
) -> usize {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let Some(data) = read_file(path) else {
        import_issue(
            issues,
            &name,
            "Archivo inaccesible o mayor de 128 MiB. Selecciona una exportación más pequeña.",
        );
        return 1;
    };
    if data.starts_with(b"Rar!\x1a\x07") || file_suffix(&name).eq_ignore_ascii_case(".rar") {
        return read_rar(&name, &data, issues, sink);
    }
    if file_suffix(&name).eq_ignore_ascii_case(".zip") || looks_like_zip(&data) {
        let mut skipped_entries = 0;
        let mut skipped_hands = 0;
        let mut read_entries = 0;
        let mut zip_issues = Vec::new();
        let is_zip = read_zip_bytes_topes(
            &name,
            &data,
            &ZIP_LIMITS,
            &mut |label, bytes| {
                read_entries += 1;
                skipped_hands += read_text(label, bytes, issues, sink);
            },
            &mut |label, reason| {
                skipped_entries += 1;
                import_issue(&mut zip_issues, label, reason);
            },
        );
        for issue in zip_issues {
            import_issue(issues, &issue.file, &issue.reason);
        }
        return if !is_zip || (read_entries == 0 && skipped_entries == 0) {
            import_issue(
                issues,
                &name,
                "ZIP vacío o ilegible. Vuelve a exportar el historial.",
            );
            1
        } else {
            skipped_entries + skipped_hands
        };
    }
    read_text(&name, &data, issues, sink)
}

fn read_rar(
    label: &str,
    bytes: &[u8],
    issues: &mut Vec<ImportIssue>,
    sink: &mut dyn FnMut(Record),
) -> usize {
    let mut limits = rar_reader::Limits::default();
    limits.max_memory = 64 << 20;
    limits.max_entry_size = MAX_TEXT;
    limits.max_total_size = ZIP_LIMITS.total;
    limits.max_entries = ZIP_LIMITS.entradas as u32;
    limits.max_ratio = ZIP_LIMITS.proporcion;
    limits.ratio_floor = ZIP_LIMITS.min_proporcion;
    limits.max_volumes = 1;
    limits.sfx_search = 0;
    let Ok(mut archive) = rar_reader::Archive::with_limits(Cursor::new(bytes), limits) else {
        import_issue(
            issues,
            label,
            "RAR ilegible o fuera de los límites. Exporta un único volumen sin contraseña.",
        );
        return 1;
    };
    let mut skipped = 0;
    let mut files = 0;
    for index in 0..archive.entries().len() {
        let entry = &archive.entries()[index];
        if !entry.is_file() || metadatos_de_mac(&entry.name) {
            continue;
        }
        files += 1;
        let name = entry.name.clone();
        match archive.extract_to_vec(index) {
            Ok(content) => skipped += read_text(&name, &content, issues, sink),
            Err(_) => {
                skipped += 1;
                import_issue(
                    issues,
                    &name,
                    "La entrada RAR no pudo extraerse. Prueba con el historial original.",
                );
            }
        }
    }
    if files == 0 {
        import_issue(issues, label, "El RAR no contiene archivos.");
    }
    skipped.max(usize::from(files == 0))
}

fn history_prefix(path: &Path) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut head = [0u8; 4096];
    let Ok(n) = file.read(&mut head) else {
        return false;
    };
    let bytes = &head[..n];
    if looks_like_zip(bytes) || bytes.starts_with(b"Rar!\x1a\x07") {
        return true;
    }
    let text = decode_bytes(bytes);
    detect_format(&text).is_some() || detect_summary(&text).is_some()
}

fn read_file(path: &Path) -> Option<Vec<u8>> {
    // Evita abrir directorios, tuberías y dispositivos que se arrastren por error.
    let info = path.symlink_metadata().ok()?;
    if !info.is_file() || info.len() > MAX_INPUT {
        return None;
    }
    let mut data = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_INPUT + 1)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() as u64 <= MAX_INPUT).then_some(data)
}

fn read_text(
    name: &str,
    bytes: &[u8],
    issues: &mut Vec<ImportIssue>,
    sink: &mut dyn FnMut(Record),
) -> usize {
    if bytes.len() as u64 > MAX_TEXT {
        import_issue(
            issues,
            name,
            "El texto supera los 32 MiB. Divide la exportación por sesiones.",
        );
        return 1;
    }
    let text = decode_bytes(bytes);
    if detect_summary(&text).is_some() {
        let mut skipped = 0;
        let records = parse_summaries(&text, Some(name), &ParseOptions::default());
        if records.is_empty() {
            import_issue(
                issues,
                name,
                "Resumen de torneo incompleto. Exporta el resumen final de la sala.",
            );
            return 1;
        }
        for record in records {
            match record.ok().and_then(TournamentSummary::from_record) {
                Some(summary) => sink(Record::Summary(summary)),
                None => skipped += 1,
            }
        }
        if skipped > 0 {
            import_issue(
                issues,
                name,
                "El resumen carece de identificador o resultado personal reconocible.",
            );
        }
        return skipped;
    }
    let mut stats = ParseStats::default();
    let mut unsupported = 0;
    let mut warnings = ReaderWarnings::default();
    parse_named(
        name,
        &text,
        &ParseOptions::default(),
        &mut stats,
        &mut |hand, avisos| match FinishedHand::from_history(hand) {
            Ok(mut finished) => {
                // La mano guarda su «ciega supuesta» para avisar donde se ven sus montos en bb.
                finished.extras.bb_supuesta = avisos.ciega_supuesta.is_some();
                warnings.add(avisos);
                sink(Record::Hand(finished))
            }
            Err(reason) => {
                unsupported += 1;
                import_issue(issues, name, reason);
            }
        },
    );
    warnings.report(issues, name);
    if stats.parsed > unsupported && text.contains("<tournamentcode>") && text.contains("<place>") {
        if let Some(summary) = TournamentSummary::from_ipoker_export(&text) {
            sink(Record::Summary(summary));
        }
    }
    if stats.unknown_files > 0 {
        import_issue(
            issues,
            name,
            "Formato sin reconocer. Selecciona el historial o resumen original exportado por la sala.",
        );
    } else if stats.errors > 0 || stats.parsed == 0 {
        import_issue(
            issues,
            name,
            "No se pudo leer una mano completa. Vuelve a exportarla al terminar la sesión.",
        );
    }
    (stats.errors + stats.unknown_files + unsupported).max(usize::from(stats.parsed == 0))
}

/// Avisos del lector sobre las manos que se guardan de un archivo. La mano se conserva siempre;
/// el aviso dice qué número puede salir mal para que el jugador lo revise.
#[derive(Default)]
struct ReaderWarnings {
    unrecognized: usize,
    unrecognized_example: Option<String>,
    assumed_blind: usize,
    assumed_blind_example: Option<String>,
}

pub(crate) const WARNING_UNRECOGNIZED: &str = "Manos con una línea que aiSuited no sabe leer, como un «cashed out»: {0}. Se conservan, pero su resultado puede no incluir ese dinero.";
pub(crate) const WARNING_ASSUMED_BLIND: &str = "Manos que no dicen la ciega grande del nivel: {0}. Se tomó lo que se pagó; se conservan, pero su resultado en bb y el bb/100 pueden salir inflados.";

impl ReaderWarnings {
    fn add(&mut self, avisos: &crate::lectores::Avisos) {
        if avisos.lineas_no_reconocidas > 0 {
            self.unrecognized += 1;
            self.unrecognized_example = self.unrecognized_example.take().or_else(|| avisos.muestras.first().cloned());
        }
        if let Some(sample) = &avisos.ciega_supuesta {
            self.assumed_blind += 1;
            // «iPoker #123: ciega grande supuesta…»: basta con la sala y el número
            let hand = sample.split_once(':').map_or(sample.as_str(), |(hand, _)| hand);
            self.assumed_blind_example.get_or_insert_with(|| hand.to_owned());
        }
    }

    fn report(&self, issues: &mut Vec<ImportIssue>, name: &str) {
        import_warning(issues, name, WARNING_UNRECOGNIZED, self.unrecognized, self.unrecognized_example.as_deref());
        import_warning(issues, name, WARNING_ASSUMED_BLIND, self.assumed_blind, self.assumed_blind_example.as_deref());
    }
}

/// Etiquetas publicadas para las combinaciones con lectura y dinero comprobados.
pub(crate) fn supported_game(hand: &crate::modelo::Hand) -> Option<&'static str> {
    use crate::modelo::SITE_POKERSTARS;
    match (
        hand.game.as_str(),
        hand.limit.as_str(),
        hand.hole_count,
        hand.hi_lo,
    ) {
        ("Holdem", "NL", 2, false) => Some("NLHE"),
        ("Omaha", "PL", 4, false) => Some("PLO4"),
        ("Omaha", "PL", 5, false) if hand.site_id == SITE_POKERSTARS && !hand.is_tournament => {
            Some("PLO5")
        }
        ("Omaha", "PL", 6, false) if hand.site_id == SITE_POKERSTARS && !hand.is_tournament => {
            Some("PLO6")
        }
        ("Omaha", "PL", 4, true) if hand.site_id == SITE_POKERSTARS && !hand.is_tournament => {
            Some("PLO4 Hi/Lo")
        }
        _ => None,
    }
}
