use super::planning::compose_choice_explanation;
use super::*;
use crate::config::FolderKind;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TestEnv {
    dir: PathBuf,
    downloads: PathBuf,
    settings: Settings,
    history: History,
    log_path: PathBuf,
}

impl TestEnv {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "coldsort-engine-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let downloads = dir.join("Downloads");
        fs::create_dir_all(&downloads).unwrap();
        let mut settings = Settings::default_for(downloads.clone());
        settings.continuous_watch = false;
        let history = History::open_in_memory().unwrap();
        let log_path = dir.join("decisions.log");
        Self {
            dir,
            downloads,
            settings,
            history,
            log_path,
        }
    }

    fn ctx<'a>(&'a self) -> EngineCtx<'a> {
        EngineCtx {
            settings: &self.settings,
            history: &self.history,
            log_path: &self.log_path,
        }
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn minimal_pdf(text: &str) -> Vec<u8> {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)");
    let content = format!("BT /F1 18 Tf 72 720 Td ({escaped}) Tj ET");
    let objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
            format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content),
        ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, obj).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        pdf.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref
        )
        .as_bytes(),
    );
    pdf
}

const JPEG: &[u8] = &[
    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x02, 0x03,
];

#[test]
fn simulation_par_defaut_ne_touche_a_rien() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(env.downloads.join("photo.docx"), JPEG).unwrap();
    fs::write(
        env.downloads.join("mystere.bin"),
        [0u8, 1, 2, 3, 0, 4, 5, 6],
    )
    .unwrap();

    let mut events = Vec::new();
    let summary = run_job(&env.ctx(), JobMode::Simulate, &no_stop(), &mut |ev| {
        events.push(ev)
    });
    assert_eq!(summary.mode, Some(JobMode::Simulate));
    assert_eq!(summary.total, 3);
    assert_eq!(summary.simulated, 3);
    assert_eq!(summary.moved, 0);
    assert_eq!(summary.errors, 0);
    assert_eq!(summary.bytes_freed, 0);
    assert_eq!(summary.pending_after, 3);
    assert!(env.downloads.join("facture_edf.pdf").exists());
    assert!(env.downloads.join("photo.docx").exists());
    assert!(
        !env.downloads.join("ColdSort").exists(),
        "la simulation ne doit créer aucun dossier"
    );

    let all = env.history.all().unwrap();
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|e| e.status == Status::Simulated));
    let facture = all
        .iter()
        .find(|e| e.file_name == "facture_edf.pdf")
        .unwrap();
    assert!(
        facture
            .dest_path
            .replace('\\', "/")
            .ends_with("ColdSort/Documents/Factures/facture_edf.pdf"),
        "{}",
        facture.dest_path
    );
    assert!(facture.explanation.contains("Factures"));
    assert_eq!(facture.method, Method::Analysis);

    let photo = all.iter().find(|e| e.file_name == "photo.docx").unwrap();
    assert!(
        photo
            .dest_path
            .replace('\\', "/")
            .ends_with("ColdSort/Images/photo.docx"),
        "{}",
        photo.dest_path
    );
    assert!(
        photo
            .explanation
            .contains("extension .docx mais contenu réel image (JPEG)"),
        "{}",
        photo.explanation
    );
    assert_eq!(photo.real_kind, "image");

    let mystere = all.iter().find(|e| e.file_name == "mystere.bin").unwrap();
    assert!(
        mystere
            .dest_path
            .replace('\\', "/")
            .ends_with("ColdSort/Divers/mystere.bin"),
        "{}",
        mystere.dest_path
    );

    assert!(events.iter().any(|e| matches!(e, JobEvent::JobFinished(_))));
    assert!(env.log_path.exists());
    let log = fs::read_to_string(&env.log_path).unwrap();
    assert!(log.contains("facture_edf.pdf"));
    assert!(log.contains("méthode=analyse"));
}

fn execute_selected(
    env: &TestEnv,
    plan: &FrozenPlan,
    selected: &[PathBuf],
) -> (ExecutionReport, Vec<JobEvent>) {
    let stop: StopToken = Arc::new(AtomicBool::new(false));
    let mut events = Vec::new();
    let report = execute_plan(&env.ctx(), plan, selected, &stop, &mut |ev| events.push(ev));
    (report, events)
}

/// Jeton d'arrêt jamais activé, pour les passes qui vont au bout.
fn no_stop() -> StopToken {
    Arc::new(AtomicBool::new(false))
}

#[test]
fn plan_simulation_execution_deplace_la_selection() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(env.downloads.join("photo.docx"), JPEG).unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let selected: Vec<PathBuf> = plan.moves.iter().map(|m| m.source.clone()).collect();
    assert_eq!(selected.len(), 2);

    let (report, _events) = execute_selected(&env, &plan, &selected);
    assert!(report.fatal.is_none());
    assert_eq!(report.moved_ids.len(), 2);
    assert!(report.ignored.is_empty(), "{:?}", report.ignored);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.bytes_freed > 0);
    assert_eq!(
        env.history
            .all()
            .unwrap()
            .iter()
            .filter(|e| e.status == Status::Moved)
            .count(),
        2
    );
    assert!(env
        .downloads
        .join("ColdSort/Documents/Factures/facture_edf.pdf")
        .exists());
    assert!(env.downloads.join("ColdSort/Images/photo.docx").exists());
    assert!(!env.downloads.join("facture_edf.pdf").exists());
}

