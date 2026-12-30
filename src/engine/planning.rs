//! Choix de destination : règles explicites, heuristiques et repli.

use super::*;

fn explicit_criteria_text(t: &TargetFolder) -> String {
    explicit_criteria_text_lang(t, crate::i18n::Lang::Fr)
}

fn explicit_criteria_text_lang(t: &TargetFolder, lang: crate::i18n::Lang) -> String {
    use crate::i18n::Lang;
    let tr = |fr: &'static str, en: &'static str| lang.tr(fr, en);
    let mut parts: Vec<String> = Vec::new();
    if !t.extensions.is_empty() {
        let shown: Vec<String> = t
            .extensions
            .iter()
            .take(4)
            .map(|e| format!(".{e}"))
            .collect();
        if t.extensions.len() > 4 {
            parts.push(format!(
                "extensions {} (+{})",
                shown.join(", "),
                t.extensions.len() - 4
            ));
        } else {
            parts.push(format!("extensions {}", shown.join(", ")));
        }
    }
    if !t.keywords.is_empty() {
        let shown: Vec<String> = t
            .keywords
            .iter()
            .take(4)
            .map(|k| format!("« {k} »"))
            .collect();
        if t.keywords.len() > 4 {
            parts.push(match lang {
                Lang::Fr => format!("mots-clés {} (+{})", shown.join(", "), t.keywords.len() - 4),
                Lang::En => format!("keywords {} (+{})", shown.join(", "), t.keywords.len() - 4),
            });
        } else {
            parts.push(match lang {
                Lang::Fr => format!("mots-clés {}", shown.join(", ")),
                Lang::En => format!("keywords {}", shown.join(", ")),
            });
        }
    }
    if !t.mime_types.is_empty() {
        parts.push(format!(
            "{} {}",
            tr("types MIME", "MIME types"),
            t.mime_types
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if t.min_size_mb > 0.0 {
        parts.push(match lang {
            Lang::Fr => format!("taille ≥ {} Mo", fmt_mb(t.min_size_mb)),
            Lang::En => format!(
                "size ≥ {} MB",
                crate::i18n::fmt_mb_lang(lang, t.min_size_mb)
            ),
        });
    }
    if t.max_size_mb > 0.0 {
        parts.push(match lang {
            Lang::Fr => format!("taille ≤ {} Mo", fmt_mb(t.max_size_mb)),
            Lang::En => format!(
                "size ≤ {} MB",
                crate::i18n::fmt_mb_lang(lang, t.max_size_mb)
            ),
        });
    }
    parts.join(", ")
}

fn fmt_mb(v: f64) -> String {
    crate::i18n::fmt_mb_lang(crate::i18n::Lang::Fr, v)
}

/// Compose le texte journalisé historique à partir des preuves d'un choix.
///
/// Les segments de `preuves` sont les fragments de l'ancienne explication,
/// dans l'ordre d'origine : ils sont joints par « · », sauf un segment de
/// repli (« → … ») joint par une simple espace. Le résultat est identique,
/// octet pour octet, aux anciennes chaînes construites dans chaque branche.
pub(super) fn compose_choice_explanation(choice: &PlanChoice) -> String {
    let mut out = String::new();
    for (i, preuve) in choice.preuves.iter().enumerate() {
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

fn build_choice(
    dest_dir: PathBuf,
    method: Method,
    raison_fr: String,
    preuves: Vec<String>,
    a_verifier: bool,
) -> PlanChoice {
    let mut choice = PlanChoice {
        dest_dir,
        method,
        raison_fr,
        preuves,
        a_verifier,
        explanation: String::new(),
    };
    choice.explanation = compose_choice_explanation(&choice);
    choice
}

pub(super) fn plan_choice(
    settings: &Settings,
    _path: &Path,
    detected: &DetectedFile,
    file_name: &str,
    size_bytes: u64,
    text: Option<&str>,
    theme: &ThemeResult,
) -> PlanChoice {
    let ext = detected.extension.as_str();
    let kind = detected.kind;
    let size_mb = size_bytes as f64 / (1024.0 * 1024.0);
    let raw_haystack = format!("{file_name} {}", text.unwrap_or(""));
    let lang = settings.lang;
    let type_label = detected.type_label_lang(lang);
    let tr = |fr: &'static str, en: &'static str| lang.tr(fr, en);

    // 4) Règles explicites (mots-clés, MIME, taille) : toujours prioritaires, dans l'ordre de la liste.
    if let Some(target) = settings.targets.iter().find(|t| {
        t.has_explicit_criteria()
            && t.accepts(kind)
            && t.matches_conditions(ext, &detected.mime, size_mb, &raw_haystack)
    }) {
        let mut dest = target.path.clone();
        let criteria = explicit_criteria_text_lang(target, lang);
        let mut preuves = vec![
            match lang {
                crate::i18n::Lang::Fr => {
                    format!("règle explicite « {} » : {}", target.name, criteria)
                }
                crate::i18n::Lang::En => {
                    format!("explicit rule \"{}\" : {}", target.name, criteria)
                }
            },
            match lang {
                crate::i18n::Lang::Fr => format!("type réel {type_label}"),
                crate::i18n::Lang::En => format!("real type {type_label}"),
            },
        ];
        if target.subfolders && target.kind == FolderKind::Documents {
            if let Some(folder) = theme.folder {
                dest.push(folder);
                preuves.push(match lang {
                    crate::i18n::Lang::Fr => format!(
                        "sous-dossier « {folder} » ({})",
                        theme.explanation_lang(lang)
                    ),
                    crate::i18n::Lang::En => {
                        format!("subfolder \"{folder}\" ({})", theme.explanation_lang(lang))
                    }
                });
            }
        }
        return build_choice(
            dest,
            Method::Rule,
            match lang {
                crate::i18n::Lang::Fr => {
                    format!("règle « {} » : {}", target.name, criteria)
                }
                crate::i18n::Lang::En => {
                    format!("rule \"{}\" : {}", target.name, criteria)
                }
            },
            preuves,
            false,
        );
    }

    // Correspondance générique : dossier compatible avec la nature réelle, puis extension.
    let generic_match = settings.targets.iter().find(|t| {
        t.enabled
            && t.kind != FolderKind::Divers
            && !t.has_explicit_criteria()
            && t.accepts(kind)
            && (t.extensions.is_empty() || t.extension_matches(ext))
    });
    let generic_by_kind = if generic_match.is_none() {
        settings.targets.iter().find(|t| {
            t.enabled
                && t.kind != FolderKind::Divers
                && !t.has_explicit_criteria()
                && t.accepts(kind)
        })
    } else {
        None
    };
    let generic = generic_match.or(generic_by_kind);

    // 5) Aucune IA : un cas ambigu suit directement l'heuristique puis le repli.
    // Premier segment historique : type réel.
    let first = match lang {
        crate::i18n::Lang::Fr => format!("type réel {type_label}"),
        crate::i18n::Lang::En => format!("real type {type_label}"),
    };
    let theme_reasons = if theme.reasons.is_empty() {
        tr("aucun mot-clé reconnu", "no keyword recognized").to_string()
    } else {
        theme.reasons.join(", ")
    };

    // 6) Heuristique de contenu / nature réelle.
    if let Some(target) = generic {
        let mut dest = target.path.clone();
        let matched_by_ext = generic_match.is_some();
        let mut preuves = vec![first];
        let mut ext_part = if matched_by_ext {
            if ext.is_empty() {
                match lang {
                    crate::i18n::Lang::Fr => format!(
                        "sans extension, dossier « {} » accepte ce type",
                        target.name
                    ),
                    crate::i18n::Lang::En => {
                        format!("no extension, folder \"{}\" accepts this type", target.name)
                    }
                }
            } else {
                match lang {
                    crate::i18n::Lang::Fr => format!(
                        "extension .{ext} correspondant au dossier « {} »",
                        target.name
                    ),
                    crate::i18n::Lang::En => {
                        format!("extension .{ext} matching folder \"{}\"", target.name)
                    }
                }
            }
        } else {
            match lang {
                crate::i18n::Lang::Fr => format!(
                    "aucune correspondance d'extension fiable, orienté par nature réelle vers « {} »",
                    target.name
                ),
                crate::i18n::Lang::En => format!(
                    "no reliable extension match, routed by real type to \"{}\"",
                    target.name
                ),
            }
        };
        if let Some(mismatch) = &detected.extension_mismatch {
            ext_part.push_str(&format!(" ({mismatch})"));
        }
        preuves.push(ext_part);

        let mut raison_fr = match lang {
            crate::i18n::Lang::Fr => format!("par nature {type_label} → {}", target.name),
            crate::i18n::Lang::En => format!("by type {type_label} → {}", target.name),
        };
        let mut a_verifier = false;
        if target.subfolders && target.kind == FolderKind::Documents {
            if let Some(folder) = theme.folder {
                dest.push(folder);
                preuves.push(match lang {
                    crate::i18n::Lang::Fr => format!(
                        "sous-dossier « {folder} » : {}",
                        theme.explanation_lang(lang)
                    ),
                    crate::i18n::Lang::En => {
                        format!("subfolder \"{folder}\": {}", theme.explanation_lang(lang))
                    }
                });
                raison_fr = match lang {
                    crate::i18n::Lang::Fr => {
                        format!("le texte parle de {folder} → {}", target.name)
                    }
                    crate::i18n::Lang::En => {
                        format!("the text is about {folder} → {}", target.name)
                    }
                };
                a_verifier = theme.ambiguous;
            } else if theme.ambiguous && settings.fallback_mode == FallbackMode::Unsorted {
                // Aucun thème fiable et repli configuré vers le dossier non trié.
                let preuves = vec![
                    preuves[0].clone(),
                    match lang {
                        crate::i18n::Lang::Fr => {
                            format!("document sans thème fiable ({theme_reasons})")
                        }
                        crate::i18n::Lang::En => {
                            format!("document with no reliable theme ({theme_reasons})")
                        }
                    },
                ];
                return fallback_choice(settings, &type_label, preuves);
            } else {
                dest.push("Divers");
                preuves.push(match lang {
                    crate::i18n::Lang::Fr => {
                        format!("thème non identifié ({theme_reasons}) → sous-dossier « Divers »")
                    }
                    crate::i18n::Lang::En => {
                        format!("unidentified theme ({theme_reasons}) → subfolder \"Misc\"")
                    }
                });
                a_verifier = true;
            }
        }
        return build_choice(dest, Method::Analysis, raison_fr, preuves, a_verifier);
    }

    // 7) Repli : dossier « Divers » ou dossier non trié, selon la configuration.
    let second = match (kind, lang) {
        (FileKind::Document, crate::i18n::Lang::Fr) => {
            format!("document sans thème fiable ({theme_reasons})")
        }
        (FileKind::Document, crate::i18n::Lang::En) => {
            format!("document with no reliable theme ({theme_reasons})")
        }
        (FileKind::Other, crate::i18n::Lang::Fr) => {
            "aucune règle ni correspondance pour ce contenu".to_string()
        }
        (FileKind::Other, crate::i18n::Lang::En) => "no rule or match for this content".to_string(),
        (_, crate::i18n::Lang::Fr) => {
            "aucun dossier cible activé n'accepte ce type de contenu".to_string()
        }
        (_, crate::i18n::Lang::En) => {
            "no enabled target folder accepts this content type".to_string()
        }
    };
    fallback_choice(settings, &type_label, vec![first, second])
}

pub(super) fn fallback_choice(
    settings: &Settings,
    type_label: &str,
    mut preuves: Vec<String>,
) -> PlanChoice {
    let lang = settings.lang;
    if settings.fallback_mode == FallbackMode::Divers {
        if let Some(divers) = settings.divers_target() {
            preuves.push(match lang {
                crate::i18n::Lang::Fr => format!("→ repli dans « {} »", divers.name),
                crate::i18n::Lang::En => format!("→ fallback into \"{}\"", divers.name),
            });
            return build_choice(
                divers.path.clone(),
                Method::Analysis,
                match lang {
                    crate::i18n::Lang::Fr => {
                        format!("par nature {type_label} → {}", divers.name)
                    }
                    crate::i18n::Lang::En => {
                        format!("by type {type_label} → {}", divers.name)
                    }
                },
                preuves,
                true,
            );
        }
    }
    preuves.push(
        lang.tr(
            "→ repli dans le dossier non trié",
            "→ fallback into the unsorted folder",
        )
        .to_string(),
    );
    build_choice(
        settings.unsorted_folder.clone(),
        Method::Analysis,
        match lang {
            crate::i18n::Lang::Fr => format!("par nature {type_label} → dossier non trié"),
            crate::i18n::Lang::En => format!("by type {type_label} → unsorted folder"),
        },
        preuves,
        true,
    )
}
