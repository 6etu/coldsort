//! Exécution en arrière-plan : workers, annulation et surveillance continue.

use super::*;
use notify::{RecursiveMode, Watcher};

/// Rapport d'annulation (un fichier ou un lot).
#[derive(Clone, Debug, Default)]
pub struct UndoReport {
    pub restored: usize,
    pub failed: usize,
    /// Fichiers réellement restaurés : (id d'historique, nom).
    pub successes: Vec<(i64, String)>,
    /// Échec par fichier : (nom du fichier, raison en français).
    pub failures: Vec<(String, String)>,
    /// Résumé lisible calculé à la fin (restauration/échecs).
    pub message: String,
}

impl UndoReport {
    pub fn summary(&self) -> String {
        self.summary_lang(crate::i18n::Lang::Fr)
    }

    pub fn summary_lang(&self, lang: crate::i18n::Lang) -> String {
        match (self.restored, self.failed, lang) {
            (0, 0, crate::i18n::Lang::Fr) => "aucune entrée à annuler".to_string(),
            (0, 0, crate::i18n::Lang::En) => "nothing to undo".to_string(),
            (r, 0, crate::i18n::Lang::Fr) => {
                format!("{r} fichier(s) remis à leur emplacement d'origine")
            }
            (r, 0, crate::i18n::Lang::En) => {
                format!("{r} file(s) restored to their original location")
            }
            (0, f, crate::i18n::Lang::Fr) => format!("annulation impossible ({f} échec(s))"),
            (0, f, crate::i18n::Lang::En) => format!("undo failed ({f} failure(s))"),
            (r, f, crate::i18n::Lang::Fr) => {
                format!("{r} fichier(s) restauré(s), {f} échec(s)")
            }
            (r, f, crate::i18n::Lang::En) => {
                format!("{r} file(s) restored, {f} failure(s)")
            }
        }
    }
}