#[test]
fn execute_plan_moves_only_selected_at_exact_destination() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(env.downloads.join("photo.docx"), JPEG).unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let facture = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap();
    let selected = vec![facture.source.clone()];
    let (report, events) = execute_selected(&env, &plan, &selected);
    assert!(report.fatal.is_none());
    assert_eq!(report.moved_ids.len(), 1);
    assert!(report.ignored.is_empty(), "{:?}", report.ignored);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(
        facture.destination.exists(),
        "destination exacte du plan : {}",
        facture.destination.display()
    );
    assert!(
        env.downloads.join("photo.docx").exists(),
        "non sélectionné : reste en place"
    );
    assert!(!env.downloads.join("ColdSort/Images/photo.docx").exists());
    assert!(!env.downloads.join("facture_edf.pdf").exists());

    let decision_count = events
        .iter()
        .filter(|e| matches!(e, JobEvent::Decision(_)))
        .count();
    assert_eq!(
        decision_count, 1,
        "une seule décision émise, pour le fichier coché"
    );
    let all = env.history.all().unwrap();
    let moved: Vec<_> = all.iter().filter(|e| e.status == Status::Moved).collect();
    assert_eq!(moved.len(), 1);
    assert_eq!(PathBuf::from(&moved[0].dest_path), facture.destination);
    assert_eq!(
        moved[0].explanation,
        super::plan::compose_explanation(facture),
        "l'explication journalisée est celle du plan (compose_explanation)"
    );
}

#[test]
fn execute_plan_skips_file_changed_since_plan() {
    let env = TestEnv::new();
    let path = env.downloads.join("facture_edf.pdf");
    fs::write(
        &path,
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap()
        .clone();

    // Réécriture après le plan : taille différente → empreinte changée.
    fs::write(
        &path,
        minimal_pdf(
            "Facture EDF electricite montant TTC 128,40 EUR — contenu rallongé après le plan",
        ),
    )
    .unwrap();

    let (report, events) = execute_selected(&env, &plan, &[m.source.clone()]);
    assert_eq!(report.moved_ids.len(), 0);
    assert_eq!(report.ignored.len(), 1, "{:?}", report.errors);
    assert!(
        report.ignored[0].reason.contains("modifié"),
        "{}",
        report.ignored[0].reason
    );
    assert!(path.exists(), "le fichier modifié reste en place");
    assert!(!m.destination.exists());
    assert!(events.iter().all(|e| !matches!(e, JobEvent::Decision(_))));
}

#[test]
fn execute_plan_skips_file_deleted_since_plan() {
    let env = TestEnv::new();
    let path = env.downloads.join("facture_edf.pdf");
    fs::write(
        &path,
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap()
        .clone();
    fs::remove_file(&path).unwrap();

    let (report, _events) = execute_selected(&env, &plan, &[m.source.clone()]);
    assert_eq!(report.moved_ids.len(), 0);
    assert_eq!(report.ignored.len(), 1, "{:?}", report.errors);
    assert!(
        report.ignored[0].reason.contains("disparu"),
        "{}",
        report.ignored[0].reason
    );
    assert!(!m.destination.exists());
}

#[test]
fn execute_plan_skips_name_conflict_appeared() {
    let env = TestEnv::new();
    let path = env.downloads.join("facture_edf.pdf");
    fs::write(
        &path,
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap()
        .clone();

    // Le fichier à la destination exacte apparaît après le plan.
    let dest_dir = m.destination.parent().unwrap().to_path_buf();
    fs::create_dir_all(&dest_dir).unwrap();
    fs::write(&m.destination, b"contenu concurrent").unwrap();

    let (report, events) = execute_selected(&env, &plan, &[m.source.clone()]);
    assert_eq!(report.moved_ids.len(), 0);
    assert_eq!(report.ignored.len(), 1, "{:?}", report.errors);
    assert!(
        report.ignored[0].reason.contains("conflit de nom"),
        "{}",
        report.ignored[0].reason
    );
    assert_eq!(
        fs::read(&m.destination).unwrap(),
        b"contenu concurrent",
        "aucun écrasement"
    );
    assert!(path.exists(), "la source reste en place");
    let names: Vec<String> = fs::read_dir(&dest_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        names.iter().all(|n| !n.contains('(')),
        "aucun nom inventé : {names:?}"
    );
    assert!(events.iter().all(|e| !matches!(e, JobEvent::Decision(_))));
}

#[test]
fn execute_plan_skips_duplicate_appeared_in_destination() {
    let env = TestEnv::new();
    let pdf = minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR");
    fs::write(env.downloads.join("facture_edf.pdf"), &pdf).unwrap();
    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap()
        .clone();

    // Un contenu identique arrive à la destination après le plan.
    let dest_dir = m.destination.parent().unwrap().to_path_buf();
    fs::create_dir_all(&dest_dir).unwrap();
    fs::write(dest_dir.join("copie_arrivee.pdf"), &pdf).unwrap();

    let (report, events) = execute_selected(&env, &plan, &[m.source.clone()]);
    assert_eq!(report.moved_ids.len(), 0);
    assert_eq!(report.ignored.len(), 1, "{:?}", report.errors);
    assert!(
        report.ignored[0].reason.contains("doublon apparu"),
        "{}",
        report.ignored[0].reason
    );
    assert!(env.downloads.join("facture_edf.pdf").exists());
    assert!(!m.destination.exists());
    assert!(events.iter().all(|e| !matches!(e, JobEvent::Decision(_))));
}

#[test]
fn execute_plan_refuses_plan_from_other_watched_folder() {
    let mut env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    let plan = build_plan(&env.ctx(), &mut |_| {});
    let selected: Vec<PathBuf> = plan.moves.iter().map(|m| m.source.clone()).collect();
    assert_eq!(selected.len(), 1);

    let other = env.dir.join("AutreSurveille");
    fs::create_dir_all(&other).unwrap();
    env.settings.watched_folder = other;

    let (report, events) = execute_selected(&env, &plan, &selected);
    assert!(
        report
            .fatal
            .as_deref()
            .unwrap_or("")
            .contains("autre dossier surveillé"),
        "{:?}",
        report.fatal
    );
    assert!(report.moved_ids.is_empty());
    assert!(events.iter().all(|e| !matches!(e, JobEvent::Decision(_))));
    assert!(
        env.downloads.join("facture_edf.pdf").exists(),
        "rien n'est déplacé"
    );
    assert!(!env.downloads.join("ColdSort").exists());
}

#[test]
fn execute_plan_stop_pre_set_moves_nothing() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(
        env.downloads.join("facture_orange.pdf"),
        minimal_pdf("Facture orange electricite montant TTC 90,00 EUR"),
    )
    .unwrap();
    fs::write(env.downloads.join("photo.docx"), JPEG).unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let selected: Vec<PathBuf> = plan.moves.iter().map(|m| m.source.clone()).collect();
    assert_eq!(selected.len(), 3, "{:?}", plan.moves);

    // Jeton déjà arrêté avant l'appel : rien ne bouge, rien n'est journalisé.
    let stop: StopToken = Arc::new(AtomicBool::new(true));
    let mut events = Vec::new();
    let report = execute_plan(&env.ctx(), &plan, &selected, &stop, &mut |ev| {
        events.push(ev)
    });

    assert!(report.stopped);
    assert!(report.moved_ids.is_empty());
    assert_eq!(report.not_processed.len(), 3);
    assert!(
        events.iter().all(|e| !matches!(e, JobEvent::Decision(_))),
        "aucune décision émise pour un fichier non traité"
    );
    assert!(env.downloads.join("facture_edf.pdf").exists());
    assert!(env.downloads.join("facture_orange.pdf").exists());
    assert!(env.downloads.join("photo.docx").exists());
    assert!(!env.downloads.join("ColdSort").exists());
}

#[test]
fn execute_plan_stop_after_first_file_leaves_rest_untouched() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(
        env.downloads.join("facture_orange.pdf"),
        minimal_pdf("Facture orange electricite montant TTC 90,00 EUR"),
    )
    .unwrap();
    fs::write(env.downloads.join("photo.docx"), JPEG).unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let selected: Vec<PathBuf> = plan.moves.iter().map(|m| m.source.clone()).collect();
    assert_eq!(selected.len(), 3, "{:?}", plan.moves);

    // Le récepteur d'événements demande l'arrêt dès la première progression
    // (done >= 1) : le premier fichier peut partir, les suivants restent
    // intacts et non journalisés.
    let stop: StopToken = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let mut events = Vec::new();
    let report = execute_plan(&env.ctx(), &plan, &selected, &stop, &mut |ev| {
        if let JobEvent::Progress { done, .. } = &ev {
            if *done >= 1 {
                flag.store(true, Ordering::Relaxed);
            }
        }
        events.push(ev);
    });

    assert!(report.stopped);
    assert_eq!(report.moved_ids.len(), 1);
    assert_eq!(report.not_processed.len(), 2);
    let all = env.history.all().unwrap();
    let moved: Vec<_> = all.iter().filter(|e| e.status == Status::Moved).collect();
    assert_eq!(
        moved.len(),
        1,
        "un seul déplacement journalisé pour un seul fichier traité"
    );
    let remaining: Vec<&str> = ["facture_edf.pdf", "facture_orange.pdf", "photo.docx"]
        .iter()
        .copied()
        .filter(|n| env.downloads.join(n).exists())
        .collect();
    assert_eq!(
        remaining.len(),
        2,
        "deux fichiers restent en place : {remaining:?}"
    );
}

#[test]
fn undo_report_lists_failure_reason() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap()
        .clone();

    let (report, _events) = execute_selected(&env, &plan, &[m.source.clone()]);
    assert_eq!(report.moved_ids.len(), 1);
    let id = report.moved_ids[0];

    // La destination disparaît : l'annulation échoue et le dit, fichier par fichier.
    fs::remove_file(&m.destination).unwrap();
    let undo = undo_entries(&env.ctx(), &[id]);
    assert_eq!(undo.restored, 0);
    assert_eq!(undo.failed, 1);
    assert!(undo.successes.is_empty());
    assert_eq!(undo.failures.len(), 1);
    assert!(
        undo.failures[0].1.contains("absent"),
        "{}",
        undo.failures[0].1
    );
}

