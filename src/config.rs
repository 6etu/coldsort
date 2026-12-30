//! Configuration TOML de ColdSort, stockée dans `%APPDATA%\ColdSort\config.toml`.

use crate::i18n::Lang;
use crate::model::{keyword_in_text, normalize_text, FileKind};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Dossier cible par défaut du dossier Téléchargements de Windows.
pub fn default_downloads_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("Downloads"))
}

/// Répertoire de données : `%APPDATA%\ColdSort` sous Windows, `~/.config/ColdSort` ailleurs.
pub fn default_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("COLDSORT_DATA_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::config_dir()
        .map(|d| d.join("ColdSort"))
        .unwrap_or_else(|| PathBuf::from("ColdSort-data"))
}

/// Catégorie d'un dossier cible. Sert à garantir que le contenu correspond au dossier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderKind {
    Documents,
    Images,
    Videos,
    Audio,
    Archives,
    Programs,
    Divers,
    Any,
}

impl Default for FolderKind {
    fn default() -> Self {
        FolderKind::Any
    }
}

impl FolderKind {
    pub fn label_fr(self) -> &'static str {
        self.label(Lang::Fr)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (FolderKind::Documents, Lang::Fr) => "documents",
            (FolderKind::Documents, Lang::En) => "documents",
            (FolderKind::Images, Lang::Fr) => "images",
            (FolderKind::Images, Lang::En) => "images",
            (FolderKind::Videos, Lang::Fr) => "vidéos",
            (FolderKind::Videos, Lang::En) => "videos",
            (FolderKind::Audio, _) => "audio",
            (FolderKind::Archives, _) => "archives",
            (FolderKind::Programs, Lang::Fr) => "programmes",
            (FolderKind::Programs, Lang::En) => "programs",
            (FolderKind::Divers, Lang::Fr) => "divers (repli)",
            (FolderKind::Divers, Lang::En) => "misc (fallback)",
            (FolderKind::Any, Lang::Fr) => "tout contenu",
            (FolderKind::Any, Lang::En) => "any content",
        }
    }

    pub fn all() -> [FolderKind; 8] {
        [
            FolderKind::Documents,
            FolderKind::Images,
            FolderKind::Videos,
            FolderKind::Audio,
            FolderKind::Archives,
            FolderKind::Programs,
            FolderKind::Divers,
            FolderKind::Any,
        ]
    }

    /// Vrai si un fichier de nature réelle `kind` peut atterrir dans ce dossier.
    pub fn accepts(self, kind: FileKind) -> bool {
        match self {
            FolderKind::Documents => kind == FileKind::Document,
            FolderKind::Images => kind == FileKind::Image,
            FolderKind::Videos => kind == FileKind::Video,
            FolderKind::Audio => kind == FileKind::Audio,
            FolderKind::Archives => kind == FileKind::Archive,
            FolderKind::Programs => matches!(kind, FileKind::Executable | FileKind::SourceCode),
            FolderKind::Divers | FolderKind::Any => true,
        }
    }
}

/// Dossier cible avec ses conditions de correspondance.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TargetFolder {
    pub name: String,
    pub path: PathBuf,
    pub kind: FolderKind,
    pub extensions: Vec<String>,
    pub keywords: Vec<String>,
    pub mime_types: Vec<String>,
    /// Taille minimale en Mo (0 = pas de minimum).
    pub min_size_mb: f64,
    /// Taille maximale en Mo (0 = pas de maximum).
    pub max_size_mb: f64,
    /// Crée un sous-dossier par thème (Factures, Contrats, CV…) pour les documents.
    pub subfolders: bool,
    pub enabled: bool,
}

impl Default for TargetFolder {
    fn default() -> Self {
        Self {
            name: String::new(),
            path: PathBuf::new(),
            kind: FolderKind::Any,
            extensions: Vec::new(),
            keywords: Vec::new(),
            mime_types: Vec::new(),
            min_size_mb: 0.0,
            max_size_mb: 0.0,
            subfolders: false,
            enabled: true,
        }
    }
}

impl TargetFolder {
    pub fn new(name: &str, path: PathBuf, kind: FolderKind) -> Self {
        Self {
            name: name.to_string(),
            path,
            kind,
            ..Self::default()
        }
    }

