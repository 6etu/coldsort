//! Analyse du contenu des documents : facture, contrat, CV, cours, reçu…
//! Heuristique locale, explicable et sans dépendance externe.

use crate::model::{keyword_in_text, normalize_text};

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeResult {
    /// Clé technique du thème (facture, contrat, cv…).
    pub theme: Option<&'static str>,
    /// Sous-dossier cible (Factures, Contrats, CV…) si le résultat est fiable.
    pub folder: Option<&'static str>,
    pub confidence: f32,
    pub ambiguous: bool,
    pub reasons: Vec<String>,
    pub top_score: f32,
}

impl ThemeResult {
    pub fn explanation(&self) -> String {
        self.explanation_lang(crate::i18n::Lang::Fr)
    }

    pub fn explanation_lang(&self, lang: crate::i18n::Lang) -> String {
        use crate::i18n::Lang;
        match (self.folder, self.ambiguous, lang) {
            (Some(folder), false, Lang::Fr) => format!(
                "thème « {folder} » détecté ({} ; score {:.1})",
                self.reasons.join(", "),
                self.top_score
            ),
            (Some(folder), false, Lang::En) => format!(
                "theme \"{folder}\" detected ({}; score {:.1})",
                self.reasons.join(", "),
                self.top_score
            ),
            _ => match lang {
                Lang::Fr => {
                    if self.reasons.is_empty() {
                        "aucun thème documentaire reconnu".to_string()
                    } else {
                        format!("thème ambigu ({})", self.reasons.join(", "))
                    }
                }
                Lang::En => {
                    if self.reasons.is_empty() {
                        "no document theme recognized".to_string()
                    } else {
                        format!("ambiguous theme ({})", self.reasons.join(", "))
                    }
                }
            },
        }
    }
}

struct ThemeDef {
    key: &'static str,
    folder: &'static str,
    strong: &'static [&'static str],
    medium: &'static [&'static str],
}

const THEMES: &[ThemeDef] = &[
    ThemeDef {
        key: "facture",
        folder: "Factures",
        strong: &["facture", "invoice", "facturé", "facturation"],
        medium: &[
            "tva",
            "échéance",
            "montant ttc",
            "montant ht",
            "total ttc",
            "total ht",
            "siret",
            "prélèvement",
            "consommation",
            "kwh",
            "edf",
            "engie",
            "total à payer",
            "règlement",
            "abonnement",
        ],
    },
    ThemeDef {
        key: "contrat",
        folder: "Contrats",
        strong: &["contrat", "bail", "convention", "conditions générales"],
        medium: &[
            "clause",
            "signataire",
            "résiliation",
            "soussigné",
            "engagement",
            "avenant",
            "assurance",
            "locataire",
            "propriétaire",
            "durée déterminée",
        ],
    },
    ThemeDef {
        key: "cv",
        folder: "CV",
        strong: &["curriculum vitae", "cv", "expérience professionnelle"],
        medium: &[
            "compétences",
            "candidature",
            "stage",
            "parcours",
            "diplôme",
            "formation",
            "lettre de motivation",
            "références professionnelles",
        ],
    },
    ThemeDef {
        key: "cours",
        folder: "Cours",
        strong: &[
            "cours",
            "chapitre",
            "exercices",
            "corrigé",
            "polycopié",
            "sujet d'examen",
        ],
        medium: &[
            "leçon",
            "examen",
            "semestre",
            "université",
            "module",
            "licence",
            "formation",
            "td",
            "tp",
            "devoir",
            "partiel",
            "mathématiques",
            "physique",
            "informatique",
        ],
    },
    ThemeDef {
        key: "recu",
        folder: "Reçus",
        strong: &[
            "reçu",
            "receipt",
            "ticket de caisse",
            "justificatif d'achat",
        ],
        medium: &[
            "caisse",
            "tpe",
            "carte bancaire",
            "payé",
            "achat",
            "espèces",
            "rendu monnaie",
            "facture acquittée",
        ],
    },
    ThemeDef {
        key: "administratif",
        folder: "Administratif",
        strong: &[
            "avis d'imposition",
            "attestation",
            "déclaration fiscale",
            "quittance",
            "état civil",
            "carte d'identité",
            "carte vitale",
            "acte de naissance",
            "justificatif de domicile",
        ],
        medium: &[
            "impôts",
            "assurance",
            "mutuelle",
            "passeport",
            "justificatif",
            "caf",
            "urssaf",
            "cpam",
            "ameli",
            "permis de conduire",
            "taxe foncière",
            "sécurité sociale",
            "déclaration",
            "administration",
        ],
    },
    ThemeDef {
        key: "correspondance",
        folder: "Correspondance",
        strong: &[
            "madame, monsieur",
            "cordialement",
            "bien à vous",
            "lettre de motivation",
        ],
        medium: &["lettre", "courrier", "objet", "destinataire", "expéditeur"],
    },
    ThemeDef {
        key: "notes",
        folder: "Notes",
        strong: &["notes", "brouillon", "résumé", "todo", "mémo"],
        medium: &[
            "idées",
            "à faire",
            "plan",
            "réflexions",
            "compte rendu",
            "pense-bête",
        ],
    },
];

