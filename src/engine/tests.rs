use super::*;
use crate::config::{AiSettings, FolderKind};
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

    fn ctx<'a>(&'a self, ai: Option<&'a OllamaClient>) -> EngineCtx<'a> {
        EngineCtx {
            settings: &self.settings,
            history: &self.history,
            log_path: &self.log_path,
            ai,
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
    let summary = run_job(&env.ctx(None), JobMode::Simulate, &mut |ev| events.push(ev));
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

#[test]
fn plan_simulation_execution_deplace_la_selection() {
    let env = TestEnv::new();
    fs::write(
        env.downloads.join("facture_edf.pdf"),
        minimal_pdf("Facture EDF electricite montant TTC 128,40 EUR"),
    )
    .unwrap();
    fs::write(env.downloads.join("photo.docx"), JPEG).unwrap();

    let summary = run_job(&env.ctx(None), JobMode::Simulate, &mut |_| {});
    assert_eq!(summary.simulated, 2);
    let plan: Vec<PathBuf> = env
        .history
        .all()
        .unwrap()
        .into_iter()
        .filter(|e| e.status == Status::Simulated)
        .map(|e| PathBuf::from(e.source_path))
        .collect();
    assert_eq!(plan.len(), 2);

    let result = run_paths(&env.ctx(None), &plan, &mut |_| {});
    assert_eq!(result.moved, 2);
    assert_eq!(result.duplicates, 0);
    assert_eq!(result.errors, 0);
    assert!(
        env.history
            .all()
            .unwrap()
            .iter()
            .filter(|e| e.status == Status::Moved)
            .count()
            == 2
    );
    assert!(env
        .downloads
        .join("ColdSort/Documents/Factures/facture_edf.pdf")
        .exists());
    assert!(env.downloads.join("ColdSort/Images/photo.docx").exists());
    assert!(!env.downloads.join("facture_edf.pdf").exists());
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

    let summary = run_job(&env.ctx(None), JobMode::Sort, &mut |_| {});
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

    let summary = run_job(&env.ctx(None), JobMode::Sort, &mut |_| {});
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
    let report = undo_entries(&env.ctx(None), &[facture.id]);
    assert_eq!(report.restored, 1);
    assert_eq!(report.failed, 0);
    assert!(env.downloads.join("facture_edf.pdf").exists());
    assert!(!factures_dir.join("facture_edf (1).pdf").exists());
    assert_eq!(
        env.history.get(facture.id).unwrap().unwrap().status,
        Status::Undone
    );
    assert_eq!(env.history.stats().unwrap().moved, 2);

    // Une deuxième annulation de la même entrée échoue proprement.
    let report2 = undo_entries(&env.ctx(None), &[facture.id]);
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

    run_job(&env.ctx(None), JobMode::Simulate, &mut |_| {});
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
    let summary = run_job(&env.ctx(None), JobMode::Simulate, &mut |_| {});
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
    let summary = run_job(&env.ctx(None), JobMode::Sort, &mut |_| {});
    assert_eq!(summary.ignored, 1);
    assert_eq!(summary.moved, 0);
    assert!(env.downloads.join("photo.png").exists());
    assert_eq!(fs::read(images.join("photo.png")).unwrap(), b"original");
    let all = env.history.all().unwrap();
    assert_eq!(all[0].status, Status::Ignored);
    assert!(all[0].explanation.contains("aucun écrasement"));
}

#[test]
fn ia_indisponible_retombe_sur_heuristique() {
    let mut env = TestEnv::new();
    env.settings.ai = AiSettings {
        enabled: true,
        endpoint: "http://127.0.0.1:1".into(),
        model: "qwen2.5:1.5b".into(),
        timeout_secs: 3,
    };
    fs::write(
        env.downloads.join("scan_204.pdf"),
        minimal_pdf("Document numerise sans mot cle"),
    )
    .unwrap();
    let ai = OllamaClient::new(&env.settings.ai).unwrap();
    let summary = {
        let ctx = env.ctx(Some(&ai));
        run_job(&ctx, JobMode::Simulate, &mut |_| {})
    };
    assert_eq!(summary.simulated, 1);
    let e = &env.history.all().unwrap()[0];
    assert_eq!(e.method, Method::Analysis);
    assert!(
        e.dest_path
            .replace('\\', "/")
            .ends_with("ColdSort/Documents/Divers/scan_204.pdf"),
        "{}",
        e.dest_path
    );
    assert!(
        e.explanation.contains("IA indisponible"),
        "{}",
        e.explanation
    );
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
    let summary = run_job(&env.ctx(None), JobMode::Sort, &mut |_| {});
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
