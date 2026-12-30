//! Historique SQLite des décisions, statistiques et export CSV.

use crate::model::{FileKind, Method, Stats, Status};
use chrono::{Duration, Local};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

fn hamming_distance(a: &str, b: &str) -> u32 {
    a.bytes()
        .zip(b.bytes())
        .map(|(x, y)| (x ^ y).count_ones())
        .sum()
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub timestamp: String,
    pub file_name: String,
    pub source_dir: String,
    pub dest_dir: String,
    pub source_path: String,
    pub dest_path: String,
    pub method: Method,
    pub status: Status,
    pub explanation: String,
    pub real_kind: String,
    pub file_size: u64,
    pub content_hash: Option<String>,
    pub undone: bool,
}

impl HistoryEntry {
    /// Vrai si l'entrée peut être annulée (déplacement réel, non annulé).
    /// La présence du fichier à la destination n'est pas testée ici :
    /// l'annulation la revérifie et échou proprement si le fichier a disparu.
    pub fn is_undoable(&self) -> bool {
        self.status == Status::Moved && !self.undone
    }
}

#[derive(Clone, Debug)]
pub struct NewEntry {
    pub timestamp: String,
    pub file_name: String,
    pub source_dir: String,
    pub dest_dir: String,
    pub source_path: String,
    pub dest_path: String,
    pub method: Method,
    pub status: Status,
    pub explanation: String,
    pub real_kind: String,
    pub file_size: u64,
    pub content_hash: Option<String>,
}

pub struct History {
    conn: Connection,
}