/// Classe un document à partir de son nom et de son texte extrait.
pub fn classify_document(filename: &str, text: &str) -> ThemeResult {
    let filename_norm = normalize_text(filename);
    let haystack = normalize_text(&format!("{filename} {text}"));
    let mut scored: Vec<(&'static str, &'static str, f32, Vec<String>)> = Vec::new();

    for def in THEMES {
        let mut score = 0.0f32;
        let mut matched: Vec<String> = Vec::new();
        for (list, weight) in [(def.strong, 3.0f32), (def.medium, 1.0f32)] {
            for kw in list {
                let norm = normalize_text(kw);
                if keyword_in_text(&norm, &haystack) {
                    score += weight;
                    if keyword_in_text(&norm, &filename_norm) {
                        score += 0.5;
                    }
                    matched.push(format!("« {kw} »"));
                }
            }
        }
        if score > 0.0 {
            scored.push((def.key, def.folder, score, matched));
        }
    }

    scored.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let top = scored.first();
    let second_score = scored.get(1).map(|s| s.2).unwrap_or(0.0);
    let top_score = top.map(|s| s.2).unwrap_or(0.0);

    if let Some((key, folder, score, matched)) = top {
        let margin = score - second_score;
        let ambiguous = *score < 2.0 || margin < 1.0;
        let confidence = if *score < 2.0 {
            0.0
        } else {
            (*score / (*score + second_score + 1.0)).clamp(0.0, 1.0)
        };
        let mut reasons: Vec<String> = matched.iter().take(4).cloned().collect();
        if ambiguous && scored.len() > 1 && margin < 1.0 {
            reasons.push(format!("proche de « {} »", scored[1].1));
        }
        ThemeResult {
            theme: if *score >= 2.0 { Some(key) } else { None },
            folder: if ambiguous { None } else { Some(folder) },
            confidence,
            ambiguous,
            reasons,
            top_score,
        }
    } else {
        ThemeResult {
            theme: None,
            folder: None,
            confidence: 0.0,
            ambiguous: true,
            reasons: Vec::new(),
            top_score: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facture_edf_va_dans_factures() {
        let r = classify_document(
            "facture_edf.pdf",
            "Facture d'électricité EDF — montant TTC 128,40 EUR — échéance 15/02/2026",
        );
        assert_eq!(r.folder, Some("Factures"));
        assert!(!r.ambiguous);
        assert!(r.confidence > 0.6);
        assert!(r.reasons.iter().any(|x| x.contains("facture")));
    }

    #[test]
    fn facture_par_nom_seul() {
        let r = classify_document("facture_edf_janvier.pdf", "");
        assert_eq!(r.folder, Some("Factures"));
    }

    #[test]
    fn cv_contrat_cours_recu() {
        assert_eq!(
            classify_document(
                "CV_Teo_Dupont.pdf",
                "Expérience professionnelle — compétences — formation"
            )
            .folder,
            Some("CV")
        );
        assert_eq!(
            classify_document(
                "bail_location.pdf",
                "Contrat de bail entre le propriétaire et le locataire, clause de résiliation"
            )
            .folder,
            Some("Contrats")
        );
        assert_eq!(
            classify_document(
                "cours_algo_chapitre3.pdf",
                "Chapitre 3 : exercices corrigés de complexité"
            )
            .folder,
            Some("Cours")
        );
        assert_eq!(
            classify_document(
                "recu_boulangerie.pdf",
                "Reçu — ticket de caisse — carte bancaire — payé"
            )
            .folder,
            Some("Reçus")
        );
    }

    #[test]
    fn document_sans_indice_est_ambigu() {
        let r = classify_document(
            "scan_204.pdf",
            "Document numérisé sans texte reconnaissable",
        );
        assert!(r.ambiguous);
        assert_eq!(r.folder, None);
        assert_eq!(r.theme, None);
    }

    #[test]
    fn themes_contradictoires_restent_ambigus() {
        let r = classify_document("facture_contrat.pdf", "Facture et contrat de bail");
        assert!(r.ambiguous);
        assert_eq!(r.folder, None);
    }
}