#[cfg(windows)]
#[test]
fn execute_plan_locked_source_moves_nothing() {
    use std::os::windows::fs::OpenOptionsExt;
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(
        env.downloads.join("facture_orange.pdf"),
        minimal_pdf("Facture orange electricite montant TTC 90,00 EUR"),
    )
    .unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap()
        .clone();
    let m_orange = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_orange.pdf"))
        .unwrap()
        .clone();

    // Handle ouvert en lecture seule partagée : le contrôle de verrou (ouverture
    // read+write) échoue → le fichier est ignoré, l'autre part normalement.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(1) // FILE_SHARE_READ uniquement
        .open(&m.source)
        .unwrap();

    let (report, events) = execute_selected(&env, &plan, &[m.source, m_orange.source.clone()]);
    assert_eq!(report.ignored.len(), 1, "{:?}", report.errors);
    assert!(
        report.ignored[0].reason.contains("verrouillé"),
        "{}",
        report.ignored[0].reason
    );
    assert_eq!(report.moved_ids.len(), 1);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, JobEvent::Decision(_)))
            .count(),
        1
    );
    assert!(
        env.downloads.join("facture_edf.pdf").exists(),
        "le fichier verrouillé reste en place"
    );
    assert!(!m.destination.exists());
    assert!(m_orange.destination.exists());
}

#[cfg(windows)]
#[test]
fn execute_plan_move_failure_goes_to_errors() {
    use std::os::windows::fs::OpenOptionsExt;
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(
        env.downloads.join("facture_orange.pdf"),
        minimal_pdf("Facture orange electricite montant TTC 90,00 EUR"),
    )
    .unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap()
        .clone();
    let m_orange = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_orange.pdf"))
        .unwrap()
        .clone();

    // Ouverture en lecture+écriture SANS partage de suppression : le contrôle de
    // verrou passe, mais le renommage (qui demande l'accès en suppression)
    // échoue → l'échec part dans `errors`, sans décision, source intacte.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(3) // FILE_SHARE_READ | FILE_SHARE_WRITE, pas DELETE
        .open(&m.source)
        .unwrap();

    let (report, events) = execute_selected(&env, &plan, &[m.source, m_orange.source.clone()]);
    assert_eq!(report.errors.len(), 1, "{:?}", report.ignored);
    assert!(
        report.errors[0].reason.contains("au moment du déplacement"),
        "{}",
        report.errors[0].reason
    );
    assert_eq!(report.moved_ids.len(), 1);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, JobEvent::Decision(_)))
            .count(),
        1
    );
    assert!(
        env.downloads.join("facture_edf.pdf").exists(),
        "le fichier en échec reste en place"
    );
    assert!(!m.destination.exists());
    assert!(m_orange.destination.exists());
}

