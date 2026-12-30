//! Moteur de tri : analyse, choix de destination, simulation, déplacement, annulation.

use crate::classifier::{classify_document, ThemeResult};
use crate::config::{FallbackMode, FolderKind, Settings, TargetFolder};
use crate::detector::{detect_path, DetectedFile};
use crate::extractor::{extract_text, DEFAULT_MAX_CHARS};
use crate::history::{History, HistoryEntry, NewEntry};
use crate::model::{
    format_bytes_fr, keyword_in_text, normalize_text, now_local_string, FileKind, Method, Status,
};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobMode {
    Simulate,
    Sort,
}

impl JobMode {
    pub fn label_fr(self) -> &'static str {
        self.label(crate::i18n::Lang::Fr)
    }

    pub fn label(self, lang: crate::i18n::Lang) -> &'static str {
        match (self, lang) {
            (JobMode::Simulate, _) => "simulation",
            (JobMode::Sort, crate::i18n::Lang::Fr) => "tri réel",
            (JobMode::Sort, crate::i18n::Lang::En) => "real sort",
        }
    }
}

/// Résumé d'une passe de tri (ou d'une analyse).
#[derive(Clone, Debug, Default)]
pub struct JobSummary {
    pub mode: Option<JobMode>,
    pub total: usize,
    pub analyzed: usize,
    pub moved: usize,
    pub simulated: usize,
    pub duplicates: usize,
    pub ignored: usize,
    pub errors: usize,
    /// Vrai quand la passe s'est arrêtée en cours de route (arrêt coopératif) :
    /// les fichiers restants sont décomptés, jamais journalisés ni touchés.
    pub stopped: bool,
    pub bytes_freed: u64,
    pub pending_after: usize,
    pub fatal: Option<String>,
}

/// Événements envoyés au thread d'interface.
#[derive(Clone, Debug)]
pub enum JobEvent {
    JobStarted {
        mode: JobMode,
        total: usize,
    },
    Progress {
        done: usize,
        total: usize,
        current: String,
    },
    Decision(HistoryEntry),
    JobFinished(JobSummary),
    UndoFinished {
        restored: usize,
        failed: usize,
        /// Fichiers réellement restaurés : (id d'historique, nom).
        successes: Vec<(i64, String)>,
        /// Échec par fichier : (nom du fichier, raison en français).
        failures: Vec<(String, String)>,
        message: String,
    },
    Pending(usize),
    Notice(String),
    /// Plan gelé issu d'une simulation, conservé par l'écran plan.
    PlanReady(plan::FrozenPlan),
    /// Résultat d'exécution d'un plan gelé (déplacés, ignorés, erreurs, non traités).
    PlanExecuted(plan::ExecutionReport),
}

/// Contexte d'exécution synchrone (utilisé par les tests et les threads de travail).
pub struct EngineCtx<'a> {
    pub settings: &'a Settings,
    pub history: &'a History,
    pub log_path: &'a Path,
}

#[derive(Debug)]
enum FileOutcome {
    Decided(HistoryEntry),
    Locked { explanation: String },
    Gone,
}

#[derive(Debug)]
struct PlanChoice {
    dest_dir: PathBuf,
    method: Method,
    /// Raison lisible en français du choix de destination.
    raison_fr: String,
    /// Preuves ayant mené à ce choix (segments du texte journalisé historique).
    preuves: Vec<String>,
    /// Vrai quand la destination est un repli ou un signalement incertain.
    a_verifier: bool,
    /// Texte journalisé historique, composé par `compose_choice_explanation`.
    explanation: String,
}

/// Empreinte légère utilisée par la surveillance continue : (taille, mtime en ms).
pub type Fingerprint = (u64, u128);

/// Compte les fichiers en attente : fichiers réguliers en haut du dossier surveillé,
/// hors fichiers temporaires ou masqués. Les sous-dossiers ne sont jamais parcourus.
pub fn count_pending(settings: &Settings) -> usize {
    list_candidates(settings).len()
}

/// Liste les fichiers candidats à la racine du dossier surveillé.
pub fn list_candidates(settings: &Settings) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = fs::read_dir(api_path(&settings.watched_folder)) else {
        return files;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if is_in_progress_name(&name) {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_file() {
            continue;
        }
        let path = entry.path();
        // Le dossier surveillé peut contenir le dossier cible : on ne descend jamais dedans,
        // et on ignore les fichiers qui seraient directement dans un dossier cible.
        if is_inside_target(&path, settings) {
            continue;
        }
        files.push(path);
    }
    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    files
}

fn is_inside_target(path: &Path, settings: &Settings) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if settings.targets.iter().any(|t| same_path(parent, &t.path)) {
        return true;
    }
    settings.fallback_mode == FallbackMode::Unsorted && same_path(parent, &settings.unsorted_folder)
}

/// Noms de fichiers temporaires ou en cours de téléchargement : ignorés et réessayés plus tard.
pub fn is_in_progress_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with('.') || lower.starts_with("~$") || lower.starts_with(".~") {
        return true;
    }
    if matches!(
        lower.as_str(),
        "desktop.ini" | "thumbs.db" | ".ds_store" | "ehthumbs.db" | "icon\r"
    ) {
        return true;
    }
    const SUFFIXES: &[&str] = &[
        ".crdownload",
        ".part",
        ".partial",
        ".download",
        ".opdownload",
        ".tmp",
        ".temp",
        ".!ut",
        ".bc!",
    ];
    SUFFIXES.iter().any(|s| lower.ends_with(s))
}

#[derive(Debug, PartialEq, Eq)]
enum LockState {
    Ready,
    InProgress,
    Locked,
}

fn lock_state(path: &Path) -> LockState {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        if is_in_progress_name(name) {
            return LockState::InProgress;
        }
    }
    if cfg!(windows) {
        // Sous Windows, un fichier ouvert en écriture exclusive par le navigateur ou un autre
        // programme ne peut pas être ouvert avec write(true). On ignore les fichiers en lecture seule.
        let readonly = fs::metadata(api_path(path))
            .map(|m| m.permissions().readonly())
            .unwrap_or(false);
        if !readonly {
            match OpenOptions::new()
                .read(true)
                .write(true)
                .open(api_path(path))
            {
                Ok(_) => {}
                Err(e) if is_lock_error(&e) => return LockState::Locked,
                Err(_) => {}
            }
        }
    }
    LockState::Ready
}

fn is_lock_error(err: &std::io::Error) -> bool {
    if err.kind() == std::io::ErrorKind::PermissionDenied {
        return true;
    }
    if cfg!(windows) && matches!(err.raw_os_error(), Some(32) | Some(33)) {
        return true;
    }
    false
}

fn is_cross_device_error(err: &std::io::Error) -> bool {
    if cfg!(unix) && err.raw_os_error() == Some(18) {
        return true;
    }
    if cfg!(windows) && err.raw_os_error() == Some(17) {
        return true;
    }
    err.kind() == std::io::ErrorKind::CrossesDevices
}