impl History {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("création du dossier d'historique : {e}"))?;
        }
        let conn =
            Connection::open(path).map_err(|e| format!("ouverture de l'historique : {e}"))?;
        let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let h = Self { conn };
        h.migrate()?;
        Ok(h)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("ouverture de l'historique mémoire : {e}"))?;
        let h = Self { conn };
        h.migrate()?;
        Ok(h)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS history (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp TEXT NOT NULL,
                    file_name TEXT NOT NULL,
                    source_dir TEXT NOT NULL,
                    dest_dir TEXT NOT NULL,
                    source_path TEXT NOT NULL,
                    dest_path TEXT NOT NULL,
                    method TEXT NOT NULL,
                    status TEXT NOT NULL,
                    explanation TEXT NOT NULL,
                    real_kind TEXT NOT NULL DEFAULT '',
                    file_size INTEGER NOT NULL DEFAULT 0,
                    content_hash TEXT,
                    undone INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_history_hash ON history(content_hash);
                CREATE INDEX IF NOT EXISTS idx_history_status ON history(status);
                CREATE TABLE IF NOT EXISTS image_phash (
                    history_id INTEGER PRIMARY KEY,
                    phash TEXT NOT NULL
                );",
            )
            .map_err(|e| format!("création du schéma d'historique : {e}"))
    }

    pub fn insert(&self, entry: &NewEntry) -> Result<HistoryEntry, String> {
        self.conn
            .execute(
                "INSERT INTO history (timestamp, file_name, source_dir, dest_dir, source_path, dest_path,
                    method, status, explanation, real_kind, file_size, content_hash, undone)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0)",
                params![
                    entry.timestamp,
                    entry.file_name,
                    entry.source_dir,
                    entry.dest_dir,
                    entry.source_path,
                    entry.dest_path,
                    entry.method.as_db(),
                    entry.status.as_db(),
                    entry.explanation,
                    entry.real_kind,
                    entry.file_size as i64,
                    entry.content_hash,
                ],
            )
            .map_err(|e| format!("écriture dans l'historique : {e}"))?;
        let id = self.conn.last_insert_rowid();
        self.get(id)?
            .ok_or_else(|| "entrée d'historique introuvable après insertion".to_string())
    }

    /// Stocke l'empreinte perceptive d'une image (pour les doublons visuels).
    pub fn store_phash(&self, history_id: i64, phash: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO image_phash (history_id, phash) VALUES (?1, ?2)",
                params![history_id, phash],
            )
            .map_err(|e| format!("écriture de l'empreinte perceptive : {e}"))?;
        Ok(())
    }

    /// Cherche un déplacement actif dont l'image est visuellement proche (distance ≤ max_distance).
    pub fn find_near_duplicate(
        &self,
        phash: &str,
        max_distance: u32,
    ) -> Result<Option<HistoryEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT h.id, p.phash FROM history h
                 JOIN image_phash p ON p.history_id = h.id
                 WHERE h.status = 'deplace' AND h.undone = 0",
            )
            .map_err(|e| format!("préparation des doublons visuels : {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| format!("lecture des doublons visuels : {e}"))?;
        for row in rows {
            let (id, other) =
                row.map_err(|e| format!("ligne de doublon visuel illisible : {e}"))?;
            if hamming_distance(&other, phash) <= max_distance {
                if let Ok(Some(entry)) = self.get(id) {
                    return Ok(Some(entry));
                }
            }
        }
        Ok(None)
    }

    pub fn get(&self, id: i64) -> Result<Option<HistoryEntry>, String> {
        self.conn
            .query_row(
                "SELECT id, timestamp, file_name, source_dir, dest_dir, source_path, dest_path,
                        method, status, explanation, real_kind, file_size, content_hash, undone
                 FROM history WHERE id = ?1",
                params![id],
                map_row,
            )
            .optional()
            .map_err(|e| format!("lecture de l'historique : {e}"))
    }

    pub fn all(&self) -> Result<Vec<HistoryEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, timestamp, file_name, source_dir, dest_dir, source_path, dest_path,
                        method, status, explanation, real_kind, file_size, content_hash, undone
                 FROM history ORDER BY timestamp DESC, id DESC",
            )
            .map_err(|e| format!("préparation de la lecture de l'historique : {e}"))?;
        let rows = stmt
            .query_map([], map_row)
            .map_err(|e| format!("lecture de l'historique : {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("ligne d'historique illisible : {e}"))?);
        }
        Ok(out)
    }

    pub fn recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, String> {
        let mut all = self.all()?;
        all.truncate(limit);
        Ok(all)
    }

    /// Statistiques : analysés (toutes décisions), déplacés actifs, erreurs, octets libérés.
    pub fn stats(&self) -> Result<Stats, String> {
        let (analyzed, moved, errors, freed) = self
            .conn
            .query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(CASE WHEN status = 'deplace' THEN 1 ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN status = 'erreur' THEN 1 ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN status = 'deplace' THEN file_size ELSE 0 END), 0)
                 FROM history",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)? as u64,
                        row.get::<_, i64>(1)? as u64,
                        row.get::<_, i64>(2)? as u64,
                        row.get::<_, i64>(3)? as u64,
                    ))
                },
            )
            .map_err(|e| format!("calcul des statistiques : {e}"))?;
        Ok(Stats {
            analyzed,
            moved,
            pending: 0,
            errors,
            freed_bytes: freed,
        })
    }

    /// Marque une entrée comme annulée (le fichier a été remis à son emplacement d'origine).
    pub fn mark_undone(&self, id: i64) -> Result<bool, String> {
        let n = self
            .conn
            .execute(
                "UPDATE history SET status = 'annule', undone = 1 WHERE id = ?1 AND status = 'deplace'",
                params![id],
            )
            .map_err(|e| format!("mise à jour de l'historique : {e}"))?;
        Ok(n > 0)
    }

    /// Vide définitivement l'historique (décisions et empreintes perceptives).
    pub fn clear(&self) -> Result<usize, String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|e| format!("préparation de l'effacement : {e}"))?;
        let n = tx
            .execute("DELETE FROM history", [])
            .map_err(|e| format!("suppression des décisions : {e}"))?;
        tx.execute("DELETE FROM image_phash", [])
            .map_err(|e| format!("suppression des empreintes : {e}"))?;
        let _ = tx.execute("DELETE FROM sqlite_sequence WHERE name = 'history'", []);
        tx.commit()
            .map_err(|e| format!("finalisation de l'effacement : {e}"))?;
        Ok(n)
    }

    /// Dernier déplacement actif ayant la même empreinte (pour la détection de doublons).
    pub fn find_active_by_hash(&self, hash: &str) -> Result<Option<HistoryEntry>, String> {
        self.conn
            .query_row(
                "SELECT id, timestamp, file_name, source_dir, dest_dir, source_path, dest_path,
                        method, status, explanation, real_kind, file_size, content_hash, undone
                 FROM history WHERE content_hash = ?1 AND status = 'deplace' AND undone = 0
                 ORDER BY id DESC LIMIT 1",
                params![hash],
                map_row,
            )
            .optional()
            .map_err(|e| format!("recherche de doublon : {e}"))
    }

    /// Compteurs par jour pour les 7 derniers jours (zéro compris), du plus ancien au plus récent.
    pub fn daily_counts(&self, days: usize) -> Result<Vec<(String, u64)>, String> {
        let cutoff = (Local::now() - Duration::days(days as i64))
            .format("%Y-%m-%d")
            .to_string();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT substr(timestamp, 1, 10) AS d, COUNT(*) FROM history
                 WHERE timestamp >= ?1 GROUP BY d",
            )
            .map_err(|e| format!("préparation du compteur journalier : {e}"))?;
        let rows = stmt
            .query_map([cutoff], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| format!("lecture du compteur journalier : {e}"))?;
        let mut found: HashMap<String, u64> = HashMap::new();
        for row in rows {
            let (day, count) = row.map_err(|e| format!("ligne journalière illisible : {e}"))?;
            found.insert(day, count);
        }
        let mut out = Vec::with_capacity(days);
        for i in 0..days {
            let day = (Local::now() - Duration::days(i as i64))
                .format("%Y-%m-%d")
                .to_string();
            out.push((day.clone(), *found.get(&day).unwrap_or(&0)));
        }
        out.reverse();
        Ok(out)
    }

    /// Somme des tailles par dossier de destination (pour la répartition du tableau de bord).
    pub fn counts_by_dest(&self) -> Result<Vec<(String, u64)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT dest_dir, COUNT(*) FROM history
                 WHERE status IN ('deplace', 'simule') GROUP BY dest_dir ORDER BY COUNT(*) DESC",
            )
            .map_err(|e| format!("préparation de la répartition : {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| format!("lecture de la répartition : {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("ligne de répartition illisible : {e}"))?);
        }
        Ok(out)
    }
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
    let method_s: String = row.get(7)?;
    let status_s: String = row.get(8)?;
    Ok(HistoryEntry {
        id: row.get(0)?,
        timestamp: row.get(1)?,
        file_name: row.get(2)?,
        source_dir: row.get(3)?,
        dest_dir: row.get(4)?,
        source_path: row.get(5)?,
        dest_path: row.get(6)?,
        method: Method::from_db(&method_s),
        status: Status::from_db(&status_s),
        explanation: row.get(9)?,
        real_kind: row.get(10)?,
        file_size: row.get::<_, i64>(11)?.max(0) as u64,
        content_hash: row.get(12)?,
        undone: row.get::<_, i64>(13)? != 0,
    })
}