/// Remet un fichier (ou un lot) à son emplacement d'origine, sans jamais écraser.
pub fn undo_entries(ctx: &EngineCtx<'_>, ids: &[i64]) -> UndoReport {
    let lang = ctx.settings.lang;
    let tr = |fr: &'static str, en: &'static str| lang.tr(fr, en);
    let mut report = UndoReport::default();
    for &id in ids {
        // Garantie : l'entrée fantôme « déplacé mais non journalisé » (id 0)
        // n'est jamais tentée — il n'y a aucune trace à restaurer.
        if id == 0 {
            report.failed += 1;
            report.failures.push((
                "entrée #0".to_string(),
                tr(
                    "déplacé mais non journalisé — rien à restaurer",
                    "moved but not logged: nothing to restore",
                )
                .to_string(),
            ));
            continue;
        }
        let entry = match ctx.history.get(id) {
            Ok(Some(e)) => e,
            Ok(None) => {
                report.failed += 1;
                report.failures.push((
                    format!("#{id}"),
                    tr(
                        "entrée introuvable dans l'historique",
                        "entry not found in history",
                    )
                    .to_string(),
                ));
                continue;
            }
            Err(e) => {
                report.failed += 1;
                report.failures.push((
                    format!("#{id}"),
                    match lang {
                        crate::i18n::Lang::Fr => format!("lecture de l'entrée impossible : {e}"),
                        crate::i18n::Lang::En => format!("could not read entry: {e}"),
                    },
                ));
                continue;
            }
        };
        let name = entry.file_name.clone();
        if !entry.is_undoable() {
            report.failed += 1;
            report.failures.push((
                name,
                tr(
                    "l'entrée n'est pas un déplacement annulable",
                    "the entry is not an undoable move",
                )
                .to_string(),
            ));
            continue;
        }
        let dest_path = PathBuf::from(&entry.dest_path);
        if !path_exists(&dest_path) {
            report.failed += 1;
            report.failures.push((
                name.clone(),
                match lang {
                    crate::i18n::Lang::Fr => {
                        format!("destination absente : {} n'existe plus", entry.dest_path)
                    }
                    crate::i18n::Lang::En => {
                        format!("destination missing: {} no longer exists", entry.dest_path)
                    }
                },
            ));
            let _ = append_log_lang(
                ctx.log_path,
                &entry,
                tr(
                    "annulation impossible (destination absente)",
                    "undo failed (destination missing)",
                ),
                lang,
            );
            continue;
        }
        let source_dir = PathBuf::from(&entry.source_dir);
        if !dir_exists(&source_dir) {
            if let Err(e) = fs::create_dir_all(api_path(&source_dir)) {
                report.failed += 1;
                report.failures.push((
                    name.clone(),
                    match lang {
                        crate::i18n::Lang::Fr => {
                            format!("recréation du dossier source impossible : {e}")
                        }
                        crate::i18n::Lang::En => {
                            format!("could not recreate source folder: {e}")
                        }
                    },
                ));
                continue;
            }
        }
        let restore_path = match resolve_destination(&source_dir, &entry.file_name, true) {
            Some(p) => p,
            None => {
                report.failed += 1;
                report.failures.push((
                    name.clone(),
                    tr(
                        "aucun nom disponible pour restaurer (dossier source occupé)",
                        "no name available to restore (source folder taken)",
                    )
                    .to_string(),
                ));
                continue;
            }
        };
        let renamed = restore_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string() != entry.file_name)
            .unwrap_or(false);
        if let Err(e) = super::move_file(&api_path(&dest_path), &api_path(&restore_path)) {
            report.failed += 1;
            report.failures.push((
                name.clone(),
                match lang {
                    crate::i18n::Lang::Fr => format!("déplacement retour impossible : {e}"),
                    crate::i18n::Lang::En => format!("move back failed: {e}"),
                },
            ));
            let _ = append_log_lang(
                ctx.log_path,
                &entry,
                tr(
                    "annulation impossible (déplacement retour)",
                    "undo failed (move back)",
                ),
                lang,
            );
            continue;
        }
        match ctx.history.mark_undone(id) {
            // Un `Ok(false)` signifie que l'entrée n'était plus « déplacé » au
            // moment de la mise à jour : échec explicite, jamais compté restauré.
            Ok(false) => {
                report.failed += 1;
                report.failures.push((
                    name.clone(),
                    tr(
                        "entrée déjà annulée — rien de plus à restaurer",
                        "entry already undone: nothing more to restore",
                    )
                    .to_string(),
                ));
                let _ = append_log_lang(
                    ctx.log_path,
                    &entry,
                    tr(
                        "annulation impossible (déjà annulée)",
                        "undo failed (already undone)",
                    ),
                    lang,
                );
                continue;
            }
            Err(e) => {
                report.failed += 1;
                report.failures.push((
                    name.clone(),
                    match lang {
                        crate::i18n::Lang::Fr => {
                            format!("fichier remis en place mais historique non mis à jour : {e}")
                        }
                        crate::i18n::Lang::En => {
                            format!("file restored but history not updated: {e}")
                        }
                    },
                ));
                let _ = append_log_lang(
                    ctx.log_path,
                    &entry,
                    tr(
                        "annulé (historique non mis à jour)",
                        "undone (history not updated)",
                    ),
                    lang,
                );
                continue;
            }
            Ok(true) => {}
        }
        let mut undo_entry = entry.clone();
        undo_entry.dest_path = restore_path.display().to_string();
        undo_entry.explanation = if renamed {
            match lang {
                crate::i18n::Lang::Fr => format!(
                    "annulé : remis à l'emplacement d'origine sous « {} » (nom d'origine occupé, aucun écrasement)",
                    restore_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                ),
                crate::i18n::Lang::En => format!(
                    "undone: restored to the original location as \"{}\" (original name taken, no overwriting)",
                    restore_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                ),
            }
        } else {
            tr(
                "annulé : remis à son emplacement d'origine",
                "undone: restored to its original location",
            )
            .to_string()
        };
        let _ = append_log_lang(ctx.log_path, &undo_entry, tr("annulé", "undone"), lang);
        report.restored += 1;
        report.successes.push((entry.id, name));
    }
    report.message = report.summary_lang(lang);
    report
}

fn open_worker_history(db_path: &Path, tx: &Sender<JobEvent>) -> Option<History> {
    match History::open(db_path) {
        Ok(h) => Some(h),
        Err(e) => {
            // Message moteur repris tel quel par le toast ; la langue est
            // portée par les réglages du worker, pas par ce helper.
            let _ = tx.send(JobEvent::Notice(format!("historique indisponible : {e}")));
            None
        }
    }
}