#[test]
fn undo_never_attempts_ghost_entry_id_zero() {
    let env = TestEnv::new();
    let before = env.history.all().unwrap().len();

    // Entrée fantôme (id 0, « déplacé mais non journalisé ») : jamais tentée,
    // refusée explicitement, sans toucher l'historique.
    let undo = undo_entries(&env.ctx(), &[0]);
    assert_eq!(undo.restored, 0);
    assert_eq!(undo.failed, 1);
    assert_eq!(undo.failures.len(), 1);
    assert!(
        undo.failures[0].1.contains("non journalisé"),
        "{}",
        undo.failures[0].1
    );
    assert_eq!(env.history.all().unwrap().len(), before);
}

#[test]
fn run_job_stop_between_files_counts_remaining_ignored() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(
        env.downloads.join("facture_orange.pdf"),
        minimal_pdf("Facture orange electricite montant TTC 90,00 EUR"),
    )
    .unwrap();

    // Jeton déjà arrêté : la passe réelle ne touche rien, les restants sont
    // décomptés ignorés sans entrée d'historique ni décision.
    let stop: StopToken = Arc::new(AtomicBool::new(true));
    let mut events = Vec::new();
    let summary = run_job(&env.ctx(), JobMode::Sort, &stop, &mut |ev| events.push(ev));

    assert!(summary.stopped);
    assert_eq!(summary.total, 2);
    assert_eq!(summary.moved, 0);
    assert_eq!(summary.ignored, 2);
    assert!(
        events.iter().all(|e| !matches!(e, JobEvent::Decision(_))),
        "aucune décision pour un fichier non traité"
    );
    assert!(env.downloads.join("facture_edf.pdf").exists());
    assert!(env.downloads.join("facture_orange.pdf").exists());
    let all = env.history.all().unwrap();
    assert!(
        all.iter().all(|e| e.status != Status::Moved),
        "aucune entrée fabriquée pour un fichier non traité"
    );
}