/// Exporte les entrées en CSV UTF-8 (BOM pour Excel), avec en-têtes français.
pub fn export_csv(entries: &[HistoryEntry], path: &Path) -> Result<(), String> {
    export_csv_lang(entries, path, crate::i18n::Lang::Fr)
}

/// Comme [`export_csv`], avec en-têtes et libellés dans la langue demandée.
pub fn export_csv_lang(
    entries: &[HistoryEntry],
    path: &Path,
    lang: crate::i18n::Lang,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("création du dossier d'export : {e}"))?;
    }
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::<u8>::new());
    let headers = match lang {
        crate::i18n::Lang::Fr => [
            "date",
            "nom_fichier",
            "dossier_source",
            "dossier_destination",
            "chemin_source",
            "chemin_destination",
            "methode",
            "statut",
            "explication",
            "type_reel",
            "taille_octets",
            "empreinte_sha256",
            "annule",
        ],
        crate::i18n::Lang::En => [
            "date",
            "file_name",
            "source_folder",
            "destination_folder",
            "source_path",
            "destination_path",
            "method",
            "status",
            "explanation",
            "real_type",
            "size_bytes",
            "sha256_fingerprint",
            "undone",
        ],
    };
    writer
        .write_record(headers)
        .map_err(|e| format!("écriture de l'en-tête CSV : {e}"))?;
    for e in entries {
        let kind = FileKind::from_db(&e.real_kind);
        let row = [
            e.timestamp.clone(),
            e.file_name.clone(),
            e.source_dir.clone(),
            e.dest_dir.clone(),
            e.source_path.clone(),
            e.dest_path.clone(),
            e.method.label(lang).to_string(),
            e.status.label(lang).to_string(),
            e.explanation.clone(),
            kind.label(lang).to_string(),
            e.file_size.to_string(),
            e.content_hash.clone().unwrap_or_default(),
            if lang == crate::i18n::Lang::En {
                if e.undone {
                    "yes".to_string()
                } else {
                    "no".to_string()
                }
            } else if e.undone {
                "oui".to_string()
            } else {
                "non".to_string()
            },
        ];
        writer
            .write_record(row)
            .map_err(|e| format!("écriture d'une ligne CSV : {e}"))?;
    }
    let data = writer
        .into_inner()
        .map_err(|e| format!("finalisation CSV : {e}"))?;
    let mut output = Vec::with_capacity(data.len() + 3);
    output.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    output.extend_from_slice(&data);
    fs::write(path, output).map_err(|e| format!("écriture du fichier CSV {} : {e}", path.display()))
}