/// Convertit un chemin en chemin long sûr pour les API Windows.
pub fn api_path(path: &Path) -> PathBuf {
    if cfg!(windows) {
        let s = path.to_string_lossy();
        if s.len() >= 240 && !s.starts_with(r"\\?") && !s.starts_with(r"\\.") {
            // Les préfixes \\?\ et \\?\UNC\ n'interprètent pas les « / » :
            // ils ne sont passés aux API Windows qu'avec des séparateurs « \ ».
            if let Some(rest) = s.strip_prefix(r"\\") {
                return PathBuf::from(format!(r"\\?\UNC\{}", rest.replace('/', r"\")));
            }
            if path.is_absolute() {
                return PathBuf::from(format!(r"\\?\{}", s.replace('/', r"\")));
            }
        }
    }
    path.to_path_buf()
}

/// Déplace un fichier en gérant les systèmes de fichiers différents : copie, vérification
/// de taille, puis suppression de la source. La source n'est jamais supprimée si la copie échoue.
pub(crate) fn move_file(src: &Path, dest: &Path) -> std::io::Result<()> {
    match fs::rename(api_path(src), api_path(dest)) {
        Ok(()) => Ok(()),
        Err(e) if is_cross_device_error(&e) => {
            if path_exists(dest) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "destination apparue entre la vérification et la copie",
                ));
            }
            let meta = match fs::metadata(api_path(src)) {
                Ok(m) => m,
                Err(_) => return Err(e),
            };
            fs::copy(api_path(src), api_path(dest))?;
            let copied = fs::metadata(api_path(dest)).map(|m| m.len()).unwrap_or(0);
            if copied != meta.len() {
                let _ = fs::remove_file(api_path(dest));
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    "copie incomplète — source conservée",
                ));
            }
            if let Err(remove_err) = fs::remove_file(api_path(src)) {
                let _ = fs::remove_file(api_path(dest));
                return Err(remove_err);
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn path_exists(path: &Path) -> bool {
    fs::symlink_metadata(api_path(path)).is_ok()
}

fn dir_exists(path: &Path) -> bool {
    fs::metadata(api_path(path))
        .map(|m| m.is_dir())
        .unwrap_or(false)
}

/// Compare deux chemins sans tenir compte des séparateurs (et de la casse sous Windows).
pub fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().replace('\\', "/");
        let s = s.trim_end_matches('/').to_string();
        #[cfg(windows)]
        {
            s.to_lowercase()
        }
        #[cfg(not(windows))]
        {
            s
        }
    };
    norm(a) == norm(b)
}

fn split_name(file_name: &str) -> (String, Option<String>) {
    let p = Path::new(file_name);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(file_name)
        .to_string();
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .map(|e| e.to_string());
    (stem, ext)
}

/// Calcule un chemin de destination sans jamais écraser : « nom (1).ext » si besoin.
/// Retourne `None` si le nom existe et que le renommage automatique est désactivé.
pub fn resolve_destination(dir: &Path, file_name: &str, rename_conflicts: bool) -> Option<PathBuf> {
    let first = dir.join(file_name);
    if !path_exists(&first) {
        return Some(first);
    }
    if !rename_conflicts {
        return None;
    }
    let (stem, ext) = split_name(file_name);
    for n in 1..=9999u32 {
        let candidate_name = match &ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let candidate = dir.join(candidate_name);
        if !path_exists(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn fingerprint_of(meta: &fs::Metadata) -> Fingerprint {
    let ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    (meta.len(), ms)
}

fn sha256_file(path: &Path) -> Option<String> {
    let mut file = File::open(api_path(path)).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Some(hex)
}

/// Au-delà de ce nombre de pixels, l'empreinte perceptive renonce (décodage
/// coûteux / risque mémoire sur des images immenses).
const MAX_PHASH_PIXELS: u64 = 40_000_000;

/// Empreinte perceptive (dHash 9x8) pour repérer des images visuellement proches.
fn perceptual_hash(path: &Path) -> Option<String> {
    // Dimensions d'abord, sans décoder : refuse proprement les images démesurées.
    let (width, height) = image::image_dimensions(api_path(path)).ok()?;
    if u64::from(width) * u64::from(height) > MAX_PHASH_PIXELS {
        return None;
    }
    let img = image::open(api_path(path)).ok()?;
    let gray = img.to_luma8();
    let small = image::imageops::resize(&gray, 9, 8, image::imageops::FilterType::Nearest);
    let mut bits = Vec::with_capacity(64);
    for y in 0..8 {
        for x in 1..9 {
            let left = small.get_pixel(x - 1, y)[0];
            let right = small.get_pixel(x, y)[0];
            bits.push(right > left);
        }
    }
    let mut value = 0u16;
    for bit in bits {
        value = (value << 1) | u16::from(bit);
    }
    Some(format!("{value:016x}"))
}

/// Ajoute une ligne au journal texte des décisions (`decisions.log`,
/// en français : format historique stable).
pub fn append_log(log_path: &Path, entry: &HistoryEntry, action: &str) -> std::io::Result<()> {
    append_log_lang(log_path, entry, action, crate::i18n::Lang::Fr)
}

/// Comme [`append_log`], avec libellés et unités dans la langue demandée.
pub fn append_log_lang(
    log_path: &Path,
    entry: &HistoryEntry,
    action: &str,
    lang: crate::i18n::Lang,
) -> std::io::Result<()> {
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(api_path(log_path))?;
    let kind = FileKind::from_db(&entry.real_kind);
    let (method_label, type_label, size_label) = match lang {
        crate::i18n::Lang::Fr => ("méthode", "type", "taille"),
        crate::i18n::Lang::En => ("method", "type", "size"),
    };
    writeln!(
        f,
        "[{}] #{} | {} | {} | {} -> {} | {}={} | {}={} ({}) | {}={} | {}",
        entry.timestamp,
        entry.id,
        action,
        entry.file_name,
        entry.source_path,
        entry.dest_path,
        method_label,
        entry.method.label(lang),
        type_label,
        kind.label(lang),
        entry.real_kind,
        size_label,
        crate::i18n::format_bytes_lang(lang, entry.file_size as f64),
        entry.explanation
    )
}

fn record(ctx: &EngineCtx<'_>, new_entry: NewEntry) -> HistoryEntry {
    match ctx.history.insert(&new_entry) {
        Ok(entry) => {
            let _ = append_log_lang(
                ctx.log_path,
                &entry,
                entry.status.label(ctx.settings.lang),
                ctx.settings.lang,
            );
            entry
        }
        Err(err) => {
            eprintln!("coldsort: écriture historique impossible : {err}");
            let entry = HistoryEntry {
                id: 0,
                timestamp: new_entry.timestamp,
                file_name: new_entry.file_name,
                source_dir: new_entry.source_dir,
                dest_dir: new_entry.dest_dir,
                source_path: new_entry.source_path,
                dest_path: new_entry.dest_path,
                method: new_entry.method,
                status: new_entry.status,
                explanation: new_entry.explanation,
                real_kind: new_entry.real_kind,
                file_size: new_entry.file_size,
                content_hash: new_entry.content_hash,
                undone: false,
            };
            let _ = append_log_lang(
                ctx.log_path,
                &entry,
                entry.status.label(ctx.settings.lang),
                ctx.settings.lang,
            );
            entry
        }
    }
}

/// Exécute une passe complète sur les fichiers du dossier surveillé.
/// En simulation, délègue à la construction du plan gelé (journalisation inchangée).
pub fn run_job(
    ctx: &EngineCtx<'_>,
    mode: JobMode,
    stop: &plan::StopToken,
    emit: &mut dyn FnMut(JobEvent),
) -> JobSummary {
    if mode == JobMode::Simulate {
        return plan::run_simulation_pass(ctx, emit);
    }
    let mut summary = JobSummary {
        mode: Some(mode),
        ..JobSummary::default()
    };
    let watched = &ctx.settings.watched_folder;
    let lang = ctx.settings.lang;
    if !dir_exists(watched) {
        let msg = match lang {
            crate::i18n::Lang::Fr => {
                format!("dossier surveillé introuvable : {}", watched.display())
            }
            crate::i18n::Lang::En => format!("watched folder not found: {}", watched.display()),
        };
        summary.fatal = Some(msg.clone());
        emit(JobEvent::JobFinished(summary.clone()));
        return summary;
    }
    if fs::read_dir(api_path(watched)).is_err() {
        let msg = match lang {
            crate::i18n::Lang::Fr => {
                format!("accès refusé au dossier surveillé : {}", watched.display())
            }
            crate::i18n::Lang::En => {
                format!("access denied to watched folder: {}", watched.display())
            }
        };
        summary.fatal = Some(msg.clone());
        emit(JobEvent::JobFinished(summary.clone()));
        return summary;
    }

    let candidates = list_candidates(ctx.settings);
    summary.total = candidates.len();
    emit(JobEvent::JobStarted {
        mode,
        total: summary.total,
    });

    let mut seen_hashes: HashMap<String, String> = HashMap::new();
    let total = candidates.len();
    for (i, path) in candidates.iter().enumerate() {
        // Arrêt coopératif entre fichiers : les restants sont décomptés ignorés,
        // sans entrée d'historique ni décision, et ne sont jamais touchés.
        if stop.load(Ordering::Relaxed) {
            summary.ignored += total - i;
            summary.stopped = true;
            break;
        }
        let current = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        emit(JobEvent::Progress {
            done: i,
            total,
            current: current.clone(),
        });
        match process_file(ctx, path, mode, &mut seen_hashes, None) {
            FileOutcome::Decided(entry) => {
                count_entry(&mut summary, &entry);
                emit(JobEvent::Decision(entry));
            }
            FileOutcome::Locked { explanation } => {
                let name = current.clone();
                let entry = record_ignored(ctx, path, &name, &explanation);
                count_entry(&mut summary, &entry);
                emit(JobEvent::Decision(entry));
            }
            FileOutcome::Gone => {
                summary.ignored += 1;
            }
        }
        emit(JobEvent::Progress {
            done: i + 1,
            total,
            current,
        });
    }

    summary.pending_after = count_pending(ctx.settings);
    emit(JobEvent::Pending(summary.pending_after));
    emit(JobEvent::JobFinished(summary.clone()));
    summary
}

/// Exécute une sélection d'un plan gelé, sans re-planification ni renommage inventé.
///
/// Gardes non négociables, dans cet ordre : dossier surveillé identique, présence du
/// fichier, empreinte taille+mtime (et hash si présent au plan), verrou, destination
/// exacte toujours libre, aucun doublon apparu dans le dossier destination, dossier
/// cible présent ou créable. Tout refus laisse le fichier en place et continue avec
/// le suivant ; aucune suppression, aucun écrasement. Un échec d'écriture du journal
/// ou de l'historique après un déplacement réussi est signalé dans `errors` sans
/// annuler le déplacement.
pub fn execute_plan(
    ctx: &EngineCtx<'_>,
    plan: &plan::FrozenPlan,
    selected: &[PathBuf],
    stop: &plan::StopToken,
    emit: &mut dyn FnMut(JobEvent),
) -> plan::ExecutionReport {
    let lang = ctx.settings.lang;
    let tr = |fr: &'static str, en: &'static str| lang.tr(fr, en);
    let mut report = plan::ExecutionReport::default();
    if !same_path(&plan.watched_folder, &ctx.settings.watched_folder) {
        report.fatal = Some(
            tr(
                "plan construit pour un autre dossier surveillé — ré-analyser",
                "plan built for a different watched folder: re-analyze",
            )
            .to_string(),
        );
        return report;
    }
    let is_selected = |source: &Path| selected.iter().any(|s| same_path(s, source));

    let total_selected = plan.moves.iter().filter(|m| is_selected(&m.source)).count();
    for (processed, mv) in plan
        .moves
        .iter()
        .filter(|m| is_selected(&m.source))
        .enumerate()
    {
        let file_name = mv
            .source
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "fichier".to_string());
        // Progression des fichiers cochés, 0-based : le fichier `processed` va
        // être traité (déplacé, ignoré, en erreur ou sauté pour arrêt).
        emit(JobEvent::Progress {
            done: processed,
            total: total_selected,
            current: file_name.clone(),
        });
        if stop.load(Ordering::Relaxed) {
            report.stopped = true;
            report.not_processed.push(mv.source.clone());
            continue;
        }
        let source_dir_s = mv
            .source
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        // 1) Présence.
        let meta = match fs::symlink_metadata(api_path(&mv.source)) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                report.ignored.push(plan::UnprocessedFile {
                    source: mv.source.clone(),
                    reason: tr(
                        "fichier disparu depuis l'analyse — ignoré",
                        "file disappeared since the analysis: skipped",
                    )
                    .to_string(),
                });
                continue;
            }
            Err(e) => {
                report.errors.push(plan::UnprocessedFile {
                    source: mv.source.clone(),
                    reason: match lang {
                        crate::i18n::Lang::Fr => {
                            format!("accès au fichier impossible : {e} — fichier laissé en place")
                        }
                        crate::i18n::Lang::En => {
                            format!("could not access file: {e}: file left in place")
                        }
                    },
                });
                continue;
            }
        };
        if !meta.is_file() {
            report.ignored.push(plan::UnprocessedFile {
                source: mv.source.clone(),
                reason: "fichier disparu depuis l'analyse — ignoré".to_string(),
            });
            continue;
        }

        // 2) Empreinte taille + mtime, puis hash seulement s'il était présent au plan.
        if fingerprint_of(&meta) != mv.fingerprint {
            report.ignored.push(plan::UnprocessedFile {
                source: mv.source.clone(),
                reason: tr(
                    "fichier modifié depuis l'analyse (taille ou date de modification) — ignoré, relancez l'analyse",
                    "file changed since the analysis (size or mtime): skipped, re-analyze",
                )
                .to_string(),
            });
            continue;
        }
        if let Some(expected) = &mv.content_hash {
            match sha256_file(&mv.source) {
                Some(actual) if &actual == expected => {}
                Some(_) => {
                    report.ignored.push(plan::UnprocessedFile {
                        source: mv.source.clone(),
                        reason: tr(
                            "contenu du fichier modifié depuis l'analyse — ignoré, relancez l'analyse",
                            "file content changed since the analysis: skipped, re-analyze",
                        )
                        .to_string(),
                    });
                    continue;
                }
                None => {
                    report.errors.push(plan::UnprocessedFile {
                        source: mv.source.clone(),
                        reason: tr(
                            "lecture du contenu impossible pour vérifier l'empreinte — fichier laissé en place",
                            "could not read content to verify fingerprint: file left in place",
                        )
                        .to_string(),
                    });
                    continue;
                }
            }
        }

        // 3) Verrou (même test que process_file).
        match lock_state(&mv.source) {
            LockState::Ready => {}
            LockState::InProgress => {
                report.ignored.push(plan::UnprocessedFile {
                    source: mv.source.clone(),
                    reason: tr(
                        "fichier en cours de téléchargement (extension temporaire) — ignoré, nouvel essai plus tard",
                        "file still downloading (temporary extension): skipped, retry later",
                    )
                    .to_string(),
                });
                continue;
            }
            LockState::Locked => {
                report.ignored.push(plan::UnprocessedFile {
                    source: mv.source.clone(),
                    reason: tr(
                        "fichier verrouillé par un autre programme — ignoré, nouvel essai plus tard",
                        "file locked by another program: skipped, retry later",
                    )
                    .to_string(),
                });
                continue;
            }
        }

        // 4) Destination exacte toujours libre : jamais de nouveau nom inventé.
        if path_exists(&mv.destination) {
            report.ignored.push(plan::UnprocessedFile {
                source: mv.source.clone(),
                reason: match lang {
                    crate::i18n::Lang::Fr => format!(
                        "conflit de nom apparu depuis l'analyse : {} existe désormais — aucun écrasement, aucun renommage automatique",
                        mv.destination.display()
                    ),
                    crate::i18n::Lang::En => format!(
                        "name conflict since the analysis: {} now exists; no overwriting, no automatic rename",
                        mv.destination.display()
                    ),
                },
            });
            continue;
        }

        let dest_dir = mv
            .destination
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default();

        // 5) Aucun doublon apparu dans le dossier destination.
        let check_hash = match &mv.content_hash {
            Some(h) => Some(h.clone()),
            None => sha256_file(&mv.source),
        };
        let Some(check_hash) = check_hash else {
            report.errors.push(plan::UnprocessedFile {
                source: mv.source.clone(),
                reason: tr(
                    "lecture du contenu impossible pour vérifier les doublons — fichier laissé en place",
                    "could not read content to check duplicates: file left in place",
                )
                .to_string(),
            });
            continue;
        };
        if let Some(existing) = duplicate_in_destination(&dest_dir, &check_hash, meta.len()) {
            report.ignored.push(plan::UnprocessedFile {
                source: mv.source.clone(),
                reason: match lang {
                    crate::i18n::Lang::Fr => format!(
                        "doublon apparu dans la destination depuis l'analyse : {} — aucun déplacement, aucun fichier supprimé",
                        existing.display()
                    ),
                    crate::i18n::Lang::En => format!(
                        "duplicate appeared in the destination since the analysis: {}: nothing moved, nothing deleted",
                        existing.display()
                    ),
                },
            });
            continue;
        }

        // 6) Dossier cible présent ou créable selon les réglages.
        if !dir_exists(&dest_dir) {
            if !ctx.settings.create_missing_targets {
                report.errors.push(plan::UnprocessedFile {
                    source: mv.source.clone(),
                    reason: match lang {
                        crate::i18n::Lang::Fr => format!(
                            "dossier cible absent : {} — création automatique désactivée, fichier laissé en place",
                            dest_dir.display()
                        ),
                        crate::i18n::Lang::En => format!(
                            "target folder missing: {}: automatic creation off, file left in place",
                            dest_dir.display()
                        ),
                    },
                });
                continue;
            }
            if let Err(e) = fs::create_dir_all(api_path(&dest_dir)) {
                report.errors.push(plan::UnprocessedFile {
                    source: mv.source.clone(),
                    reason: match lang {
                        crate::i18n::Lang::Fr => format!(
                            "création du dossier cible impossible : {} ({e}) — fichier laissé en place",
                            dest_dir.display()
                        ),
                        crate::i18n::Lang::En => format!(
                            "could not create target folder: {} ({e}): file left in place",
                            dest_dir.display()
                        ),
                    },
                });
                continue;
            }
        }

        // Déplacement vers la destination exacte du plan. Tout échec va dans `errors`
        // avec raison en français, sans `Decision`.
        if let Err(e) = move_file(&mv.source, &mv.destination) {
            let reason = if e.kind() == std::io::ErrorKind::NotFound {
                tr(
                    "fichier disparu au moment du déplacement — fichier laissé en place",
                    "file disappeared while moving: file left in place",
                )
                .to_string()
            } else if is_lock_error(&e) {
                tr(
                    "fichier verrouillé par un autre programme au moment du déplacement — fichier laissé en place, nouvel essai plus tard",
                    "file locked by another program while moving: file left in place, retry later",
                )
                .to_string()
            } else if is_cross_device_error(&e) {
                match lang {
                    crate::i18n::Lang::Fr => format!(
                        "déplacement inter-disque impossible sans copie (aucune suppression automatique) : {} → {} · fichier laissé en place",
                        mv.source.display(),
                        mv.destination.display()
                    ),
                    crate::i18n::Lang::En => format!(
                        "cross-device move impossible without copying (no automatic deletion): {} → {} · file left in place",
                        mv.source.display(),
                        mv.destination.display()
                    ),
                }
            } else {
                match lang {
                    crate::i18n::Lang::Fr => format!(
                        "déplacement impossible : {} → {} ({e}) — fichier source conservé",
                        mv.source.display(),
                        mv.destination.display()
                    ),
                    crate::i18n::Lang::En => format!(
                        "move failed: {} → {} ({e}): source file kept",
                        mv.source.display(),
                        mv.destination.display()
                    ),
                }
            };
            report.errors.push(plan::UnprocessedFile {
                source: mv.source.clone(),
                reason,
            });
            continue;
        }

        let mut explanation = plan::compose_explanation(mv);
        let dest_name = mv
            .destination
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if dest_name != file_name {
            explanation.push_str(&match lang {
                crate::i18n::Lang::Fr => {
                    format!(" · renommé « {dest_name} » pour éviter un écrasement")
                }
                crate::i18n::Lang::En => {
                    format!(" · renamed \"{dest_name}\" to avoid overwriting")
                }
            });
        }
        let new_entry = NewEntry {
            timestamp: now_local_string(),
            file_name: file_name.clone(),
            source_dir: source_dir_s,
            dest_dir: dest_dir.display().to_string(),
            source_path: mv.source.display().to_string(),
            dest_path: mv.destination.display().to_string(),
            method: mv.method,
            status: Status::Moved,
            explanation: crate::model::truncate_chars(&explanation, 600),
            real_kind: mv.kind.as_db().to_string(),
            file_size: mv.size_bytes,
            content_hash: Some(check_hash),
        };
        let (entry, warning) = record_executed_move(ctx, new_entry);
        if let Some(warning) = warning {
            report.errors.push(plan::UnprocessedFile {
                source: mv.source.clone(),
                reason: warning,
            });
        }
        if entry.id != 0 {
            report.moved_ids.push(entry.id);
        }
        report.bytes_freed += mv.size_bytes;
        if ctx.settings.detect_duplicates && mv.kind == FileKind::Image && entry.id != 0 {
            if let Some(phash) = perceptual_hash(&mv.destination) {
                let _ = ctx.history.store_phash(entry.id, &phash);
            }
        }
        // Une entrée sans trace (id 0, historique indisponible) ne part pas en
        // décision : l'utilisateur est déjà prévenu via `errors` et l'undo
        // refuse explicitement l'id 0 — pas d'entrée fantôme à l'écran.
        if entry.id != 0 {
            emit(JobEvent::Decision(entry));
        }
    }

    // Dernière progression : tous les fichiers cochés ont été traités, la barre
    // atteint le total (comme la passe de tri direct).
    emit(JobEvent::Progress {
        done: total_selected,
        total: total_selected,
        current: String::new(),
    });

    // Sélectionnée mais absente du plan (fichier laissé en place à l'analyse, etc.).
    for source in selected {
        let already_reported = report.not_processed.iter().any(|p| same_path(p, source));
        if !already_reported && !plan.moves.iter().any(|m| same_path(&m.source, source)) {
            report.not_processed.push(source.clone());
        }
    }
    report
}

fn duplicate_in_destination(dest_dir: &Path, hash: &str, size_bytes: u64) -> Option<PathBuf> {
    let entries = fs::read_dir(api_path(dest_dir)).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = fs::symlink_metadata(api_path(&p)) else {
            continue;
        };
        if !meta.is_file() || meta.len() != size_bytes {
            continue;
        }
        if sha256_file(&p).as_deref() == Some(hash) {
            return Some(p);
        }
    }
    None
}

/// Enregistre un mouvement exécuté et signale toute trace manquante (journal / historique).
/// Le déplacement n'est jamais annulé : la raison retournée est explicitement
/// « déplacé mais non journalisé : … » pour l'utilisateur.
fn record_executed_move(
    ctx: &EngineCtx<'_>,
    new_entry: NewEntry,
) -> (HistoryEntry, Option<String>) {
    match ctx.history.insert(&new_entry) {
        Ok(entry) => {
            let warning = append_log_lang(
                ctx.log_path,
                &entry,
                entry.status.label(ctx.settings.lang),
                ctx.settings.lang,
            )
            .err()
            .map(|e| match ctx.settings.lang {
                crate::i18n::Lang::Fr => format!(
                    "déplacé mais non journalisé : journal des décisions non mis à jour : {e}"
                ),
                crate::i18n::Lang::En => {
                    format!("moved but not logged: decisions log not updated: {e}")
                }
            });
            (entry, warning)
        }
        Err(err) => {
            eprintln!("coldsort: écriture historique impossible : {err}");
            let entry = HistoryEntry {
                id: 0,
                timestamp: new_entry.timestamp,
                file_name: new_entry.file_name,
                source_dir: new_entry.source_dir,
                dest_dir: new_entry.dest_dir,
                source_path: new_entry.source_path,
                dest_path: new_entry.dest_path,
                method: new_entry.method,
                status: new_entry.status,
                explanation: new_entry.explanation,
                real_kind: new_entry.real_kind,
                file_size: new_entry.file_size,
                content_hash: new_entry.content_hash,
                undone: false,
            };
            let log_err = append_log_lang(
                ctx.log_path,
                &entry,
                entry.status.label(ctx.settings.lang),
                ctx.settings.lang,
            )
            .err();
            let warning = match (log_err, ctx.settings.lang) {
                (Some(e), crate::i18n::Lang::Fr) => format!(
                    "déplacé mais non journalisé : historique non mis à jour ({err}) et journal des décisions non écrit : {e}"
                ),
                (Some(e), crate::i18n::Lang::En) => format!(
                    "moved but not logged: history not updated ({err}) and decisions log not written: {e}"
                ),
                (None, crate::i18n::Lang::Fr) => {
                    format!("déplacé mais non journalisé : historique non mis à jour : {err}")
                }
                (None, crate::i18n::Lang::En) => {
                    format!("moved but not logged: history not updated: {err}")
                }
            };
            (entry, Some(warning))
        }
    }
}

fn count_entry(summary: &mut JobSummary, entry: &HistoryEntry) {
    if entry.id != 0 || entry.status != Status::Error {
        summary.analyzed += 1;
    }
    match entry.status {
        Status::Moved => {
            summary.moved += 1;
            summary.bytes_freed += entry.file_size;
        }
        Status::Simulated => summary.simulated += 1,
        Status::Duplicate => summary.duplicates += 1,
        Status::Ignored => summary.ignored += 1,
        Status::Error => summary.errors += 1,
        Status::Undone => {}
    }
}

fn record_ignored(
    ctx: &EngineCtx<'_>,
    path: &Path,
    file_name: &str,
    explanation: &str,
) -> HistoryEntry {
    let source_dir = path
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    record(
        ctx,
        NewEntry {
            timestamp: now_local_string(),
            file_name: file_name.to_string(),
            source_dir,
            dest_dir: String::new(),
            source_path: path.display().to_string(),
            dest_path: String::new(),
            method: Method::Analysis,
            status: Status::Ignored,
            explanation: explanation.to_string(),
            real_kind: FileKind::Other.as_db().to_string(),
            file_size: fs::symlink_metadata(api_path(path))
                .map(|m| m.len())
                .unwrap_or(0),
            content_hash: None,
        },
    )
}

fn process_file(
    ctx: &EngineCtx<'_>,
    path: &Path,
    mode: JobMode,
    seen_hashes: &mut HashMap<String, String>,
    capture: Option<&Arc<Mutex<plan::PlanCapture>>>,
) -> FileOutcome {
    let settings = ctx.settings;
    let lang = settings.lang;
    let tr = |fr: &'static str, en: &'static str| lang.tr(fr, en);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "fichier".to_string());
    let source_dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();

    match lock_state(path) {
        LockState::Ready => {}
        LockState::InProgress => {
            return FileOutcome::Locked {
                explanation: tr(
                    "fichier en cours de téléchargement (extension temporaire) — ignoré, nouvel essai plus tard",
                    "file still downloading (temporary extension): skipped, retry later",
                )
                .to_string(),
            }
        }
        LockState::Locked => {
            return FileOutcome::Locked {
                explanation: tr(
                    "fichier verrouillé par un autre programme — ignoré, nouvel essai plus tard",
                    "file locked by another program: skipped, retry later",
                )
                .to_string(),
            }
        }
    }

    let meta = match fs::symlink_metadata(api_path(path)) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileOutcome::Gone,
        Err(e) => {
            let entry = record_simple_error(
                ctx,
                path,
                &file_name,
                &match lang {
                    crate::i18n::Lang::Fr => format!("accès au fichier impossible : {e}"),
                    crate::i18n::Lang::En => format!("could not access file: {e}"),
                },
            );
            capture_left(
                &capture,
                path,
                plan::LeftCategory::Error,
                &entry.explanation,
            );
            return FileOutcome::Decided(entry);
        }
    };
    if !meta.is_file() {
        return FileOutcome::Gone;
    }
    let fingerprint = fingerprint_of(&meta);
    let size_bytes = meta.len();
    let source_dir_s = source_dir.display().to_string();

    let detected = match detect_path(path) {
        Ok(d) => d,
        Err(e) => {
            if !path_exists(path) {
                return FileOutcome::Gone;
            }
            let entry = record_simple_error(
                ctx,
                path,
                &file_name,
                &match lang {
                    crate::i18n::Lang::Fr => format!("analyse des octets impossible : {e}"),
                    crate::i18n::Lang::En => format!("could not analyze bytes: {e}"),
                },
            );
            capture_left(
                &capture,
                path,
                plan::LeftCategory::Error,
                &entry.explanation,
            );
            return FileOutcome::Decided(entry);
        }
    };
    let phash = if settings.detect_duplicates && detected.kind == FileKind::Image {
        perceptual_hash(&api_path(path))
    } else {
        None
    };

    // 3) Extraction de texte et analyse du contenu pour les documents (et le code source).
    let text: Option<String> = extract_text(path, &detected, DEFAULT_MAX_CHARS);
    let theme: ThemeResult = if detected.kind == FileKind::Document {
        classify_document(&file_name, text.as_deref().unwrap_or(""))
    } else {
        ThemeResult {
            theme: None,
            folder: None,
            confidence: 0.0,
            ambiguous: false,
            reasons: Vec::new(),
            top_score: 0.0,
        }
    };

    // 4) Règles explicites, 5) heuristique puis repli.
    let plan = plan_choice(
        settings,
        path,
        &detected,
        &file_name,
        size_bytes,
        text.as_deref(),
        &theme,
    );

    // Sécurité : ne jamais « déplacer » un fichier vers son propre dossier (créerait un doublon renommé).
    if same_path(&plan.dest_dir, &source_dir) {
        let explanation = match lang {
            crate::i18n::Lang::Fr => format!(
                "configuration invalide : la destination « {} » est identique au dossier source — fichier laissé en place",
                plan.dest_dir.display()
            ),
            crate::i18n::Lang::En => format!(
                "invalid configuration: destination \"{}\" is the same as the source folder: file left in place",
                plan.dest_dir.display()
            ),
        };
        let entry = record_entry_status(
            ctx,
            path,
            &file_name,
            &source_dir_s,
            &plan.dest_dir.display().to_string(),
            path.display().to_string(),
            plan.method,
            Status::Error,
            &explanation,
            &detected,
            size_bytes,
            None,
        );
        capture_left(
            &capture,
            path,
            plan::LeftCategory::Error,
            &entry.explanation,
        );
        return FileOutcome::Decided(entry);
    }

    // Détection de doublons (empreinte SHA-256) avant toute décision de déplacement.
    let content_hash = if settings.detect_duplicates {
        sha256_file(path)
    } else {
        None
    };
    if let (Some(hash), Some(_)) = (&content_hash, &content_hash) {
        if let Some(reference) = find_duplicate(
            ctx,
            hash,
            size_bytes,
            &plan.dest_dir,
            seen_hashes,
            mode == JobMode::Simulate,
        ) {
            let would_be =
                resolve_destination(&plan.dest_dir, &file_name, settings.rename_conflicts)
                    .unwrap_or_else(|| plan.dest_dir.join(&file_name));
            let explanation = match lang {
                crate::i18n::Lang::Fr => format!(
                    "doublon de {reference} (empreinte SHA-256 identique) — aucun déplacement, aucun fichier supprimé · {}",
                    plan.explanation
                ),
                crate::i18n::Lang::En => format!(
                    "duplicate of {reference} (identical SHA-256 fingerprint): nothing moved, nothing deleted · {}",
                    plan.explanation
                ),
            };
            let entry = record_entry_status(
                ctx,
                path,
                &file_name,
                &source_dir_s,
                &plan.dest_dir.display().to_string(),
                would_be.display().to_string(),
                plan.method,
                Status::Duplicate,
                &explanation,
                &detected,
                size_bytes,
                content_hash.clone(),
            );
            capture_left(
                &capture,
                path,
                plan::LeftCategory::Duplicate,
                &entry.explanation,
            );
            return FileOutcome::Decided(entry);
        }
    }

    // Doublon visuel (image proche, mais non identique) : aucun déplacement, aucun écrasement.
    if let Some(phash) = &phash {
        if let Ok(Some(reference)) = ctx.history.find_near_duplicate(phash, 6) {
            let would_be =
                resolve_destination(&plan.dest_dir, &file_name, settings.rename_conflicts)
                    .unwrap_or_else(|| plan.dest_dir.join(&file_name));
            let explanation = match lang {
                crate::i18n::Lang::Fr => format!(
                    "image visuellement proche de {} (distance perceptive ≤ 6/64) — aucun déplacement, aucun fichier supprimé · {}",
                    reference.dest_path, plan.explanation
                ),
                crate::i18n::Lang::En => format!(
                    "image visually similar to {} (perceptual distance ≤ 6/64): nothing moved, nothing deleted · {}",
                    reference.dest_path, plan.explanation
                ),
            };
            let entry = record_entry_status(
                ctx,
                path,
                &file_name,
                &source_dir_s,
                &plan.dest_dir.display().to_string(),
                would_be.display().to_string(),
                plan.method,
                Status::Duplicate,
                &explanation,
                &detected,
                size_bytes,
                content_hash.clone(),
            );
            capture_left(
                &capture,
                path,
                plan::LeftCategory::Duplicate,
                &entry.explanation,
            );
            return FileOutcome::Decided(entry);
        }
    }

    // Création automatique des dossiers cibles manquants (jamais en simulation).
    if !dir_exists(&plan.dest_dir) && !settings.create_missing_targets {
        let explanation = match lang {
            crate::i18n::Lang::Fr => format!(
                "dossier cible absent : {} — création automatique désactivée, fichier laissé en place · {}",
                plan.dest_dir.display(),
                plan.explanation
            ),
            crate::i18n::Lang::En => format!(
                "target folder missing: {}: automatic creation off, file left in place · {}",
                plan.dest_dir.display(),
                plan.explanation
            ),
        };
        let entry = record_entry_status(
            ctx,
            path,
            &file_name,
            &source_dir_s,
            &plan.dest_dir.display().to_string(),
            plan.dest_dir.join(&file_name).display().to_string(),
            plan.method,
            Status::Error,
            &explanation,
            &detected,
            size_bytes,
            content_hash.clone(),
        );
        capture_left(
            &capture,
            path,
            plan::LeftCategory::Error,
            &entry.explanation,
        );
        return FileOutcome::Decided(entry);
    }

    let dest_path = match resolve_destination(&plan.dest_dir, &file_name, settings.rename_conflicts)
    {
        Some(p) => p,
        None => {
            let explanation = match lang {
                crate::i18n::Lang::Fr => format!(
                    "conflit de nom : « {} » existe déjà dans {} et le renommage automatique est désactivé — aucun écrasement · {}",
                    file_name,
                    plan.dest_dir.display(),
                    plan.explanation
                ),
                crate::i18n::Lang::En => format!(
                    "name conflict: \"{}\" already exists in {} and automatic renaming is off: no overwriting · {}",
                    file_name,
                    plan.dest_dir.display(),
                    plan.explanation
                ),
            };
            let entry = record_entry_status(
                ctx,
                path,
                &file_name,
                &source_dir_s,
                &plan.dest_dir.display().to_string(),
                plan.dest_dir.join(&file_name).display().to_string(),
                plan.method,
                Status::Ignored,
                &explanation,
                &detected,
                size_bytes,
                content_hash.clone(),
            );
            capture_left(
                &capture,
                path,
                plan::LeftCategory::Skipped,
                &entry.explanation,
            );
            return FileOutcome::Decided(entry);
        }
    };

    let renamed = dest_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string() != file_name)
        .unwrap_or(false);

    if mode == JobMode::Simulate {
        let mut explanation = match lang {
            crate::i18n::Lang::Fr => format!("simulation : {}", plan.explanation),
            crate::i18n::Lang::En => format!("simulation: {}", plan.explanation),
        };
        if renamed {
            explanation.push_str(&match lang {
                crate::i18n::Lang::Fr => format!(
                    " · serait renommé « {} » pour éviter un conflit",
                    dest_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                ),
                crate::i18n::Lang::En => format!(
                    " · would be renamed \"{}\" to avoid a conflict",
                    dest_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                ),
            });
        }
        if let Some(h) = &content_hash {
            seen_hashes
                .entry(h.clone())
                .or_insert_with(|| dest_path.display().to_string());
        }
        let entry = record_entry_status(
            ctx,
            path,
            &file_name,
            &source_dir_s,
            &plan.dest_dir.display().to_string(),
            dest_path.display().to_string(),
            plan.method,
            Status::Simulated,
            &explanation,
            &detected,
            size_bytes,
            content_hash.clone(),
        );
        // Journal en échec (entrée non persistée, id 0) : ne pas inscrire un
        // mouvement au plan sans trace ; le fichier reste en place (Error).
        if entry.id == 0 {
            capture_left(
                &capture,
                path,
                plan::LeftCategory::Error,
                tr(
                    "journal indisponible : décision non journalisée — fichier laissé en place",
                    "history unavailable: decision not logged: file left in place",
                ),
            );
            return FileOutcome::Decided(entry);
        }
        if let Some(cap) = &capture {
            let mut guard = cap.lock().unwrap_or_else(|e| e.into_inner());
            guard.moves.push(plan::PlannedMove {
                source: path.to_path_buf(),
                destination: dest_path.clone(),
                raison_fr: plan.raison_fr.clone(),
                preuves: plan.preuves.clone(),
                method: plan.method,
                kind: detected.kind,
                size_bytes,
                fingerprint,
                content_hash: content_hash.clone(),
                a_verifier: plan.a_verifier,
                simulated_entry_id: entry.id,
            });
        }
        return FileOutcome::Decided(entry);
    }

    // Déplacement réel : créer le dossier cible (et le sous-dossier thématique) si autorisé.
    if !dir_exists(&plan.dest_dir) {
        if let Err(e) = fs::create_dir_all(api_path(&plan.dest_dir)) {
            let explanation = match lang {
                crate::i18n::Lang::Fr => format!(
                    "création du dossier cible impossible : {} ({e}) — fichier laissé en place · {}",
                    plan.dest_dir.display(),
                    plan.explanation
                ),
                crate::i18n::Lang::En => format!(
                    "could not create target folder: {} ({e}): file left in place · {}",
                    plan.dest_dir.display(),
                    plan.explanation
                ),
            };
            let entry = record_entry_status(
                ctx,
                path,
                &file_name,
                &source_dir_s,
                &plan.dest_dir.display().to_string(),
                dest_path.display().to_string(),
                plan.method,
                Status::Error,
                &explanation,
                &detected,
                size_bytes,
                content_hash.clone(),
            );
            return FileOutcome::Decided(entry);
        }
    }

    // Re-vérifie le conflit juste avant le déplacement (fenêtre de course minimale).
    if path_exists(&dest_path) {
        let explanation = match lang {
            crate::i18n::Lang::Fr => format!(
                "conflit de nom au moment du déplacement : {} existe désormais — aucun écrasement · {}",
                dest_path.display(),
                plan.explanation
            ),
            crate::i18n::Lang::En => format!(
                "name conflict while moving: {} now exists: no overwriting · {}",
                dest_path.display(),
                plan.explanation
            ),
        };
        let entry = record_entry_status(
            ctx,
            path,
            &file_name,
            &source_dir_s,
            &plan.dest_dir.display().to_string(),
            dest_path.display().to_string(),
            plan.method,
            Status::Ignored,
            &explanation,
            &detected,
            size_bytes,
            content_hash,
        );
        return FileOutcome::Decided(entry);
    }

    if let Err(e) = move_file(path, &dest_path) {
        if e.kind() == std::io::ErrorKind::NotFound {
            return FileOutcome::Gone;
        }
        if is_lock_error(&e) {
            return FileOutcome::Locked {
                explanation: tr(
                    "fichier verrouillé par un autre programme — ignoré, nouvel essai plus tard",
                    "file locked by another program: skipped, retry later",
                )
                .to_string(),
            };
        }
        let explanation = if is_cross_device_error(&e) {
            match lang {
                crate::i18n::Lang::Fr => format!(
                    "déplacement inter-disque impossible sans copie (aucune suppression automatique) : {} → {} · fichier laissé en place",
                    path.display(),
                    dest_path.display()
                ),
                crate::i18n::Lang::En => format!(
                    "cross-device move impossible without copying (no automatic deletion): {} → {} · file left in place",
                    path.display(),
                    dest_path.display()
                ),
            }
        } else {
            match lang {
                crate::i18n::Lang::Fr => format!(
                    "déplacement impossible : {} → {} ({e}) — fichier source conservé",
                    path.display(),
                    dest_path.display()
                ),
                crate::i18n::Lang::En => format!(
                    "move failed: {} → {} ({e}): source file kept",
                    path.display(),
                    dest_path.display()
                ),
            }
        };
        let entry = record_entry_status(
            ctx,
            path,
            &file_name,
            &source_dir_s,
            &plan.dest_dir.display().to_string(),
            dest_path.display().to_string(),
            plan.method,
            Status::Error,
            &explanation,
            &detected,
            size_bytes,
            content_hash,
        );
        return FileOutcome::Decided(entry);
    }

    let mut explanation = plan.explanation;
    if renamed {
        explanation.push_str(&match lang {
            crate::i18n::Lang::Fr => format!(
                " · renommé « {} » pour éviter un écrasement",
                dest_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
            crate::i18n::Lang::En => format!(
                " · renamed \"{}\" to avoid overwriting",
                dest_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
        });
    }
    if let Some(h) = &content_hash {
        seen_hashes
            .entry(h.clone())
            .or_insert_with(|| dest_path.display().to_string());
    }
    let entry = record_entry_status(
        ctx,
        path,
        &file_name,
        &source_dir_s,
        &plan.dest_dir.display().to_string(),
        dest_path.display().to_string(),
        plan.method,
        Status::Moved,
        &explanation,
        &detected,
        size_bytes,
        content_hash,
    );
    // Pas d'empreinte pour une entrée sans id (échec d'historique) : éviter une
    // ligne orpheline dans image_phash (le garde id != 0 du chemin execute_plan).
    if entry.id != 0 {
        if let Some(phash) = &phash {
            let _ = ctx.history.store_phash(entry.id, phash);
        }
    }
    FileOutcome::Decided(entry)
}

fn capture_left(
    capture: &Option<&Arc<Mutex<plan::PlanCapture>>>,
    source: &Path,
    category: plan::LeftCategory,
    raison_fr: &str,
) {
    if let Some(cap) = capture {
        let mut guard = cap.lock().unwrap_or_else(|e| e.into_inner());
        guard.left_in_place.push(plan::LeftInPlace {
            source: source.to_path_buf(),
            category,
            raison_fr: raison_fr.to_string(),
        });
    }
}

fn record_simple_error(
    ctx: &EngineCtx<'_>,
    path: &Path,
    file_name: &str,
    explanation: &str,
) -> HistoryEntry {
    let source_dir = path
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    record(
        ctx,
        NewEntry {
            timestamp: now_local_string(),
            file_name: file_name.to_string(),
            source_dir,
            dest_dir: String::new(),
            source_path: path.display().to_string(),
            dest_path: String::new(),
            method: Method::Analysis,
            status: Status::Error,
            explanation: explanation.to_string(),
            real_kind: FileKind::Other.as_db().to_string(),
            file_size: 0,
            content_hash: None,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn record_entry_status(
    ctx: &EngineCtx<'_>,
    path: &Path,
    file_name: &str,
    source_dir: &str,
    dest_dir: impl AsRef<str>,
    dest_path: impl AsRef<str>,
    method: Method,
    status: Status,
    explanation: &str,
    detected: &DetectedFile,
    size_bytes: u64,
    content_hash: Option<String>,
) -> HistoryEntry {
    record(
        ctx,
        NewEntry {
            timestamp: now_local_string(),
            file_name: file_name.to_string(),
            source_dir: source_dir.to_string(),
            dest_dir: dest_dir.as_ref().to_string(),
            source_path: path.display().to_string(),
            dest_path: dest_path.as_ref().to_string(),
            method,
            status,
            explanation: crate::model::truncate_chars(explanation, 600),
            real_kind: detected.kind.as_db().to_string(),
            file_size: size_bytes,
            content_hash,
        },
    )
}

fn find_duplicate(
    ctx: &EngineCtx<'_>,
    hash: &str,
    size_bytes: u64,
    dest_dir: &Path,
    seen_hashes: &mut HashMap<String, String>,
    simulation: bool,
) -> Option<String> {
    if let Some(reference) = seen_hashes.get(hash) {
        // En simulation, le fichier de référence n'existe pas encore (destination
        // planifiée) : le chemin suffit comme preuve. En tri réel, la référence
        // doit toujours être là — sinon le fichier supprimé entre-temps n'est
        // plus un doublon valable.
        let valid = if simulation {
            reference.contains('/') || reference.contains('\\')
        } else {
            path_exists(Path::new(reference))
        };
        if valid {
            return Some(reference.clone());
        }
    }
    if let Ok(Some(prev)) = ctx.history.find_active_by_hash(hash) {
        if path_exists(Path::new(&prev.dest_path)) {
            return Some(prev.dest_path);
        }
    }
    // Compare aux fichiers déjà présents dans le dossier de destination (même taille uniquement).
    let entries = match fs::read_dir(api_path(dest_dir)) {
        Ok(e) => e,
        Err(_) => return None,
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = fs::symlink_metadata(api_path(&p)) else {
            continue;
        };
        if !meta.is_file() || meta.len() != size_bytes {
            continue;
        }
        let Some(existing_hash) = sha256_file(&p) else {
            continue;
        };
        seen_hashes
            .entry(existing_hash.clone())
            .or_insert_with(|| p.display().to_string());
        if existing_hash == hash {
            return Some(p.display().to_string());
        }
    }
    None
}

pub mod plan;
mod planning;
mod runtime;
#[cfg(test)]
mod tests;

pub use plan::{
    build_plan, ExecutionReport, FrozenPlan, LeftCategory, LeftInPlace, PlannedMove, StopToken,
    UnprocessedFile,
};
use planning::plan_choice;
pub use runtime::{
    folder_is_accessible, run_watcher, summary_message, text_contains_keyword, undo_entries,
    worker_execute_plan, worker_run_job, worker_undo,
};