/// Point d'entrée d'un job à la demande (thread de travail).
pub fn worker_run_job(
    settings: Settings,
    db_path: PathBuf,
    log_path: PathBuf,
    mode: JobMode,
    job_lock: Arc<Mutex<()>>,
    stop: StopToken,
    tx: Sender<JobEvent>,
) {
    let _guard = job_lock.lock().unwrap_or_else(|e| e.into_inner());
    let Some(history) = open_worker_history(&db_path, &tx) else {
        let mut summary = JobSummary {
            mode: Some(mode),
            fatal: Some("historique indisponible".into()),
            ..Default::default()
        };
        summary.pending_after = count_pending(&settings);
        let _ = tx.send(JobEvent::JobFinished(summary));
        return;
    };
    let ctx = EngineCtx {
        settings: &settings,
        history: &history,
        log_path: &log_path,
    };
    if mode == JobMode::Simulate {
        let plan = build_plan(&ctx, &mut |ev| {
            let _ = tx.send(ev);
        });
        let _ = tx.send(JobEvent::PlanReady(plan));
        return;
    }
    run_job(&ctx, mode, &stop, &mut |ev| {
        let _ = tx.send(ev);
    });
}

/// Point d'entrée d'exécution d'une sélection du plan gelé (thread de travail).
pub fn worker_execute_plan(
    settings: Settings,
    db_path: PathBuf,
    log_path: PathBuf,
    plan: FrozenPlan,
    selected: Vec<PathBuf>,
    job_lock: Arc<Mutex<()>>,
    stop: StopToken,
    tx: Sender<JobEvent>,
) {
    let _guard = job_lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut summary = JobSummary {
        mode: Some(JobMode::Sort),
        total: selected.len(),
        ..Default::default()
    };
    let Some(history) = open_worker_history(&db_path, &tx) else {
        let mut fatal_summary = JobSummary {
            mode: Some(JobMode::Sort),
            fatal: Some("historique indisponible".into()),
            ..Default::default()
        };
        fatal_summary.pending_after = count_pending(&settings);
        let _ = tx.send(JobEvent::JobFinished(fatal_summary));
        return;
    };
    let ctx = EngineCtx {
        settings: &settings,
        history: &history,
        log_path: &log_path,
    };
    let _ = tx.send(JobEvent::JobStarted {
        mode: JobMode::Sort,
        total: selected.len(),
    });
    let report = execute_plan(&ctx, &plan, &selected, &stop, &mut |ev| {
        let _ = tx.send(ev);
    });
    let _ = tx.send(JobEvent::PlanExecuted(report.clone()));
    let _ = tx.send(JobEvent::Pending(count_pending(&settings)));
    summary.moved = report.moved_ids.len();
    summary.bytes_freed = report.bytes_freed;
    summary.ignored = report.ignored.len() + report.not_processed.len();
    summary.errors = report.errors.len();
    summary.stopped = report.stopped;
    summary.fatal = report.fatal.clone();
    summary.pending_after = count_pending(&settings);
    if summary.fatal.is_none() {
        let reasons: Vec<String> = report
            .ignored
            .iter()
            .chain(report.errors.iter())
            .take(3)
            .map(|u| {
                let name = u
                    .source
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| u.source.display().to_string());
                format!("« {name} » : {}", u.reason)
            })
            .collect();
        if !reasons.is_empty() {
            let extra = report.ignored.len() + report.errors.len() - reasons.len();
            let suffix = if extra > 0 {
                format!(" (+ {extra} autre(s))")
            } else {
                String::new()
            };
            // Un seul message : les Notice successives remplacent le toast
            // précédent, les motifs de queue étaient donc perdus à l'écran.
            let _ = tx.send(JobEvent::Notice(format!(
                "{} · {} fichier(s) laissé(s) en place{suffix} · {}",
                if report.stopped {
                    "tri arrêté"
                } else {
                    "tri terminé"
                },
                report.ignored.len() + report.errors.len(),
                reasons.join(" · "),
            )));
        }
    }
    let _ = tx.send(JobEvent::JobFinished(summary));
}

/// Point d'entrée d'une annulation (seul ou en lot) dans un thread de travail.
pub fn worker_undo(
    settings: Settings,
    db_path: PathBuf,
    log_path: PathBuf,
    ids: Vec<i64>,
    job_lock: Arc<Mutex<()>>,
    tx: Sender<JobEvent>,
) {
    let Some(history) = open_worker_history(&db_path, &tx) else {
        let _ = tx.send(JobEvent::UndoFinished {
            restored: 0,
            failed: ids.len(),
            successes: Vec::new(),
            failures: Vec::new(),
            message: "historique indisponible".into(),
        });
        return;
    };
    let report = {
        let _guard = job_lock.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = EngineCtx {
            settings: &settings,
            history: &history,
            log_path: &log_path,
        };
        undo_entries(&ctx, &ids)
    };
    let _ = tx.send(JobEvent::Pending(count_pending(&settings)));
    let _ = tx.send(JobEvent::UndoFinished {
        restored: report.restored,
        failed: report.failed,
        successes: report.successes,
        failures: report.failures,
        message: report.message,
    });
}

