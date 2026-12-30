//! Langue de l'interface et helpers de formatage localisés.
//!
//! Dictionnaire intégré, sans dépendance externe ni appel réseau : chaque
//! chaîne visible est choisie entre sa version FR et EN au moment du rendu
//! (ou de l'écriture d'un message du moteur), selon [`Lang`] stocké dans
//! `Settings` et sérialisé dans `config.toml` (`fr` par défaut).

use serde::{Deserialize, Serialize};

/// Langue d'interface. Défaut : français (rétrocompatibilité des anciens
/// `config.toml`, qui ne contiennent pas le champ).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Fr,
    En,
}

impl Lang {
    /// Choisit la chaîne selon la langue : `tr("fichier", "file")`.
    #[inline]
    pub fn tr(self, fr: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Fr => fr,
            Lang::En => en,
        }
    }

    pub fn is_en(self) -> bool {
        matches!(self, Lang::En)
    }

    /// Code court sérialisé (`fr` / `en`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }

    /// Nom natif de la langue, inchangé quelle que soit la langue courante
    /// (boutons de choix « Français » / « English »).
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Fr => "Français",
            Lang::En => "English",
        }
    }

    /// Forme plurielle simple : singulier pour 0 et 1 en FR comme en EN
    /// quand l'appelant construit « n + mot » (accord_s historique),
    /// sinon les formes fournies. Retourne le mot accordé.
    pub fn plural(
        self,
        n: usize,
        fr_one: &'static str,
        fr_many: &'static str,
        en_one: &'static str,
        en_many: &'static str,
    ) -> &'static str {
        let many = n >= 2;
        self.tr(
            if many { fr_many } else { fr_one },
            if many { en_many } else { en_one },
        )
    }
}

/// Choisit la chaîne selon la langue courante.
#[inline]
pub fn tr(lang: Lang, fr: &'static str, en: &'static str) -> &'static str {
    lang.tr(fr, en)
}

/// Entier avec séparateur de milliers : espace en FR, virgule en EN.
pub fn format_int_lang(lang: Lang, n: u64) -> String {
    let raw = n.to_string();
    let sep = lang.tr(" ", ",");
    let mut out = String::new();
    let len = raw.len();
    for (i, ch) in raw.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(ch);
    }
    out
}

/// Compteur animé arrondi, séparateurs de milliers selon la langue.
pub fn format_count_lang(lang: Lang, value: f64) -> String {
    format_int_lang(lang, value.max(0.0).round() as u64)
}

/// Octets formatés selon la langue : FR « 1,80 Go », EN « 1.80 GB ».
pub fn format_bytes_lang(lang: Lang, bytes: f64) -> String {
    let b = bytes.max(0.0);
    const K: f64 = 1024.0;
    const M: f64 = K * 1024.0;
    const G: f64 = M * 1024.0;
    const T: f64 = G * 1024.0;
    match lang {
        Lang::Fr => {
            if b >= T {
                format!("{:.2} To", b / T).replace('.', ",")
            } else if b >= G {
                format!("{:.2} Go", b / G).replace('.', ",")
            } else if b >= M {
                format!("{:.1} Mo", b / M).replace('.', ",")
            } else if b >= K {
                format!("{:.0} Ko", b / K).replace('.', ",")
            } else {
                format!("{:.0} o", b)
            }
        }
        Lang::En => {
            if b >= T {
                format!("{:.2} TB", b / T)
            } else if b >= G {
                format!("{:.2} GB", b / G)
            } else if b >= M {
                format!("{:.1} MB", b / M)
            } else if b >= K {
                format!("{:.0} KB", b / K)
            } else {
                format!("{:.0} B", b)
            }
        }
    }
}

/// Nombre de Mo saisi/affiché dans les règles : virgule décimale en FR,
/// point en EN.
pub fn fmt_mb_lang(lang: Lang, v: f64) -> String {
    if v.fract().abs() < f64::EPSILON {
        format!("{v:.0}")
    } else {
        match lang {
            Lang::Fr => format!("{v:.1}").replace('.', ","),
            Lang::En => format!("{v:.1}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_francais() {
        assert_eq!(Lang::default(), Lang::Fr);
        assert_eq!(tr(Lang::default(), "fichier", "file"), "fichier");
    }

    #[test]
    fn selection_par_langue() {
        assert_eq!(Lang::Fr.tr("trier", "sort"), "trier");
        assert_eq!(Lang::En.tr("trier", "sort"), "sort");
        assert_eq!(tr(Lang::En, "journal", "history"), "history");
        assert!(!Lang::Fr.is_en());
        assert!(Lang::En.is_en());
        assert_eq!(Lang::Fr.code(), "fr");
        assert_eq!(Lang::En.code(), "en");
        assert_eq!(Lang::Fr.native_name(), "Français");
        assert_eq!(Lang::En.native_name(), "English");
    }

    #[test]
    fn serialisation_fr_en() {
        assert_eq!(toml::to_string(&Lang::Fr).unwrap().trim(), "\"fr\"");
        assert_eq!(toml::to_string(&Lang::En).unwrap().trim(), "\"en\"");
        let fr: Lang = toml::from_str("\"fr\"").unwrap();
        let en: Lang = toml::from_str("\"en\"").unwrap();
        assert_eq!(fr, Lang::Fr);
        assert_eq!(en, Lang::En);
    }

    #[test]
    fn formats_localises() {
        assert_eq!(format_int_lang(Lang::Fr, 1284), "1 284");
        assert_eq!(format_int_lang(Lang::En, 1284), "1,284");
        assert_eq!(format_int_lang(Lang::En, 42), "42");
        assert_eq!(format_count_lang(Lang::Fr, 1284.4), "1 284");
        assert_eq!(format_count_lang(Lang::En, 1284.6), "1,285");
        assert_eq!(format_bytes_lang(Lang::Fr, 0.0), "0 o");
        assert_eq!(format_bytes_lang(Lang::En, 0.0), "0 B");
        assert_eq!(format_bytes_lang(Lang::Fr, 1536.0), "2 Ko");
        assert_eq!(format_bytes_lang(Lang::En, 1536.0), "2 KB");
        assert_eq!(format_bytes_lang(Lang::Fr, 1_932_735_283.0), "1,80 Go");
        assert_eq!(format_bytes_lang(Lang::En, 1_932_735_283.0), "1.80 GB");
        assert_eq!(fmt_mb_lang(Lang::Fr, 1.5), "1,5");
        assert_eq!(fmt_mb_lang(Lang::En, 1.5), "1.5");
        assert_eq!(fmt_mb_lang(Lang::En, 2.0), "2");
    }

    #[test]
    fn pluriels() {
        assert_eq!(
            Lang::Fr.plural(1, "fichier", "fichiers", "file", "files"),
            "fichier"
        );
        assert_eq!(
            Lang::Fr.plural(3, "fichier", "fichiers", "file", "files"),
            "fichiers"
        );
        assert_eq!(
            Lang::En.plural(1, "fichier", "fichiers", "file", "files"),
            "file"
        );
        assert_eq!(
            Lang::En.plural(3, "fichier", "fichiers", "file", "files"),
            "files"
        );
    }
}
