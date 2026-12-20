//! Données de démonstration pour `--demo` et les captures d'écran.
//! Aucune opération réelle n'est effectuée : tout vit dans un historique SQLite en mémoire.

use crate::history::{History, NewEntry};
use crate::model::{FileKind, Method, Status};
use chrono::{Duration, Local};

struct DemoRow {
    minutes_ago: i64,
    file_name: String,
    dest_rel: String,
    method: Method,
    status: Status,
    explanation: String,
    kind: FileKind,
    size: u64,
}

pub fn seed_demo(history: &History) -> Result<(), String> {
    let now = Local::now();
    let root = "C:/Users/Teo/Downloads/ColdSort";
    let source_dir = "C:/Users/Teo/Downloads";
    let mut rows: Vec<DemoRow> = Vec::new();

    // Lignes récentes, réalistes et variées (méthodes et statuts différents).
    rows.push(DemoRow {
        minutes_ago: 2,
        file_name: "notes_reunion_v2.docx".into(),
        dest_rel: "Documents/Notes".into(),
        method: Method::Analysis,
        status: Status::Simulated,
        explanation: "simulation : type réel document (DOCX) · extension .docx correspondant au dossier « Documents » · sous-dossier « Notes » : thème « Notes » détecté (« notes », « compte rendu » ; score 4.5)".into(),
        kind: FileKind::Document,
        size: 48_200,
    });
    rows.push(DemoRow {
        minutes_ago: 6,
        file_name: "facture_edf_janvier_2026.pdf".into(),
        dest_rel: "Documents/Factures".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · sous-dossier « Factures » : thème « Factures » détecté (« facture », « edf », « électricité » ; score 5.0)".into(),
        kind: FileKind::Document,
        size: 184_320,
    });
    rows.push(DemoRow {
        minutes_ago: 11,
        file_name: "CV_Teo_Dupont.pdf".into(),
        dest_rel: "Documents/CV".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · sous-dossier « CV » : thème « CV » détecté (« cv », « expérience professionnelle », « compétences » ; score 6.0)".into(),
        kind: FileKind::Document,
        size: 96_512,
    });
    rows.push(DemoRow {
        minutes_ago: 17,
        file_name: "capture_ecran_2026-12-16.png".into(),
        dest_rel: "Images".into(),
        method: Method::Rule,
        status: Status::Moved,
        explanation: "règle « Images » : extension .png · type réel image (PNG)".into(),
        kind: FileKind::Image,
        size: 842_000,
    });
    rows.push(DemoRow {
        minutes_ago: 24,
        file_name: "contrat_location_appartement.pdf".into(),
        dest_rel: "Documents/Contrats".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · sous-dossier « Contrats » : thème « Contrats » détecté (« contrat », « bail », « locataire » ; score 6.5)".into(),
        kind: FileKind::Document,
        size: 312_400,
    });
    rows.push(DemoRow {
        minutes_ago: 33,
        file_name: "sauvegarde_projet_web.zip".into(),
        dest_rel: "Archives".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation:
            "type réel archive (ZIP) · extension .zip correspondant au dossier « Archives »".into(),
        kind: FileKind::Archive,
        size: 248_000_000,
    });
    rows.push(DemoRow {
        minutes_ago: 41,
        file_name: "document_scan_204.pdf".into(),
        dest_rel: "Documents".into(),
        method: Method::Ai,
        status: Status::Moved,
        explanation: "IA locale « qwen2.5:1.5b » : catégorie « Documents » (confiance 82 %) — document numérisé sans thème identifiable · type réel document (PDF)".into(),
        kind: FileKind::Document,
        size: 1_150_000,
    });
    rows.push(DemoRow {
        minutes_ago: 52,
        file_name: "cours_algo_chapitre3.pptx".into(),
        dest_rel: "Documents/Cours".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel document (PPTX) · extension .pptx correspondant au dossier « Documents » · sous-dossier « Cours » : thème « Cours » détecté (« cours », « chapitre », « exercices » ; score 5.5)".into(),
        kind: FileKind::Document,
        size: 8_400_000,
    });
    rows.push(DemoRow {
        minutes_ago: 63,
        file_name: "photo_vacances_2026.jpg".into(),
        dest_rel: "Images".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel image (JPEG) · extension .jpg correspondant au dossier « Images »"
            .into(),
        kind: FileKind::Image,
        size: 4_200_000,
    });
    rows.push(DemoRow {
        minutes_ago: 74,
        file_name: "morceau_soir.mp3".into(),
        dest_rel: "Audio".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel audio (MP3) · extension .mp3 correspondant au dossier « Audio »"
            .into(),
        kind: FileKind::Audio,
        size: 7_500_000,
    });
    rows.push(DemoRow {
        minutes_ago: 88,
        file_name: "setup_utilitaire.exe".into(),
        dest_rel: "Programmes".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel programme (exécutable PE) · extension .exe correspondant au dossier « Programmes »".into(),
        kind: FileKind::Executable,
        size: 62_000_000,
    });
    rows.push(DemoRow {
        minutes_ago: 96,
        file_name: "photo_vacances_2026 (copie).jpg".into(),
        dest_rel: "Images".into(),
        method: Method::Analysis,
        status: Status::Duplicate,
        explanation: "doublon de C:/Users/Teo/Downloads/ColdSort/Images/photo_vacances_2026.jpg (empreinte SHA-256 identique) — aucun déplacement, aucun fichier supprimé · type réel image (JPEG)".into(),
        kind: FileKind::Image,
        size: 4_200_000,
    });
    rows.push(DemoRow {
        minutes_ago: 108,
        file_name: "gros_fichier.iso".into(),
        dest_rel: "Archives".into(),
        method: Method::Analysis,
        status: Status::Error,
        explanation: "déplacement inter-disque impossible sans copie (aucune suppression automatique) : C:/Users/Teo/Downloads/gros_fichier.iso → D:/Sauvegardes/gros_fichier.iso · fichier laissé en place".into(),
        kind: FileKind::Archive,
        size: 3_400_000_000,
    });
    rows.push(DemoRow {
        minutes_ago: 125,
        file_name: "ancien_rapport.pdf".into(),
        dest_rel: "Documents/Administratif".into(),
        method: Method::Analysis,
        status: Status::Undone,
        explanation: "annulé : remis à son emplacement d'origine".into(),
        kind: FileKind::Document,
        size: 420_000,
    });
    rows.push(DemoRow {
        minutes_ago: 140,
        file_name: "recu_boulangerie.pdf".into(),
        dest_rel: "Documents/Reçus".into(),
        method: Method::Analysis,
        status: Status::Moved,
        explanation: "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · sous-dossier « Reçus » : thème « Reçus » détecté (« reçu », « ticket de caisse », « carte bancaire » ; score 5.0)".into(),
        kind: FileKind::Document,
        size: 88_000,
    });
    rows.push(DemoRow {
        minutes_ago: 152,
        file_name: "archive_corrompue.7z".into(),
        dest_rel: "Archives".into(),
        method: Method::Analysis,
        status: Status::Error,
        explanation: "déplacement impossible : accès refusé (fichier verrouillé par un autre programme) — fichier source conservé".into(),
        kind: FileKind::Archive,
        size: 12_400_000,
    });

    // Historique plus ancien pour donner de la profondeur aux compteurs et à la répartition.
    for i in 0..43u64 {
        let (name, dest_rel, kind, size, explanation) = match i % 6 {
            0 => (
                format!("document_archive_{i:02}.pdf"),
                if i % 12 == 0 { "Documents/Administratif" } else { "Documents/Factures" }.to_string(),
                FileKind::Document,
                180_000 + i * 13_000,
                "type réel document (PDF) · extension .pdf correspondant au dossier « Documents » · sous-dossier thématique détecté par analyse du contenu".to_string(),
            ),
            1 => (
                format!("photo_archive_{i:02}.jpg"),
                "Images".to_string(),
                FileKind::Image,
                2_400_000 + i * 90_000,
                "type réel image (JPEG) · extension .jpg correspondant au dossier « Images »".to_string(),
            ),
            2 => (
                format!("video_archive_{i:02}.mp4"),
                "Vidéos".to_string(),
                FileKind::Video,
                180_000_000 + i * 7_000_000,
                "type réel vidéo (MP4) · extension .mp4 correspondant au dossier « Vidéos »".to_string(),
            ),
            3 => (
                format!("audio_archive_{i:02}.mp3"),
                "Audio".to_string(),
                FileKind::Audio,
                5_200_000 + i * 110_000,
                "type réel audio (MP3) · extension .mp3 correspondant au dossier « Audio »".to_string(),
            ),
            4 => (
                format!("archive_archive_{i:02}.zip"),
                "Archives".to_string(),
                FileKind::Archive,
                42_000_000 + i * 1_300_000,
                "type réel archive (ZIP) · extension .zip correspondant au dossier « Archives »".to_string(),
            ),
            _ => (
                format!("programme_archive_{i:02}.exe"),
                "Programmes".to_string(),
                FileKind::Executable,
                24_000_000 + i * 400_000,
                "type réel programme (exécutable PE) · extension .exe correspondant au dossier « Programmes »".to_string(),
            ),
        };
        rows.push(DemoRow {
            minutes_ago: 180 + (i as i64) * 23,
            file_name: name,
            dest_rel,
            method: Method::Analysis,
            status: Status::Moved,
            explanation,
            kind,
            size,
        });
    }

    for row in rows {
        let ts = (now - Duration::minutes(row.minutes_ago))
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();
        let dest_dir = format!("{root}/{}", row.dest_rel);
        let dest_path = if row.status == Status::Undone {
            format!("{source_dir}/{}", row.file_name)
        } else {
            format!("{dest_dir}/{}", row.file_name)
        };
        let entry = NewEntry {
            timestamp: ts,
            file_name: row.file_name.clone(),
            source_dir: source_dir.to_string(),
            dest_dir,
            source_path: format!("{source_dir}/{}", row.file_name),
            dest_path,
            method: row.method,
            status: row.status,
            explanation: row.explanation,
            real_kind: row.kind.as_db().to_string(),
            file_size: row.size,
            content_hash: if row.status == Status::Moved || row.status == Status::Duplicate {
                Some(format!("demo-{:016x}", stable_hash(&row.file_name)))
            } else {
                None
            },
        };
        history.insert(&entry)?;
    }
    Ok(())
}

fn stable_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