#[cfg(windows)]
#[test]
fn api_path_normalise_les_barres_obliques_des_chemins_longs() {
    // Un chemin > 240 caractères écrit avec des « / » doit être préfixé \\?\ et
    // converti en « \ » : les API Windows n'interprètent pas les « / » sous ce préfixe.
    let mut long = String::from("C:/Users/Teo/Downloads/");
    while long.len() < 260 {
        long.push_str("dossier-de-test/");
    }
    long.push_str("facture_edf.pdf");
    assert!(long.len() >= 240, "{}", long.len());

    let got = api_path(std::path::Path::new(&long))
        .to_string_lossy()
        .to_string();
    assert!(
        got.starts_with(r"\\?\C:\Users\Teo\Downloads\dossier-de-test\"),
        "{got}"
    );
    assert!(!got.contains('/'), "{got}");
    assert_eq!(got.trim_start_matches(r"\\?\"), long.replace('/', r"\"));

    // Chemin court : aucun préfixe ajouté, aucune conversion.
    let court = std::path::Path::new(r"C:\Users\Teo\facture.pdf");
    assert_eq!(api_path(court), court.to_path_buf());
}

#[test]
fn doublon_visuel_non_identique_detecte() {
    let env = TestEnv::new();
    let base = image::RgbImage::from_fn(24, 24, |x, y| {
        image::Rgb([(x * 8) as u8, (y * 8) as u8, 120])
    });
    let mut similar = base.clone();
    similar.put_pixel(0, 0, image::Rgb([250, 250, 250]));
    base.save(env.downloads.join("base.png")).unwrap();
    similar.save(env.downloads.join("proche.png")).unwrap();

    let summary = run_job(&env.ctx(), JobMode::Sort, &no_stop(), &mut |_| {});
    assert_eq!(summary.moved, 1);
    assert_eq!(summary.duplicates, 1);
    let all = env.history.all().unwrap();
    let dup = all.iter().find(|e| e.file_name == "proche.png").unwrap();
    assert_eq!(dup.status, Status::Duplicate);
    assert!(
        dup.explanation.contains("visuellement proche"),
        "{}",
        dup.explanation
    );
    assert!(env.downloads.join("ColdSort/Images/base.png").exists());
    assert!(
        env.downloads.join("proche.png").exists(),
        "un doublon visuel n'est jamais déplacé"
    );
}

#[test]
fn tri_reel_renomme_sans_ecraser_detecte_doublon_et_annule() {
    let env = TestEnv::new();
    let pdf = minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR");
    fs::write(env.downloads.join("facture_edf.pdf"), &pdf).unwrap();
    fs::write(env.downloads.join("zz_copie_facture.pdf"), &pdf).unwrap();
    fs::write(env.downloads.join("photo.docx"), JPEG).unwrap();
    fs::write(env.downloads.join("archive.zip"), b"PK\x03\x04donnees").unwrap();

    // Un fichier du même nom existe déjà à la destination : il ne doit jamais être écrasé.
    let factures_dir = env.downloads.join("ColdSort/Documents/Factures");
    fs::create_dir_all(&factures_dir).unwrap();
    fs::write(factures_dir.join("facture_edf.pdf"), b"ancien contenu").unwrap();

    let summary = run_job(&env.ctx(), JobMode::Sort, &no_stop(), &mut |_| {});
    assert_eq!(
        summary.moved, 3,
        "facture renommée + photo.docx=image + archive"
    );
    assert_eq!(summary.duplicates, 1, "copie_facture.pdf est un doublon");
    assert_eq!(summary.errors, 0);
    assert_eq!(
        summary.pending_after, 1,
        "seul le doublon reste dans Downloads"
    );
    assert_eq!(
        fs::read(factures_dir.join("facture_edf.pdf")).unwrap(),
        b"ancien contenu"
    );
    assert!(factures_dir.join("facture_edf (1).pdf").exists());
    assert!(env.downloads.join("ColdSort/Images/photo.docx").exists());
    assert!(env.downloads.join("ColdSort/Archives/archive.zip").exists());
    assert!(
        env.downloads.join("zz_copie_facture.pdf").exists(),
        "un doublon n'est jamais supprimé"
    );

    let all = env.history.all().unwrap();
    let facture = all
        .iter()
        .find(|e| e.file_name == "facture_edf.pdf")
        .unwrap();
    assert_eq!(facture.status, Status::Moved);
    assert!(facture.dest_path.ends_with("facture_edf (1).pdf"));
    assert!(facture.explanation.contains("renommé"));
    let doublon = all
        .iter()
        .find(|e| e.file_name == "zz_copie_facture.pdf")
        .unwrap();
    assert_eq!(doublon.status, Status::Duplicate);
    assert!(doublon.explanation.contains("doublon de"));
    let s = env.history.stats().unwrap();
    assert_eq!(s.moved, 3);
    assert!(s.freed_bytes > 0);

    // Annulation du fichier renommé : il revient à son emplacement d'origine.
    let report = undo_entries(&env.ctx(), &[facture.id]);
    assert_eq!(report.restored, 1);
    assert_eq!(report.failed, 0);
    assert_eq!(
        report.successes,
        vec![(facture.id, "facture_edf.pdf".to_string())]
    );
    assert!(env.downloads.join("facture_edf.pdf").exists());
    assert!(!factures_dir.join("facture_edf (1).pdf").exists());
    assert_eq!(
        env.history.get(facture.id).unwrap().unwrap().status,
        Status::Undone
    );
    assert_eq!(env.history.stats().unwrap().moved, 2);

    // Une deuxième annulation de la même entrée échoue proprement.
    let report2 = undo_entries(&env.ctx(), &[facture.id]);
    assert_eq!(report2.restored, 0);
    assert_eq!(report2.failed, 1);
}

#[test]
fn regle_explicite_prioritaire_sur_les_dossiers_par_defaut() {
    let mut env = TestEnv::new();
    let mut edf = TargetFolder::new(
        "Factures EDF",
        env.downloads.join("ColdSort/Documents/EDF"),
        FolderKind::Documents,
    );
    edf.keywords = vec!["edf".into(), "électricité".into()];
    env.settings.targets.push(edf);
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite"),
    )
    .unwrap();

    run_job(&env.ctx(), JobMode::Simulate, &no_stop(), &mut |_| {});
    let e = &env.history.all().unwrap()[0];
    assert_eq!(e.method, Method::Rule);
    assert!(
        e.dest_path
            .replace('\\', "/")
            .ends_with("ColdSort/Documents/EDF/facture_edf.pdf"),
        "{}",
        e.dest_path
    );
    assert!(e.explanation.contains("règle explicite « Factures EDF »"));
}

#[test]
fn repli_dossier_non_trie_et_document_sans_theme() {
    let mut env = TestEnv::new();
    env.settings.fallback_mode = FallbackMode::Unsorted;
    fs::write(
        env.downloads.join("mystere.bin"),
        [0u8, 1, 2, 0, 3, 4, 5, 0],
    )
    .unwrap();
    fs::write(
        env.downloads.join("scan_204.pdf"),
        minimal_pdf("Document numerise sans mots cles reconnaissables"),
    )
    .unwrap();
    let summary = run_job(&env.ctx(), JobMode::Simulate, &no_stop(), &mut |_| {});
    assert_eq!(summary.simulated, 2);
    let all = env.history.all().unwrap();
    for e in &all {
        let p = e.dest_path.replace('\\', "/");
        assert!(
            p.ends_with(&format!("ColdSort/Non trié/{}", e.file_name)),
            "{p}"
        );
    }
    let scan = all.iter().find(|e| e.file_name == "scan_204.pdf").unwrap();
    assert!(
        scan.explanation.contains("dossier non trié")
            && scan.explanation.contains("sans thème fiable"),
        "{}",
        scan.explanation
    );
}

#[test]
fn aucun_ecrasement_quand_renommage_desactive() {
    let mut env = TestEnv::new();
    env.settings.rename_conflicts = false;
    fs::write(
        env.downloads.join("photo.png"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 1, 2],
    )
    .unwrap();
    let images = env.downloads.join("ColdSort/Images");
    fs::create_dir_all(&images).unwrap();
    fs::write(images.join("photo.png"), b"original").unwrap();
    let summary = run_job(&env.ctx(), JobMode::Sort, &no_stop(), &mut |_| {});
    assert_eq!(summary.ignored, 1);
    assert_eq!(summary.moved, 0);
    assert!(env.downloads.join("photo.png").exists());
    assert_eq!(fs::read(images.join("photo.png")).unwrap(), b"original");
    let all = env.history.all().unwrap();
    assert_eq!(all[0].status, Status::Ignored);
    assert!(all[0].explanation.contains("aucun écrasement"));
}

#[test]
fn build_plan_resolves_final_destination_with_suffix() {
    let env = TestEnv::new();
    let path = env.downloads.join("facture_edf.pdf");
    let size = {
        let bytes = minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR");
        fs::write(&path, &bytes).unwrap();
        bytes.len() as u64
    };
    // Destination occupée à l'avance : suffixe « (1) » résolu à l'analyse.
    let factures_dir = env.downloads.join("ColdSort/Documents/Factures");
    fs::create_dir_all(&factures_dir).unwrap();
    fs::write(factures_dir.join("facture_edf.pdf"), b"ancien contenu").unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("facture_edf.pdf"))
        .unwrap();
    assert!(
        m.destination
            .to_string_lossy()
            .replace('\\', "/")
            .ends_with("ColdSort/Documents/Factures/facture_edf (1).pdf"),
        "{}",
        m.destination.display()
    );
    assert_eq!(m.fingerprint.0, size);
    assert!(m.fingerprint.1 > 0, "mtime dans l'empreinte");
}

#[test]
fn build_plan_includes_duplicate_left_in_place() {
    let env = TestEnv::new();
    let pdf = minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR");
    fs::write(env.downloads.join("deja_range.pdf"), &pdf).unwrap();
    let factures_dir = env.downloads.join("ColdSort/Documents/Factures");
    fs::create_dir_all(&factures_dir).unwrap();
    fs::write(factures_dir.join("deja_range.pdf"), &pdf).unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    assert!(plan
        .moves
        .iter()
        .all(|m| !m.source.ends_with("deja_range.pdf")));
    assert!(plan
        .left_in_place
        .iter()
        .any(|l| l.category == LeftCategory::Duplicate && l.source.ends_with("deja_range.pdf")));
}

#[test]
fn build_plan_fallback_marked_a_verifier() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("inconnu.pdf"),
        minimal_pdf("Document numerise sans aucun theme reconnaissable"),
    )
    .unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("inconnu.pdf"))
        .unwrap();
    assert!(m.a_verifier);
    assert!(
        m.destination
            .to_string_lossy()
            .replace('\\', "/")
            .ends_with("ColdSort/Documents/Divers/inconnu.pdf"),
        "{}",
        m.destination.display()
    );
}

