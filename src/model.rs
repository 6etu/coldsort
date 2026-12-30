//! Types partagés : nature réelle des fichiers, méthodes, statuts et formatage.

use crate::i18n::Lang;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Nature réelle d'un fichier, déduite de ses octets (et non de son extension).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Document,
    Image,
    Video,
    Audio,
    Archive,
    Executable,
    SourceCode,
    Other,
}

impl FileKind {
    pub fn label_fr(self) -> &'static str {
        self.label(Lang::Fr)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (FileKind::Document, Lang::Fr) => "document",
            (FileKind::Document, Lang::En) => "document",
            (FileKind::Image, _) => "image",
            (FileKind::Video, Lang::Fr) => "vidéo",
            (FileKind::Video, Lang::En) => "video",
            (FileKind::Audio, _) => "audio",
            (FileKind::Archive, _) => "archive",
            (FileKind::Executable, Lang::Fr) => "programme",
            (FileKind::Executable, Lang::En) => "program",
            (FileKind::SourceCode, Lang::Fr) => "code source",
            (FileKind::SourceCode, Lang::En) => "source code",
            (FileKind::Other, Lang::Fr) => "autre",
            (FileKind::Other, Lang::En) => "other",
        }
    }

    pub fn as_db(self) -> &'static str {
        match self {
            FileKind::Document => "document",
            FileKind::Image => "image",
            FileKind::Video => "video",
            FileKind::Audio => "audio",
            FileKind::Archive => "archive",
            FileKind::Executable => "executable",
            FileKind::SourceCode => "source",
            FileKind::Other => "other",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "document" => FileKind::Document,
            "image" => FileKind::Image,
            "video" => FileKind::Video,
            "audio" => FileKind::Audio,
            "archive" => FileKind::Archive,
            "executable" => FileKind::Executable,
            "source" => FileKind::SourceCode,
            _ => FileKind::Other,
        }
    }
}

impl fmt::Display for FileKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_fr())
    }
}

/// Méthode qui a choisi la destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Rule,
    Analysis,
    Ai,
}

/// Sérialisation JSON en libellés français, alignée sur l'export CSV
/// (« règle », « analyse », « ia ») — lisible par un humain comme par un tableur.
impl Serialize for Method {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label_fr())
    }
}

impl Method {
    pub fn label_fr(self) -> &'static str {
        self.label(Lang::Fr)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Method::Rule, Lang::Fr) => "règle",
            (Method::Rule, Lang::En) => "rule",
            (Method::Analysis, Lang::Fr) => "analyse",
            (Method::Analysis, Lang::En) => "analysis",
            (Method::Ai, _) => "ia",
        }
    }

    pub fn as_db(self) -> &'static str {
        match self {
            Method::Rule => "rule",
            Method::Analysis => "analysis",
            Method::Ai => "ai",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "rule" => Method::Rule,
            "ai" => Method::Ai,
            _ => Method::Analysis,
        }
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_fr())
    }
}

/// Statut d'une décision dans l'historique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Simulated,
    Moved,
    Duplicate,
    Ignored,
    Error,
    Undone,
}

/// Sérialisation JSON en libellés français, alignée sur l'export CSV
/// (« déplacé », « simulé », « doublon »…).
impl Serialize for Status {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label_fr())
    }
}

impl Status {
    pub fn label_fr(self) -> &'static str {
        self.label(Lang::Fr)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Status::Simulated, Lang::Fr) => "simulé",
            (Status::Simulated, Lang::En) => "simulated",
            (Status::Moved, Lang::Fr) => "déplacé",
            (Status::Moved, Lang::En) => "moved",
            (Status::Duplicate, Lang::Fr) => "doublon",
            (Status::Duplicate, Lang::En) => "duplicate",
            (Status::Ignored, Lang::Fr) => "ignoré",
            (Status::Ignored, Lang::En) => "ignored",
            (Status::Error, Lang::Fr) => "erreur",
            (Status::Error, Lang::En) => "error",
            (Status::Undone, Lang::Fr) => "annulé",
            (Status::Undone, Lang::En) => "undone",
        }
    }

    pub fn as_db(self) -> &'static str {
        match self {
            Status::Simulated => "simule",
            Status::Moved => "deplace",
            Status::Duplicate => "doublon",
            Status::Ignored => "ignore",
            Status::Error => "erreur",
            Status::Undone => "annule",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "simule" => Status::Simulated,
            "deplace" => Status::Moved,
            "doublon" => Status::Duplicate,
            "ignore" => Status::Ignored,
            "erreur" => Status::Error,
            "annule" => Status::Undone,
            _ => Status::Ignored,
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_fr())
    }
}

/// Compteurs affichés sur le tableau de bord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub analyzed: u64,
    pub moved: u64,
    pub pending: u64,
    pub errors: u64,
    pub freed_bytes: u64,
}