/// Exporte les entrées en JSON lisible (pour un transfert ou un traitement externe).
pub fn export_json(entries: &[HistoryEntry], path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("création du dossier d'export : {e}"))?;
    }
    let json =
        serde_json::to_string_pretty(entries).map_err(|e| format!("sérialisation JSON : {e}"))?;
    fs::write(path, json).map_err(|e| format!("écriture du fichier JSON {} : {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str, status: Status, hash: Option<&str>, size: u64) -> NewEntry {
        NewEntry {
            timestamp: "2026-12-17 19:00:00".into(),
            file_name: name.into(),
            source_dir: "C:/Users/Teo/Downloads".into(),
            dest_dir: "C:/Users/Teo/Downloads/ColdSort/Documents/Factures".into(),
            source_path: format!("C:/Users/Teo/Downloads/{name}"),
            dest_path: format!("C:/Users/Teo/Downloads/ColdSort/Documents/Factures/{name}"),
            method: Method::Analysis,
            status,
            explanation: "facture détectée, montant 128,40 EUR".into(),
            real_kind: FileKind::Document.as_db().into(),
            file_size: size,
            content_hash: hash.map(String::from),
        }
    }

    #[test]
    fn historique_stats_et_doublons() {
        let h = History::open_in_memory().unwrap();
        let a = h
            .insert(&sample("facture.pdf", Status::Moved, Some("abc123"), 1000))
            .unwrap();
        h.insert(&sample("scan.pdf", Status::Simulated, Some("zzz"), 500))
            .unwrap();
        h.insert(&sample("casse.pdf", Status::Error, None, 700))
            .unwrap();
        h.insert(&sample("copie.pdf", Status::Moved, Some("abc123"), 1000))
            .unwrap();
        assert_eq!(h.all().unwrap().len(), 4);
        let s = h.stats().unwrap();
        assert_eq!(s.analyzed, 4);
        assert_eq!(s.moved, 2);
        assert_eq!(s.errors, 1);
        assert_eq!(s.freed_bytes, 2000);
        let dup = h.find_active_by_hash("abc123").unwrap().unwrap();
        assert_eq!(dup.id, 4); // le plus récent
        assert!(h.mark_undone(a.id).unwrap());
        assert_eq!(h.stats().unwrap().moved, 1);
        assert_eq!(h.get(a.id).unwrap().unwrap().status, Status::Undone);
        // L'entrée annulée n'est plus une référence de doublon.
        assert_eq!(h.find_active_by_hash("abc123").unwrap().unwrap().id, 4);
    }

    #[test]
    fn compteurs_journaliers_sur_sept_jours() {
        let h = History::open_in_memory().unwrap();
        let mut entry = sample("a.pdf", Status::Moved, Some("a"), 10);
        entry.timestamp = crate::model::now_local_string();
        h.insert(&entry).unwrap();
        let counts = h.daily_counts(7).unwrap();
        assert_eq!(counts.len(), 7);
        assert_eq!(counts.last().unwrap().1, 1);
    }

    #[test]
    fn efface_tout_l_historique_et_le_reutilise() {
        let h = History::open_in_memory().unwrap();
        h.insert(&sample("a.pdf", Status::Moved, Some("a"), 10))
            .unwrap();
        h.insert(&sample("b.pdf", Status::Simulated, None, 20))
            .unwrap();
        assert_eq!(h.clear().unwrap(), 2);
        assert!(h.all().unwrap().is_empty());
        assert_eq!(h.stats().unwrap().analyzed, 0);
        assert_eq!(
            h.daily_counts(7)
                .unwrap()
                .iter()
                .map(|(_, c)| *c)
                .sum::<u64>(),
            0
        );
        // L'historique reste utilisable après l'effacement.
        let e = h
            .insert(&sample("c.pdf", Status::Moved, Some("c"), 30))
            .unwrap();
        assert_eq!(h.all().unwrap().len(), 1);
        assert_eq!(e.file_name, "c.pdf");
    }

    #[test]
    fn export_csv_avec_bom_et_echappement() {
        let h = History::open_in_memory().unwrap();
        let e = h
            .insert(&sample(
                "facture, janvier.pdf",
                Status::Moved,
                Some("abc"),
                10,
            ))
            .unwrap();
        let dir = std::env::temp_dir().join(format!("coldsort-csv-{}", std::process::id()));
        let path = dir.join("export.csv");
        export_csv(&[e], &path).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
        let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
        assert!(text.contains("date,nom_fichier,dossier_source"));
        assert!(text.contains("\"facture, janvier.pdf\""));
        assert!(text.contains("analyse,déplacé"));
        assert!(text.contains("\"facture détectée, montant 128,40 EUR\""));
        let _ = fs::remove_dir_all(&dir);
    }
}
