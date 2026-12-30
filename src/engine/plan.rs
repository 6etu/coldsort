//! Plan gelé : mouvements au chemin final résolu et fichiers laissés en place.
//!
//! Une passe de simulation journalise exactement comme avant et construit ce
//! plan ; l'exécution (Task 3) le consommera tel quel, sans re-planification.

use super::*;

/// Un mouvement décidé à l'analyse, au chemin final résolu (suffixe inclus).
#[derive(Clone, Debug)]
pub struct PlannedMove {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub raison_fr: String,
    pub preuves: Vec<String>,
    pub method: Method,
    pub kind: FileKind,
    pub size_bytes: u64,
    pub fingerprint: Fingerprint,
    /// Empreinte de contenu seulement si elle a déjà été calculée.
    pub content_hash: Option<String>,
    pub a_verifier: bool,
    /// Entrée `simulé` journalisée à l'analyse.
    pub simulated_entry_id: i64,
}

/// Pourquoi un fichier reste en place dans un plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftCategory {
    Duplicate,
    Skipped,
    Error,
}

/// Un fichier laissé en place par le plan, avec sa raison en français.
#[derive(Clone, Debug)]
pub struct LeftInPlace {
    pub source: PathBuf,
    pub category: LeftCategory,
    pub raison_fr: String,
}

/// Jeton d'arrêt coopératif entre fichiers (partagé interface / surveillance).
pub type StopToken = Arc<AtomicBool>;

/// Fichier non traité lors de l'exécution du plan, avec sa raison en français.
#[derive(Clone, Debug)]
pub struct UnprocessedFile {
    pub source: PathBuf,
    pub reason: String,
}

/// Résultat d'exécution d'un plan gelé.
#[derive(Clone, Debug, Default)]
pub struct ExecutionReport {
    pub moved_ids: Vec<i64>,
    pub ignored: Vec<UnprocessedFile>,
    pub errors: Vec<UnprocessedFile>,
    pub not_processed: Vec<PathBuf>,
    pub stopped: bool,
    pub bytes_freed: u64,
    pub fatal: Option<String>,
}

/// Le plan approuvé : mouvements à exécuter tels quels, fichiers laissés en place.
#[derive(Clone, Debug)]
pub struct FrozenPlan {
    pub created_at: String,
    pub watched_folder: PathBuf,
    pub moves: Vec<PlannedMove>,
    pub left_in_place: Vec<LeftInPlace>,
}

/// Explication journalisée d'un mouvement du plan : même recomposition que
/// `PlanChoice.explanation` de la Task 1 (segments joints par « · », repli par une espace).
pub fn compose_explanation(m: &PlannedMove) -> String {
    let mut out = String::new();
    for (i, preuve) in m.preuves.iter().enumerate() {
        if i > 0 {
            out.push_str(if preuve.starts_with("→ ") {
                " "
            } else {
                " · "
            });
        }
        out.push_str(preuve);
    }
    out
}

/// Construit le plan gelé par une passe de simulation (journalisation inchangée).
/// Si le dossier surveillé est inaccessible, le résumé fatal est émis et le
/// plan retourné est vide.
pub fn build_plan(ctx: &EngineCtx<'_>, emit: &mut dyn FnMut(JobEvent)) -> FrozenPlan {
    let capture = Arc::new(std::sync::Mutex::new(PlanCapture::default()));
    let _ = collect_plan(ctx, emit, Some(&capture));
    finish_capture(ctx, &capture)
}

/// Passe complète de simulation sans plan (`run_job` en mode Simulate).
pub(super) fn run_simulation_pass(
    ctx: &EngineCtx<'_>,
    emit: &mut dyn FnMut(JobEvent),
) -> JobSummary {
    collect_plan(ctx, emit, None)
}

/// Capture partagée entre `process_file` (producteur) et la construction du plan.
#[derive(Default)]
pub(super) struct PlanCapture {
    pub moves: Vec<PlannedMove>,
    pub left_in_place: Vec<LeftInPlace>,
}

pub(super) fn finish_capture(ctx: &EngineCtx<'_>, capture: &Arc<Mutex<PlanCapture>>) -> FrozenPlan {
    let (moves, left_in_place) = {
        let guard = capture.lock().unwrap_or_else(|e| e.into_inner());
        (guard.moves.clone(), guard.left_in_place.clone())
    };
    FrozenPlan {
        created_at: now_local_string(),
        watched_folder: ctx.settings.watched_folder.clone(),
        moves,
        left_in_place,
    }
}

/// Passe de collecte du plan. Retourne toujours le résumé de la passe, y
/// compris le résumé fatal si le dossier surveillé est inaccessible (émis ici).
pub(super) fn collect_plan(
    ctx: &EngineCtx<'_>,
    emit: &mut dyn FnMut(JobEvent),
    capture: Option<&Arc<Mutex<PlanCapture>>>,
) -> JobSummary {
    let mut summary = JobSummary {
        mode: Some(JobMode::Simulate),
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
        mode: JobMode::Simulate,
        total: summary.total,
    });

    let mut seen_hashes: HashMap<String, String> = HashMap::new();
    let total = candidates.len();
    for (i, path) in candidates.iter().enumerate() {
        let current = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        emit(JobEvent::Progress {
            done: i,
            total,
            current: current.clone(),
        });
        let outcome = process_file(ctx, path, JobMode::Simulate, &mut seen_hashes, capture);
        match outcome {
            FileOutcome::Decided(entry) => {
                count_entry(&mut summary, &entry);
                emit(JobEvent::Decision(entry));
            }
            FileOutcome::Locked { explanation } => {
                let entry = record_ignored(ctx, path, &current, &explanation);
                count_entry(&mut summary, &entry);
                if let Some(cap) = capture {
                    let mut guard = cap.lock().unwrap_or_else(|e| e.into_inner());
                    guard.left_in_place.push(LeftInPlace {
                        source: path.clone(),
                        category: LeftCategory::Skipped,
                        raison_fr: explanation.clone(),
                    });
                }
                emit(JobEvent::Decision(entry));
            }
            FileOutcome::Gone => {
                summary.ignored += 1;
                if let Some(cap) = capture {
                    let mut guard = cap.lock().unwrap_or_else(|e| e.into_inner());
                    guard.left_in_place.push(LeftInPlace {
                        source: path.clone(),
                        category: LeftCategory::Skipped,
                        raison_fr: lang
                            .tr(
                                "fichier disparu pendant l'analyse",
                                "file disappeared during the analysis",
                            )
                            .to_string(),
                    });
                }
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