/// Boucle de surveillance continue : scrute le dossier, attend que les fichiers soient stables,
/// puis simule ou déplace selon le mode courant. Les fichiers verrouillés sont réessayés plus tard.
#[allow(clippy::too_many_arguments)]
pub fn run_watcher(
    settings: Arc<RwLock<Settings>>,
    db_path: PathBuf,
    log_path: PathBuf,
    tx: Sender<JobEvent>,
    paused: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    simulation: Arc<AtomicBool>,
    job_lock: Arc<Mutex<()>>,
    seen: Arc<Mutex<HashMap<PathBuf, Fingerprint>>>,
    wake: Arc<AtomicBool>,
) {
    let Some(history) = open_worker_history(&db_path, &tx) else {
        return;
    };
    let mut stability: HashMap<PathBuf, (Fingerprint, Instant)> = HashMap::new();
    let mut last_pending: Option<usize> = None;

    // Surveillance par événements : l'événement ne remplace pas la stabilité, il déclenche
    // simplement une passe plus vite que le polling. En cas d'échec, le polling continue.
    let wake_loop = wake.clone();
    let mut watcher: Option<notify::RecommendedWatcher> =
        notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if res.is_ok() {
                wake_loop.store(true, Ordering::Relaxed);
            }
        })
        .ok();
    let mut watched_folder: Option<PathBuf> = None;

    while !stop.load(Ordering::Relaxed) {
        let s = settings
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|e| e.into_inner().clone());
        if watched_folder.as_ref() != Some(&s.watched_folder) {
            if let Some(w) = watcher.as_mut() {
                if let Some(old) = watched_folder.take() {
                    let _ = w.unwatch(&old);
                }
                let _ = w.watch(&s.watched_folder, RecursiveMode::NonRecursive);
            }
            watched_folder = Some(s.watched_folder.clone());
        }
        let immediate_event = wake.swap(false, Ordering::Relaxed);
        if !s.continuous_watch || paused.load(Ordering::Relaxed) {
            sleep_interruptible(Duration::from_millis(300), &stop, &wake);
            continue;
        }

        let candidates = list_candidates(&s);
        let now = Instant::now();
        let settle = Duration::from_secs(s.settle_secs);
        let mut present: HashMap<PathBuf, Fingerprint> = HashMap::new();
        let mut eligible: Vec<(PathBuf, Fingerprint)> = Vec::new();
        for path in &candidates {
            let Ok(meta) = fs::symlink_metadata(api_path(path)) else {
                continue;
            };
            let fp = fingerprint_of(&meta);
            present.insert(path.clone(), fp);
            match stability.get(path) {
                Some((old_fp, since)) if *old_fp == fp => {
                    if now.duration_since(*since) >= settle {
                        eligible.push((path.clone(), fp));
                    }
                }
                _ => {
                    stability.insert(path.clone(), (fp, now));
                    if settle.is_zero() {
                        eligible.push((path.clone(), fp));
                    }
                }
            }
        }
        stability.retain(|p, _| present.contains_key(p));

        if !eligible.is_empty() {
            let mode = if simulation.load(Ordering::Relaxed) {
                JobMode::Simulate
            } else {
                JobMode::Sort
            };
            let ctx = EngineCtx {
                settings: &s,
                history: &history,
                log_path: &log_path,
            };
            let mut pass_seen_hashes: HashMap<String, String> = HashMap::new();
            for (path, fp) in eligible {
                if stop.load(Ordering::Relaxed) || paused.load(Ordering::Relaxed) {
                    break;
                }
                // Le mode peut changer pendant la passe (bouton « Trier maintenant »).
                let effective_mode = if simulation.load(Ordering::Relaxed) {
                    JobMode::Simulate
                } else {
                    JobMode::Sort
                };
                let _ = mode;
                if effective_mode == JobMode::Simulate {
                    let already = seen
                        .lock()
                        .map(|m| m.get(&path).copied() == Some(fp))
                        .unwrap_or(false);
                    if already {
                        continue;
                    }
                }
                let outcome = {
                    let _guard = job_lock.lock().unwrap_or_else(|e| e.into_inner());
                    if effective_mode == JobMode::Sort && !path_exists(&path) {
                        FileOutcome::Gone
                    } else {
                        process_file(&ctx, &path, effective_mode, &mut pass_seen_hashes, None)
                    }
                };
                match outcome {
                    FileOutcome::Decided(entry) => {
                        let _ = tx.send(JobEvent::Decision(entry.clone()));
                        if let Ok(mut map) = seen.lock() {
                            match (effective_mode, entry.status) {
                                (JobMode::Sort, Status::Moved) => {
                                    map.remove(&path);
                                }
                                _ => {
                                    map.insert(path.clone(), fp);
                                }
                            }
                        }
                    }
                    FileOutcome::Locked { .. } => {
                        // Fichier verrouillé ou en cours de téléchargement : nouvel essai à la prochaine passe.
                    }
                    FileOutcome::Gone => {
                        if let Ok(mut map) = seen.lock() {
                            map.remove(&path);
                        }
                    }
                }
            }
        }

        // Nettoie les empreintes vues devenues obsolètes.
        if let Ok(mut map) = seen.lock() {
            if map.len() > 4000 {
                map.retain(|p, _| path_exists(p));
            }
        }

        let pending = count_pending(&s);
        if last_pending != Some(pending) {
            last_pending = Some(pending);
            let _ = tx.send(JobEvent::Pending(pending));
        }

        let interval = Duration::from_secs(s.watch_interval_secs.clamp(1, 3600));
        if !immediate_event {
            sleep_interruptible(interval, &stop, &wake);
        }
    }
}

