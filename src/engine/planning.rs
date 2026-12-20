//! Choix de destination : règles explicites, IA locale, heuristiques et repli.

use super::*;

fn explicit_criteria_text(t: &TargetFolder) -> String {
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
            parts.push(format!(
                "mots-clés {} (+{})",
                shown.join(", "),
                t.keywords.len() - 4
            ));
        } else {
            parts.push(format!("mots-clés {}", shown.join(", ")));
        }
    }
    if !t.mime_types.is_empty() {
        parts.push(format!(
            "types MIME {}",
            t.mime_types
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if t.min_size_mb > 0.0 {
        parts.push(format!("taille ≥ {} Mo", fmt_mb(t.min_size_mb)));
    }
    if t.max_size_mb > 0.0 {
        parts.push(format!("taille ≤ {} Mo", fmt_mb(t.max_size_mb)));
    }
    parts.join(", ")
}

fn fmt_mb(v: f64) -> String {
    if (v.fract()).abs() < f64::EPSILON {
        format!("{v:.0}")
    } else {
        format!("{v:.1}").replace('.', ",")
    }
}

fn count_other_image_targets(settings: &Settings) -> usize {
    settings
        .targets
        .iter()
        .filter(|t| {
            t.enabled && t.kind == FolderKind::Images && !t.name.eq_ignore_ascii_case("Images")
        })
        .count()
}

pub(super) fn plan_choice(
    settings: &Settings,
    ai: Option<&OllamaClient>,
    path: &Path,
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
    let type_label = detected.type_label();

    // 4) Règles explicites (mots-clés, MIME, taille) : toujours prioritaires, dans l'ordre de la liste.
    if let Some(target) = settings.targets.iter().find(|t| {
        t.has_explicit_criteria()
            && t.accepts(kind)
            && t.matches_conditions(ext, &detected.mime, size_mb, &raw_haystack)
    }) {
        let mut dest = target.path.clone();
        let mut sub_note = String::new();
        if target.subfolders && target.kind == FolderKind::Documents {
            if let Some(folder) = theme.folder {
                dest.push(folder);
                sub_note = format!(" · sous-dossier « {folder} » ({})", theme.explanation());
            }
        }
        let explanation = format!(
            "règle explicite « {} » : {} · type réel {}{}",
            target.name,
            explicit_criteria_text(target),
            type_label,
            sub_note
        );
        return PlanChoice {
            dest_dir: dest,
            method: Method::Rule,
            explanation,
        };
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

    // 5) L'IA locale n'est appelée que si le résultat est réellement ambigu.
    let mut ai_failure: Option<String> = None;
    let ambiguous = match kind {
        FileKind::Document => theme.ambiguous || generic.is_none(),
        FileKind::Other => true,
        FileKind::Image => generic.is_none() || count_other_image_targets(settings) > 0,
        _ => generic.is_none(),
    };

    if ambiguous {
        if let Some(client) = ai {
            let categories: Vec<&TargetFolder> = settings
                .ai_candidates(kind)
                .into_iter()
                .filter(|t| {
                    t.kind != FolderKind::Divers || settings.fallback_mode == FallbackMode::Divers
                })
                .collect();
            if !categories.is_empty() {
                let req = AiClassifyRequest {
                    filename: file_name.to_string(),
                    extension: ext.to_string(),
                    real_kind: type_label.clone(),
                    mime: detected.mime.clone(),
                    text_excerpt: text.unwrap_or("").chars().take(1400).collect(),
                    categories: categories
                        .iter()
                        .map(|t| (t.name.clone(), t.kind.label_fr().to_string()))
                        .collect(),
                    image_png_base64: if kind == FileKind::Image {
                        make_thumbnail_base64(path)
                    } else {
                        None
                    },
                };
                match client.classify(&req) {
                    Ok(decision) => {
                        let wanted = normalize_text(&decision.category);
                        if let Some(target) = categories.iter().find(|t| {
                            normalize_text(&t.name) == wanted
                                || t.name.eq_ignore_ascii_case(decision.category.trim())
                        }) {
                            let conf =
                                (decision.confidence * 100.0).round().clamp(0.0, 100.0) as i32;
                            let mut explanation = format!(
                                "IA locale « {} » : catégorie « {} » (confiance {} %)",
                                client.model(),
                                target.name,
                                conf
                            );
                            if !decision.reason.is_empty() {
                                explanation.push_str(&format!(" — {}", decision.reason));
                            }
                            explanation.push_str(&format!(" · type réel {type_label}"));
                            return PlanChoice {
                                dest_dir: target.path.clone(),
                                method: Method::Ai,
                                explanation,
                            };
                        }
                        ai_failure = Some(format!(
                            "réponse IA hors liste (« {} »)",
                            crate::model::truncate_chars(decision.category.trim(), 40)
                        ));
                    }
                    Err(e) => {
                        ai_failure = Some(format!(
                            "IA indisponible ({})",
                            crate::model::truncate_chars(&e, 110)
                        ));
                    }
                }
            }
        }
    }

    let prefix = match &ai_failure {
        Some(f) => format!("{f} → heuristique : "),
        None => String::new(),
    };

    // 6) Heuristique de contenu / nature réelle.
    if let Some(target) = generic {
        let mut dest = target.path.clone();
        let matched_by_ext = generic_match.is_some();
        let mut explanation = format!("{prefix}type réel {type_label} · ");

        if matched_by_ext {
            if ext.is_empty() {
                explanation.push_str(&format!(
                    "sans extension, dossier « {} » accepte ce type",
                    target.name
                ));
            } else {
                explanation.push_str(&format!(
                    "extension .{ext} correspondant au dossier « {} »",
                    target.name
                ));
            }
        } else {
            explanation.push_str(&format!(
                "aucune correspondance d'extension fiable, orienté par nature réelle vers « {} »",
                target.name
            ));
        }
        if let Some(mismatch) = &detected.extension_mismatch {
            explanation.push_str(&format!(" ({mismatch})"));
        }

        if target.subfolders && target.kind == FolderKind::Documents {
            if let Some(folder) = theme.folder {
                dest.push(folder);
                explanation.push_str(&format!(
                    " · sous-dossier « {folder} » : {}",
                    theme.explanation()
                ));
            } else if theme.ambiguous && settings.fallback_mode == FallbackMode::Unsorted {
                // Aucun thème fiable et repli configuré vers le dossier non trié.
                let base = format!(
                    "{prefix}type réel {type_label} · document sans thème fiable ({})",
                    if theme.reasons.is_empty() {
                        "aucun mot-clé reconnu".to_string()
                    } else {
                        theme.reasons.join(", ")
                    }
                );
                return fallback_choice(settings, &base);
            } else {
                dest.push("Divers");
                explanation.push_str(&format!(
                    " · thème non identifié ({}) → sous-dossier « Divers »",
                    if theme.reasons.is_empty() {
                        "aucun mot-clé reconnu".to_string()
                    } else {
                        theme.reasons.join(", ")
                    }
                ));
            }
        }
        return PlanChoice {
            dest_dir: dest,
            method: Method::Analysis,
            explanation,
        };
    }

    // 7) Repli : dossier « Divers » ou dossier non trié, selon la configuration.
    let base = match kind {
        FileKind::Document => format!(
            "{prefix}type réel {type_label} · document sans thème fiable ({})",
            if theme.reasons.is_empty() { "aucun mot-clé reconnu".to_string() } else { theme.reasons.join(", ") }
        ),
        FileKind::Other => format!("{prefix}type réel {type_label} · aucune règle ni correspondance pour ce contenu"),
        _ => format!("{prefix}type réel {type_label} · aucun dossier cible activé n'accepte ce type de contenu"),
    };
    fallback_choice(settings, &base)
}

pub(super) fn fallback_choice(settings: &Settings, base: &str) -> PlanChoice {
    if settings.fallback_mode == FallbackMode::Divers {
        if let Some(divers) = settings.divers_target() {
            return PlanChoice {
                dest_dir: divers.path.clone(),
                method: Method::Analysis,
                explanation: format!("{base} → repli dans « {} »", divers.name),
            };
        }
    }
    PlanChoice {
        dest_dir: settings.unsorted_folder.clone(),
        method: Method::Analysis,
        explanation: format!("{base} → repli dans le dossier non trié"),
    }
}