    /// Une règle est « explicite » dès qu'elle porte sur le contenu, le type MIME
    /// ou la taille. Ces règles passent avant les correspondances par extension.
    pub fn has_explicit_criteria(&self) -> bool {
        !self.keywords.is_empty()
            || !self.mime_types.is_empty()
            || self.min_size_mb > 0.0
            || self.max_size_mb > 0.0
    }

    pub fn accepts(&self, kind: FileKind) -> bool {
        self.enabled && self.kind.accepts(kind)
    }

    pub fn extension_matches(&self, ext: &str) -> bool {
        let e = ext.trim_start_matches('.').to_ascii_lowercase();
        self.extensions.iter().any(|x| wildcard_match(x, &e))
    }

    pub fn mime_matches(&self, mime: &str) -> bool {
        let m = mime.to_ascii_lowercase();
        self.mime_types
            .iter()
            .any(|pattern| wildcard_match(&pattern.to_ascii_lowercase(), &m))
    }

    /// Toutes les familles de conditions renseignées doivent correspondre (ET),
    /// chaque famille étant une alternative (OU).
    pub fn matches_conditions(&self, ext: &str, mime: &str, size_mb: f64, haystack: &str) -> bool {
        let haystack_norm = normalize_text(haystack);
        if !self.extensions.is_empty() && !self.extension_matches(ext) {
            return false;
        }
        if !self.keywords.is_empty() {
            let found = self.keywords.iter().any(|kw| {
                let norm = normalize_text(kw);
                if kw.contains('*') || kw.contains('?') {
                    wildcard_match(
                        &normalize_pattern_text(kw),
                        &normalize_pattern_text(haystack),
                    )
                } else {
                    keyword_in_text(&norm, &haystack_norm)
                }
            });
            if !found {
                return false;
            }
        }
        if !self.mime_types.is_empty() && !self.mime_matches(mime) {
            return false;
        }
        if self.min_size_mb > 0.0 && size_mb < self.min_size_mb {
            return false;
        }
        if self.max_size_mb > 0.0 && size_mb > self.max_size_mb {
            return false;
        }
        true
    }
}

/// Correspondance simple de motifs `*` (n'importe quelle séquence) et `?` (un caractère).
fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut dp = vec![vec![false; t.len() + 1]; p.len() + 1];
    dp[0][0] = true;
    for i in 1..=p.len() {
        if p[i - 1] == '*' {
            dp[i][0] = dp[i - 1][0];
        }
    }
    for i in 1..=p.len() {
        for j in 1..=t.len() {
            dp[i][j] = match p[i - 1] {
                '*' => dp[i - 1][j] || dp[i][j - 1],
                '?' => dp[i - 1][j - 1],
                c => c == t[j - 1] && dp[i - 1][j - 1],
            };
        }
    }
    dp[p.len()][t.len()]
}

/// Normalise un texte pour les motifs tout en préservant `*` et `?`.
fn normalize_pattern_text(input: &str) -> String {
    let mut out = String::new();
    let mut last_space = true;
    for ch in input.chars() {
        if ch == '*' || ch == '?' {
            out.push(ch);
            last_space = true;
            continue;
        }
        let normalized = normalize_text(&ch.to_string());
        if normalized.is_empty() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push_str(&normalized);
            last_space = false;
        }
    }
    out.trim().to_string()
}

/// Comportement quand aucune catégorie ne correspond.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FallbackMode {
    Divers,
    Unsorted,
}

impl Default for FallbackMode {
    fn default() -> Self {
        FallbackMode::Divers
    }
}

impl FallbackMode {
    pub fn label_fr(self) -> &'static str {
        self.label(Lang::Fr)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (FallbackMode::Divers, Lang::Fr) => "dossier Divers",
            (FallbackMode::Divers, Lang::En) => "Misc folder",
            (FallbackMode::Unsorted, Lang::Fr) => "dossier non trié",
            (FallbackMode::Unsorted, Lang::En) => "unsorted folder",
        }
    }
}

/// Anciens paramètres de l'IA locale (Ollama). Conservés pour la compatibilité
/// TOML : lus et ignorés, aucune IA n'est appelée (spec §6.6).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiSettings {
    pub enabled: bool,
    pub endpoint: String,
    pub model: String,
    pub timeout_secs: u64,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: "http://localhost:11434".to_string(),
            model: "qwen2.5:1.5b".to_string(),
            timeout_secs: 30,
        }
    }
}