#[test]
fn ambiguous_document_falls_back_in_divers_without_ai() {
    // PDF au texte vide/non décisif, réglages par défaut (aucune IA par construction).
    let env = TestEnv::new();
    fs::write(env.downloads.join("ambigu.pdf"), minimal_pdf("")).unwrap();

    let plan = build_plan(&env.ctx(), &mut |_| {});
    let m = plan
        .moves
        .iter()
        .find(|m| m.source.ends_with("ambigu.pdf"))
        .unwrap();
    assert!(m.a_verifier);
    assert!(
        m.destination
            .parent()
            .map(|p| p.ends_with("Divers"))
            .unwrap_or(false),
        "{}",
        m.destination.display()
    );
    // Jamais Method::Ai sur une décision neuve : le repli heuristique reste une analyse.
    assert_eq!(m.method, Method::Analysis);
    assert_ne!(m.method, Method::Ai);
}

#[test]
fn structured_decision_facture_has_reason_and_proof() {
    let env = TestEnv::new();
    let path = env.downloads.join("facture_edf.pdf");
    fs::write(
        &path,
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    let detected = detect_path(&path).unwrap();
    let text = extract_text(&path, &detected, DEFAULT_MAX_CHARS);
    let theme = classify_document("facture_edf.pdf", text.as_deref().unwrap_or(""));
    let size_bytes = fs::metadata(&path).unwrap().len();
    let choice = plan_choice(
        &env.settings,
        &path,
        &detected,
        "facture_edf.pdf",
        size_bytes,
        text.as_deref(),
        &theme,
    );
    assert!(
        choice.raison_fr.contains("Factures"),
        "raison: {}",
        choice.raison_fr
    );
    assert!(choice
        .preuves
        .iter()
        .any(|p| p.contains("EDF") || p.contains("facture") || p.contains("edf")));
    assert!(!choice.a_verifier);
    assert!(choice.explanation.contains("Factures")); // format historique préservé
}

#[test]
fn fichiers_temporaires_ignores_et_dossier_source_absent() {
    let mut env = TestEnv::new();
    fs::write(env.downloads.join("film.mp4.crdownload"), b"en cours").unwrap();
    fs::write(env.downloads.join("~$brouillon.docx"), b"verrou").unwrap();
    fs::write(
        env.downloads.join("photo.png"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
    )
    .unwrap();
    assert_eq!(list_candidates(&env.settings).len(), 1);
    assert_eq!(count_pending(&env.settings), 1);
    assert!(is_in_progress_name("archive.part"));
    assert!(is_in_progress_name(".cache"));
    assert!(!is_in_progress_name("facture.pdf"));

    env.settings.watched_folder = env.dir.join("Inexistant");
    let summary = run_job(&env.ctx(), JobMode::Sort, &no_stop(), &mut |_| {});
    assert!(summary.fatal.is_some());
}

#[test]
fn worker_et_evenements() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("photo.png"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1],
    )
    .unwrap();
    let db = env.dir.join("history.db");
    let (tx, rx) = mpsc::channel();
    worker_run_job(
        env.settings.clone(),
        db,
        env.log_path.clone(),
        JobMode::Simulate,
        Arc::new(Mutex::new(())),
        no_stop(),
        tx,
    );
    let events: Vec<JobEvent> = rx.try_iter().collect();
    assert!(events
        .iter()
        .any(|e| matches!(e, JobEvent::JobStarted { total: 1, .. })));
    assert!(events.iter().any(|e| matches!(
        e,
        JobEvent::Progress {
            done: 1,
            total: 1,
            ..
        }
    )));
    assert!(events
        .iter()
        .any(|e| matches!(e, JobEvent::Decision(e) if e.status == Status::Simulated)));
    assert!(events.iter().any(|e| matches!(e, JobEvent::Pending(1))));
    assert!(events
        .iter()
        .any(|e| matches!(e, JobEvent::JobFinished(s) if s.simulated == 1)));
}

fn detected_pdf() -> DetectedFile {
    DetectedFile {
        kind: FileKind::Document,
        mime: "application/pdf".into(),
        format: "pdf".into(),
        detail: "signature PDF (%PDF-)".into(),
        extension: "pdf".into(),
        extension_mismatch: None,
    }
}

fn theme_result(
    folder: Option<&'static str>,
    ambiguous: bool,
    reasons: &[&str],
    top_score: f32,
) -> ThemeResult {
    ThemeResult {
        theme: None,
        folder,
        confidence: 0.0,
        ambiguous,
        reasons: reasons.iter().map(|r| r.to_string()).collect(),
        top_score,
    }
}