/// Normalise un texte pour la recherche : minuscules, sans accents, espaces réduits.
pub fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = true;
    for ch in input.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let mapped: Option<&str> = match lower {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => Some("a"),
            'ç' => Some("c"),
            'è' | 'é' | 'ê' | 'ë' => Some("e"),
            'ì' | 'í' | 'î' | 'ï' => Some("i"),
            'ñ' => Some("n"),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => Some("o"),
            'ù' | 'ú' | 'û' | 'ü' => Some("u"),
            'ý' | 'ÿ' => Some("y"),
            'œ' => Some("oe"),
            'æ' => Some("ae"),
            _ => None,
        };
        if let Some(rep) = mapped {
            out.push_str(rep);
            last_space = false;
        } else if lower.is_alphanumeric() {
            out.push(lower);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

/// Découpe un texte normalisé en mots.
pub fn tokenize(normalized: &str) -> Vec<String> {
    normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

/// Cherche un mot-clé (déjà normalisé) dans un texte normalisé.
/// Les mots-clés courts (≤ 6 caractères) doivent correspondre à un mot entier
/// (sinon « plan » attraperait « planning ») ; au-delà, la sous-chaîne suffit.
pub fn keyword_in_text(keyword_norm: &str, haystack_norm: &str) -> bool {
    if keyword_norm.is_empty() {
        return false;
    }
    if keyword_norm.len() <= 6 && !keyword_norm.contains(' ') {
        tokenize(haystack_norm).iter().any(|t| t == keyword_norm)
    } else {
        haystack_norm.contains(keyword_norm)
    }
}

/// Tronque proprement une chaîne à `max` caractères.
pub fn truncate_chars(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    if max == 1 {
        return "…".to_string();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// Garde les `n` derniers composants d'un chemin (séparateurs Windows ou Unix).
pub fn tail_components(path: &str, n: usize) -> String {
    let parts: Vec<&str> = path
        .split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    if parts.is_empty() {
        return path.to_string();
    }
    let start = parts.len().saturating_sub(n);
    parts[start..].join("/")
}

/// Formate un nombre entier avec des espaces comme séparateurs de milliers.
pub fn format_int_fr(n: u64) -> String {
    let raw = n.to_string();
    let mut out = String::new();
    let len = raw.len();
    for (i, ch) in raw.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Formate un compteur animé (arrondi) avec séparateurs de milliers.
pub fn format_count_fr(value: f64) -> String {
    format_int_fr(value.max(0.0).round() as u64)
}

/// Formate des octets en unités françaises (o, Ko, Mo, Go, To).
pub fn format_bytes_fr(bytes: f64) -> String {
    let b = bytes.max(0.0);
    const KO: f64 = 1024.0;
    const MO: f64 = KO * 1024.0;
    const GO: f64 = MO * 1024.0;
    const TO: f64 = GO * 1024.0;
    if b >= TO {
        format!("{:.2} To", b / TO).replace('.', ",")
    } else if b >= GO {
        format!("{:.2} Go", b / GO).replace('.', ",")
    } else if b >= MO {
        format!("{:.1} Mo", b / MO).replace('.', ",")
    } else if b >= KO {
        format!("{:.0} Ko", b / KO).replace('.', ",")
    } else {
        format!("{:.0} o", b).replace('.', ",")
    }
}

/// Horodatage local lisible, stocké dans l'historique.
pub fn now_local_string() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Horodatage compact pour les noms de fichiers d'export.
pub fn now_compact_string() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisation_retire_les_accents() {
        assert_eq!(
            normalize_text("Facture ÉLECTRICITÉ — reçu"),
            "facture electricite recu"
        );
        assert_eq!(normalize_text("  CV_Teo  "), "cv teo");
    }

    #[test]
    fn mots_cles_courts_en_mots_entiers() {
        let hay = normalize_text("mon cv teo et une facture");
        assert!(keyword_in_text("cv", &hay));
        assert!(!keyword_in_text("cv", &normalize_text("fichier cvec")));
        assert!(keyword_in_text("facture", &hay));
    }

    #[test]
    fn formatage_francais() {
        assert_eq!(format_int_fr(1284), "1 284");
        assert_eq!(format_bytes_fr(0.0), "0 o");
        assert_eq!(format_bytes_fr(1536.0), "2 Ko");
        assert_eq!(format_bytes_fr(1_932_735_283.0), "1,80 Go");
    }

    #[test]
    fn troncature_et_derniers_composants() {
        assert_eq!(truncate_chars("facture_electricite.pdf", 10), "facture_e…");
        assert_eq!(
            tail_components(r"C:\Users\Teo\Downloads\ColdSort\Documents", 2),
            "ColdSort/Documents"
        );
        assert_eq!(tail_components("C:/Users/Teo/Downloads", 1), "Downloads");
    }
}