/// Configuration complète de ColdSort.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Langue de l'interface (défaut FR pour les anciens fichiers).
    #[serde(default)]
    pub lang: Lang,
    pub watched_folder: PathBuf,
    pub targets: Vec<TargetFolder>,
    pub create_missing_targets: bool,
    pub simulation_default: bool,
    pub confirm_before_move: bool,
    pub continuous_watch: bool,
    /// Lance l'application à chaque ouverture de session utilisateur.
    #[serde(default)]
    pub launch_at_startup: bool,
    pub rename_conflicts: bool,
    pub detect_duplicates: bool,
    pub fallback_mode: FallbackMode,
    pub unsorted_folder: PathBuf,
    pub watch_interval_secs: u64,
    pub settle_secs: u64,
    pub ai: AiSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self::default_for(default_downloads_dir())
    }
}

impl Settings {
    /// Construit la configuration par défaut pour un dossier Téléchargements donné.
    pub fn default_for(downloads: PathBuf) -> Self {
        let root = downloads.join("ColdSort");
        let mut targets = Vec::new();

        let mut documents =
            TargetFolder::new("Documents", root.join("Documents"), FolderKind::Documents);
        documents.extensions = vec![
            "pdf", "docx", "doc", "odt", "rtf", "txt", "md", "xlsx", "xls", "ods", "pptx", "ppt",
            "odp", "csv", "epub",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        documents.subfolders = true;
        targets.push(documents);

        let mut images = TargetFolder::new("Images", root.join("Images"), FolderKind::Images);
        images.extensions = vec![
            "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "svg", "heic", "avif",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        targets.push(images);

        let mut videos = TargetFolder::new("Vidéos", root.join("Vidéos"), FolderKind::Videos);
        videos.extensions = vec![
            "mp4", "mkv", "avi", "mov", "webm", "wmv", "flv", "m4v", "mpg", "mpeg", "3gp",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        targets.push(videos);

        let mut audio = TargetFolder::new("Audio", root.join("Audio"), FolderKind::Audio);
        audio.extensions = vec![
            "mp3", "wav", "flac", "ogg", "m4a", "aac", "wma", "opus", "mid", "midi",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        targets.push(audio);

        let mut archives =
            TargetFolder::new("Archives", root.join("Archives"), FolderKind::Archives);
        archives.extensions = vec!["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "tgz"]
            .into_iter()
            .map(String::from)
            .collect();
        targets.push(archives);

        let mut programs =
            TargetFolder::new("Programmes", root.join("Programmes"), FolderKind::Programs);
        programs.extensions = vec![
            "exe", "msi", "bat", "cmd", "ps1", "com", "scr", "apk", "sh", "rs", "py", "js", "ts",
            "c", "cpp", "h", "java", "go", "cs", "php", "rb", "html", "css", "json", "yaml", "yml",
            "toml", "xml", "sql",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        targets.push(programs);

        let mut divers = TargetFolder::new("Divers", root.join("Divers"), FolderKind::Divers);
        divers.extensions.clear();
        targets.push(divers);

        Self {
            lang: Lang::Fr,
            watched_folder: downloads,
            targets,
            create_missing_targets: true,
            simulation_default: true,
            confirm_before_move: true,
            continuous_watch: true,
            launch_at_startup: false,
            rename_conflicts: true,
            detect_duplicates: true,
            fallback_mode: FallbackMode::Divers,
            unsorted_folder: root.join("Non trié"),
            watch_interval_secs: 3,
            settle_secs: 2,
            ai: AiSettings::default(),
        }
    }

    /// Configuration de démonstration (utilisée par `--demo` et les captures).
    pub fn demo() -> Self {
        let mut s = Self::default_for(PathBuf::from("C:/Users/Teo/Downloads"));
        s.continuous_watch = true;
        s.simulation_default = true;
        // Règle explicite pour illustrer la priorité, le chip « testée en premier »
        // et le test sur le nom seul dans la vue règles.
        let mut factures = TargetFolder::new(
            "Factures EDF",
            PathBuf::from("C:/Users/Teo/Downloads/ColdSort/Documents/Factures"),
            FolderKind::Documents,
        );
        factures.extensions = vec!["pdf".to_string()];
        factures.keywords = vec!["facture".to_string(), "edf".to_string()];
        s.targets.insert(0, factures);
        s
    }

    /// Charge la configuration ; en cas d'erreur, sauvegarde l'ancien fichier et crée les défauts.
    pub fn load_or_default(path: &Path) -> (Self, Option<String>) {
        if !path.exists() {
            let settings = Settings::default();
            let warning = settings
                .save(path)
                .err()
                .map(|e| format!("configuration par défaut non enregistrée : {e}"));
            return (settings, warning);
        }
        match fs::read_to_string(path) {
            Ok(text) => match toml::from_str::<Settings>(&text) {
                Ok(mut s) => {
                    s.normalize();
                    (s, None)
                }
                Err(e) => {
                    let backup = path.with_extension("toml.bak");
                    let _ = fs::copy(path, &backup);
                    let mut settings = Settings::default();
                    settings.normalize();
                    let warning = format!(
                        "configuration illisible ({e}) ; une sauvegarde a été créée dans {} et les réglages par défaut sont utilisés",
                        backup.display()
                    );
                    (settings, Some(warning))
                }
            },
            Err(e) => {
                let mut settings = Settings::default();
                settings.normalize();
                (
                    settings,
                    Some(format!("lecture de la configuration impossible : {e}")),
                )
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("création du dossier de configuration : {e}"))?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| format!("sérialisation TOML : {e}"))?;
        fs::write(path, text).map_err(|e| format!("écriture de {} : {e}", path.display()))
    }

    /// Nettoie et complète les valeurs saisies par l'utilisateur.
    pub fn normalize(&mut self) {
        if self.watched_folder.as_os_str().is_empty() {
            self.watched_folder = default_downloads_dir();
        }
        if self.unsorted_folder.as_os_str().is_empty() {
            self.unsorted_folder = self.watched_folder.join("ColdSort").join("Non trié");
        }
        self.watch_interval_secs = self.watch_interval_secs.clamp(1, 3600);
        self.settle_secs = self.settle_secs.clamp(0, 120);
        self.ai.timeout_secs = self.ai.timeout_secs.clamp(3, 300);
        self.ai.endpoint = self.ai.endpoint.trim().trim_end_matches('/').to_string();
        if self.ai.endpoint.is_empty() {
            self.ai.endpoint = "http://localhost:11434".to_string();
        }
        self.ai.model = self.ai.model.trim().to_string();
        for target in &mut self.targets {
            target.name = target.name.trim().to_string();
            // Un dossier cible sans nom (ou sans chemin) ne décrit rien d'utile.
            let path_empty = target.path.to_string_lossy().trim().is_empty();
            target.extensions = normalize_list(&target.extensions, true);
            target.keywords = normalize_list(&target.keywords, false);
            target.mime_types = normalize_list(&target.mime_types, false)
                .into_iter()
                .map(|m| m.to_ascii_lowercase())
                .collect();
            if target.min_size_mb < 0.0 || !target.min_size_mb.is_finite() {
                target.min_size_mb = 0.0;
            }
            if target.max_size_mb < 0.0 || !target.max_size_mb.is_finite() {
                target.max_size_mb = 0.0;
            }
            // Bornes incohérentes : l'utilisateur a échangé le minimum et le maximum.
            if target.min_size_mb > 0.0
                && target.max_size_mb > 0.0
                && target.min_size_mb > target.max_size_mb
            {
                std::mem::swap(&mut target.min_size_mb, &mut target.max_size_mb);
            }
            if path_empty || target.name.is_empty() {
                target.enabled = false;
            }
        }
    }

    /// Dossier de repli « Divers » s'il existe et qu'il est activé.
    pub fn divers_target(&self) -> Option<&TargetFolder> {
        self.targets
            .iter()
            .find(|t| t.enabled && t.kind == FolderKind::Divers)
    }
}

fn normalize_list(items: &[String], strip_dot: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in items {
        let mut item = raw.trim().to_string();
        if strip_dot {
            item = item.trim_start_matches('.').to_ascii_lowercase();
        }
        if item.is_empty() {
            continue;
        }
        if !out.iter().any(|x| x.eq_ignore_ascii_case(&item)) {
            out.push(item);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_par_defaut_complete() {
        let s = Settings::default_for(PathBuf::from("C:/Users/Teo/Downloads"));
        let names: Vec<&str> = s.targets.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Documents",
                "Images",
                "Vidéos",
                "Audio",
                "Archives",
                "Programmes",
                "Divers"
            ]
        );
        assert!(s.simulation_default);
        assert!(s.confirm_before_move);
        assert!(!s.launch_at_startup);
        assert!(!s.ai.enabled);
        assert_eq!(s.ai.endpoint, "http://localhost:11434");
        assert!(s.targets[0].subfolders);
        assert_eq!(
            s.targets[0].path,
            PathBuf::from("C:/Users/Teo/Downloads/ColdSort/Documents")
        );
    }

    #[test]
    fn ancienne_configuration_sans_langue() {
        // Un config.toml antérieur (sans champ lang) reste valide et garde le FR.
        let text = toml::to_string_pretty(&Settings::default_for(PathBuf::from(
            "C:/Users/Teo/Downloads",
        )))
        .unwrap();
        let text = text.replace("\nlang = \"fr\"", "");
        let s: Settings =
            toml::from_str(&text).expect("une configuration antérieure doit rester valide");
        assert_eq!(s.lang, Lang::Fr);
    }

    #[test]
    fn langue_serialisee_dans_config() {
        let mut s = Settings::default_for(PathBuf::from("C:/Users/Teo/Downloads"));
        s.lang = Lang::En;
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("lang = \"en\""), "{text}");
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.lang, Lang::En);
        assert_eq!(Settings::default().lang, Lang::Fr);
    }

    #[test]
    fn ancienne_configuration_sans_autostart() {
        let text = toml::to_string_pretty(&Settings::default_for(PathBuf::from(
            "C:/Users/Teo/Downloads",
        )))
        .unwrap();
        let text = text.replace("\nlaunch_at_startup = false", "");
        let s: Settings =
            toml::from_str(&text).expect("une configuration antérieure doit rester valide");
        assert!(!s.launch_at_startup);
        assert_eq!(s.targets.len(), 7);
    }

    #[test]
    fn conditions_explicites_et_compatibilite() {
        let mut t = TargetFolder::new("Factures EDF", PathBuf::from("X"), FolderKind::Documents);
        t.keywords = vec!["EDF".into(), "électricité".into()];
        assert!(t.has_explicit_criteria());
        let hay = normalize_text("facture edf electricite janvier");
        assert!(t.matches_conditions("pdf", "application/pdf", 0.2, &hay));
        assert!(!t.matches_conditions(
            "pdf",
            "application/pdf",
            0.2,
            &normalize_text("contrat de bail")
        ));
        assert!(!t.accepts(FileKind::Image));
        assert!(t.accepts(FileKind::Document));
    }

    #[test]
    fn mime_avec_joker_et_taille() {
        let mut t = TargetFolder::new("Images", PathBuf::from("X"), FolderKind::Images);
        t.mime_types = vec!["image/*".into()];
        t.min_size_mb = 1.0;
        t.max_size_mb = 10.0;
        assert!(t.matches_conditions("docx", "image/jpeg", 2.0, ""));
        assert!(!t.matches_conditions("jpg", "image/jpeg", 0.5, ""));
        assert!(!t.matches_conditions("jpg", "image/jpeg", 11.0, ""));
        assert!(!t.matches_conditions("jpg", "application/pdf", 2.0, ""));
    }

    #[test]
    fn motifs_wildcards_et_mime() {
        let mut t = TargetFolder::new("Factures*", PathBuf::from("X"), FolderKind::Documents);
        t.extensions = vec!["pdf".into()];
        t.keywords = vec!["facture_*".into()];
        assert!(t.matches_conditions("pdf", "application/pdf", 1.0, "facture_2026 edf"));
        assert!(!t.matches_conditions("pdf", "application/pdf", 1.0, "facture"));
        let mut images = TargetFolder::new("Images", PathBuf::from("X"), FolderKind::Images);
        images.mime_types = vec!["image/*".into()];
        assert!(images.mime_matches("image/png"));
        assert!(!images.mime_matches("application/pdf"));
    }

    #[test]
    fn exemple_de_configuration_est_valide() {
        let text = include_str!("../examples/config.toml");
        let mut s: Settings = toml::from_str(text).expect("examples/config.toml doit être valide");
        s.normalize();
        assert_eq!(s.targets.len(), 7);
        assert!(!s.ai.enabled);
        assert_eq!(s.watched_folder, PathBuf::from("C:/Users/Teo/Downloads"));
    }
}