fn sleep_interruptible(total: Duration, stop: &Arc<AtomicBool>, wake: &Arc<AtomicBool>) {
    let step = Duration::from_millis(150);
    let start = Instant::now();
    while start.elapsed() < total && !stop.load(Ordering::Relaxed) && !wake.load(Ordering::Relaxed)
    {
        std::thread::sleep(step.min(total.saturating_sub(start.elapsed())));
    }
}

/// Formate un résumé de job pour l'interface.
pub fn summary_message(summary: &JobSummary) -> String {
    summary_message_lang(summary, crate::i18n::Lang::Fr)
}

pub fn summary_message_lang(summary: &JobSummary, lang: crate::i18n::Lang) -> String {
    use crate::i18n::{format_bytes_lang, Lang};
    if let Some(fatal) = &summary.fatal {
        return fatal.clone();
    }
    let mode = summary.mode.unwrap_or(JobMode::Simulate);
    if summary.total == 0 {
        return match (mode, lang) {
            (JobMode::Simulate, Lang::Fr) => {
                "analyse terminée · aucun fichier à analyser".to_string()
            }
            (JobMode::Simulate, Lang::En) => "analysis finished · no file to analyze".to_string(),
            (JobMode::Sort, Lang::Fr) => "tri terminé · aucun fichier à trier".to_string(),
            (JobMode::Sort, Lang::En) => "sorting finished · no file to sort".to_string(),
        };
    }
    match (mode, lang) {
        (JobMode::Simulate, Lang::Fr) => format!(
            "analyse simulée · {} fichier(s) · {} déplacé(s) simulé(s) · {} doublon(s) · {} ignoré(s) · {} erreur(s)",
            summary.total, summary.simulated, summary.duplicates, summary.ignored, summary.errors
        ),
        (JobMode::Simulate, Lang::En) => format!(
            "simulated analysis · {} file(s) · {} simulated move(s) · {} duplicate(s) · {} ignored · {} error(s)",
            summary.total, summary.simulated, summary.duplicates, summary.ignored, summary.errors
        ),
        (JobMode::Sort, Lang::Fr) => format!(
            "tri terminé · {} déplacé(s) · {} libéré(s) · {} doublon(s) · {} ignoré(s) · {} erreur(s)",
            summary.moved,
            format_bytes_fr(summary.bytes_freed as f64),
            summary.duplicates,
            summary.ignored,
            summary.errors
        ),
        (JobMode::Sort, Lang::En) => format!(
            "sorting finished · {} moved · {} freed · {} duplicate(s) · {} ignored · {} error(s)",
            summary.moved,
            format_bytes_lang(lang, summary.bytes_freed as f64),
            summary.duplicates,
            summary.ignored,
            summary.errors
        ),
    }
}

/// Vérifie qu'un chemin de dossier est utilisable (utilité pour l'interface).
pub fn folder_is_accessible(path: &Path) -> bool {
    dir_exists(path) && fs::read_dir(api_path(path)).is_ok()
}

/// Petit utilitaire de recherche de mot-clé exposé pour les tests et l'interface.
pub fn text_contains_keyword(text: &str, keyword: &str) -> bool {
    let norm = normalize_text(text);
    let kw = normalize_text(keyword);
    keyword_in_text(&kw, &norm)
}