#[test]
fn golden_explication_regle_explicite() {
    let mut env = TestEnv::new();
    let mut target = TargetFolder::new(
        "Factures EDF",
        env.downloads.join("ColdSort/Documents/EDF"),
        FolderKind::Documents,
    );
    target.keywords = vec!["edf".into(), "électricité".into()];
    env.settings.targets.push(target);

    let choice = plan_choice(
        &env.settings,
        Path::new("facture_edf.pdf"),
        &detected_pdf(),
        "facture_edf.pdf",
        128_000,
        None,
        &theme_result(Some("Factures"), false, &["« facture »", "« edf »"], 5.0),
    );
    assert_eq!(
        choice.dest_dir,
        env.downloads.join("ColdSort/Documents/EDF")
    );
    assert_eq!(choice.method, Method::Rule);
    assert_eq!(
        choice.raison_fr,
        "règle « Factures EDF » : mots-clés « edf », « électricité »"
    );
    assert_eq!(
        choice.preuves,
        vec![
            "règle explicite « Factures EDF » : mots-clés « edf », « électricité »".to_string(),
            "type réel document (PDF)".to_string(),
        ]
    );
    assert!(!choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "règle explicite « Factures EDF » : mots-clés « edf », « électricité » · type réel document (PDF)"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_regle_explicite_sous_dossier() {
    let mut env = TestEnv::new();
    let mut target = TargetFolder::new(
        "Factures EDF",
        env.downloads.join("ColdSort/Documents/EDF"),
        FolderKind::Documents,
    );
    target.keywords = vec!["edf".into()];
    target.subfolders = true;
    env.settings.targets.push(target);

    let choice = plan_choice(
        &env.settings,
        Path::new("facture_edf.pdf"),
        &detected_pdf(),
        "facture_edf.pdf",
        128_000,
        None,
        &theme_result(Some("Factures"), false, &["« facture »", "« edf »"], 5.0),
    );
    assert_eq!(
        choice.dest_dir,
        env.downloads
            .join("ColdSort/Documents/EDF")
            .join("Factures")
    );
    assert_eq!(choice.method, Method::Rule);
    assert_eq!(
        choice.raison_fr,
        "règle « Factures EDF » : mots-clés « edf »"
    );
    assert_eq!(
        choice.preuves,
        vec![
            "règle explicite « Factures EDF » : mots-clés « edf »".to_string(),
            "type réel document (PDF)".to_string(),
            "sous-dossier « Factures » (thème « Factures » détecté (« facture », « edf » ; score 5.0))"
                .to_string(),
        ]
    );
    assert!(!choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "règle explicite « Factures EDF » : mots-clés « edf » · type réel document (PDF) · sous-dossier « Factures » (thème « Factures » détecté (« facture », « edf » ; score 5.0))"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_theme_document() {
    let env = TestEnv::new();
    let choice = plan_choice(
        &env.settings,
        Path::new("facture_edf_janvier_2026.pdf"),
        &detected_pdf(),
        "facture_edf_janvier_2026.pdf",
        184_320,
        Some("Facture EDF électricité montant TTC"),
        &theme_result(
            Some("Factures"),
            false,
            &["« facture »", "« edf »", "« électricité »"],
            5.0,
        ),
    );
    assert_eq!(
        choice.dest_dir,
        env.downloads.join("ColdSort/Documents/Factures")
    );
    assert_eq!(choice.method, Method::Analysis);
    assert_eq!(choice.raison_fr, "le texte parle de Factures → Documents");
    assert_eq!(
        choice.preuves,
        vec![
            "type réel document (PDF)".to_string(),
            "extension .pdf correspondant au dossier « Documents »".to_string(),
            "sous-dossier « Factures » : thème « Factures » détecté (« facture », « edf », « électricité » ; score 5.0)"
                .to_string(),
        ]
    );
    assert!(!choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · sous-dossier « Factures » : thème « Factures » détecté (« facture », « edf », « électricité » ; score 5.0)"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_theme_ambigu_dossier_divers() {
    let env = TestEnv::new();
    let choice = plan_choice(
        &env.settings,
        Path::new("facture_contrat.pdf"),
        &detected_pdf(),
        "facture_contrat.pdf",
        90_000,
        None,
        &theme_result(None, true, &["« facture »", "proche de « Contrats »"], 3.0),
    );
    assert_eq!(
        choice.dest_dir,
        env.downloads.join("ColdSort/Documents/Divers")
    );
    assert_eq!(choice.method, Method::Analysis);
    assert_eq!(choice.raison_fr, "par nature document (PDF) → Documents");
    assert_eq!(
        choice.preuves,
        vec![
            "type réel document (PDF)".to_string(),
            "extension .pdf correspondant au dossier « Documents »".to_string(),
            "thème non identifié (« facture », proche de « Contrats ») → sous-dossier « Divers »"
                .to_string(),
        ]
    );
    assert!(choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · thème non identifié (« facture », proche de « Contrats ») → sous-dossier « Divers »"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_repli_divers() {
    let mut env = TestEnv::new();
    for target in env.settings.targets.iter_mut() {
        if target.kind == FolderKind::Documents {
            target.enabled = false;
        }
    }
    let choice = plan_choice(
        &env.settings,
        Path::new("inconnu.pdf"),
        &detected_pdf(),
        "inconnu.pdf",
        42_000,
        None,
        &theme_result(None, true, &[], 0.0),
    );
    assert_eq!(choice.dest_dir, env.downloads.join("ColdSort/Divers"));
    assert_eq!(choice.method, Method::Analysis);
    assert_eq!(choice.raison_fr, "par nature document (PDF) → Divers");
    assert_eq!(
        choice.preuves,
        vec![
            "type réel document (PDF)".to_string(),
            "document sans thème fiable (aucun mot-clé reconnu)".to_string(),
            "→ repli dans « Divers »".to_string(),
        ]
    );
    assert!(choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "type réel document (PDF) · document sans thème fiable (aucun mot-clé reconnu) → repli dans « Divers »"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_repli_non_trie() {
    let mut env = TestEnv::new();
    env.settings.fallback_mode = FallbackMode::Unsorted;
    let choice = plan_choice(
        &env.settings,
        Path::new("scan_204.pdf"),
        &detected_pdf(),
        "scan_204.pdf",
        42_000,
        None,
        &theme_result(None, true, &[], 0.0),
    );
    assert_eq!(choice.dest_dir, env.settings.unsorted_folder);
    assert_eq!(choice.method, Method::Analysis);
    assert_eq!(
        choice.raison_fr,
        "par nature document (PDF) → dossier non trié"
    );
    assert_eq!(
        choice.preuves,
        vec![
            "type réel document (PDF)".to_string(),
            "document sans thème fiable (aucun mot-clé reconnu)".to_string(),
            "→ repli dans le dossier non trié".to_string(),
        ]
    );
    assert!(choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "type réel document (PDF) · document sans thème fiable (aucun mot-clé reconnu) → repli dans le dossier non trié"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_document_simple_sans_sous_dossier() {
    let mut env = TestEnv::new();
    for target in env.settings.targets.iter_mut() {
        if target.kind == FolderKind::Documents {
            target.subfolders = false;
        }
    }
    let choice = plan_choice(
        &env.settings,
        Path::new("facture_edf.pdf"),
        &detected_pdf(),
        "facture_edf.pdf",
        128_000,
        Some("Facture EDF électricité"),
        &theme_result(Some("Factures"), false, &["« facture »", "« edf »"], 5.0),
    );
    assert_eq!(choice.dest_dir, env.downloads.join("ColdSort/Documents"));
    assert_eq!(choice.method, Method::Analysis);
    assert_eq!(choice.raison_fr, "par nature document (PDF) → Documents");
    assert_eq!(
        choice.preuves,
        vec![
            "type réel document (PDF)".to_string(),
            "extension .pdf correspondant au dossier « Documents »".to_string(),
        ]
    );
    assert!(!choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "type réel document (PDF) · extension .pdf correspondant au dossier « Documents »"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_media_simple() {
    let env = TestEnv::new();
    let detected = DetectedFile {
        kind: FileKind::Image,
        mime: "image/jpeg".into(),
        format: "jpeg".into(),
        detail: "signature JPEG (FF D8 FF)".into(),
        extension: "jpg".into(),
        extension_mismatch: None,
    };
    let choice = plan_choice(
        &env.settings,
        Path::new("photo_vacances_2026.jpg"),
        &detected,
        "photo_vacances_2026.jpg",
        4_200_000,
        None,
        &theme_result(None, false, &[], 0.0),
    );
    assert_eq!(choice.dest_dir, env.downloads.join("ColdSort/Images"));
    assert_eq!(choice.method, Method::Analysis);
    assert_eq!(choice.raison_fr, "par nature image (JPEG) → Images");
    assert_eq!(
        choice.preuves,
        vec![
            "type réel image (JPEG)".to_string(),
            "extension .jpg correspondant au dossier « Images »".to_string(),
        ]
    );
    assert!(!choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "type réel image (JPEG) · extension .jpg correspondant au dossier « Images »"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_explication_extension_trompeuse() {
    let env = TestEnv::new();
    let detected = DetectedFile {
        kind: FileKind::Image,
        mime: "image/jpeg".into(),
        format: "jpeg".into(),
        detail: "signature JPEG (FF D8 FF)".into(),
        extension: "docx".into(),
        extension_mismatch: Some("extension .docx mais contenu réel image (JPEG)".into()),
    };
    let choice = plan_choice(
        &env.settings,
        Path::new("photo.docx"),
        &detected,
        "photo.docx",
        4_200_000,
        None,
        &theme_result(None, false, &[], 0.0),
    );
    assert_eq!(choice.dest_dir, env.downloads.join("ColdSort/Images"));
    assert_eq!(choice.method, Method::Analysis);
    assert_eq!(choice.raison_fr, "par nature image (JPEG) → Images");
    assert_eq!(
        choice.preuves,
        vec![
            "type réel image (JPEG)".to_string(),
            "aucune correspondance d'extension fiable, orienté par nature réelle vers « Images » (extension .docx mais contenu réel image (JPEG))"
                .to_string(),
        ]
    );
    assert!(!choice.a_verifier);
    assert_eq!(
        choice.explanation,
        "type réel image (JPEG) · aucune correspondance d'extension fiable, orienté par nature réelle vers « Images » (extension .docx mais contenu réel image (JPEG))"
    );
    assert_eq!(choice.explanation, compose_choice_explanation(&choice));
}

#[test]
fn golden_compose_choice_explanation_litteraux_historiques() {
    let compose = |preuves: &[&str]| {
        let choice = PlanChoice {
            dest_dir: PathBuf::new(),
            method: Method::Analysis,
            raison_fr: String::new(),
            preuves: preuves.iter().map(|p| p.to_string()).collect(),
            a_verifier: false,
            explanation: String::new(),
        };
        compose_choice_explanation(&choice)
    };
    assert_eq!(
        compose(&[
            "type réel document (PDF)",
            "extension .pdf correspondant au dossier « Documents »",
            "sous-dossier « Factures » : thème « Factures » détecté (« facture », « edf », « électricité » ; score 5.0)",
        ]),
        "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · sous-dossier « Factures » : thème « Factures » détecté (« facture », « edf », « électricité » ; score 5.0)"
    );
    assert_eq!(
        compose(&[
            "IA locale « qwen2.5:1.5b » : catégorie « Documents » (confiance 82 %) — document numérisé sans thème identifiable",
            "type réel document (PDF)",
        ]),
        "IA locale « qwen2.5:1.5b » : catégorie « Documents » (confiance 82 %) — document numérisé sans thème identifiable · type réel document (PDF)"
    );
    assert_eq!(
        compose(&[
            "type réel document (PDF)",
            "document sans thème fiable (aucun mot-clé reconnu)",
            "→ repli dans « Divers »",
        ]),
        "type réel document (PDF) · document sans thème fiable (aucun mot-clé reconnu) → repli dans « Divers »"
    );
}
