use super::widgets::*;
use super::*;
use crate::detector::extension_kind_mime;
use crate::model::FileKind;

impl ColdSortApp {
    // ------------------------------------------------------------------ règles

    pub(super) fn render_regles_content(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::label(ui, self.tr("règles", "rules"), 26.0, ui::TEXT);
                ui.add_space(1.0);
                ui::label(
                    ui,
                    self.tr(
                        "dossiers cibles · l'ordre de la liste est la priorité : la première règle qui correspond gagne",
                        "target folders · list order is priority: the first matching rule wins",
                    ),
                    11.5,
                    ui::MUTED,
                );
            });
        });
        ui.add_space(14.0);
        let col_w = ui.available_width().min(940.0);
        self.render_config_targets(ui, col_w);
        ui.add_space(14.0);
        self.render_rule_test(ui, col_w);
    }

    pub(super) fn render_config_targets(&mut self, ui: &mut Ui, col_w: f32) {
        let inner_w = col_w - 32.0;
        let mut add_clicked = false;
        let mut action: Option<TargetAction> = None;
        let total = self.settings.targets.len();
        let lang = self.lang();
        let warnings = global_warnings(&self.settings, lang);
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui::section_title(ui, self.tr("dossiers cibles", "target folders"));
                ui.add_space(2.0);
                ui::chip(ui, &total.to_string(), ui::MUTED);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::button_small(ui, self.tr("+ ajouter", "+ add"), BtnKind::Secondary).clicked()
                    {
                        add_clicked = true;
                    }
                });
            });
            ui.add_space(8.0);
            for (idx, target) in self.settings.targets.iter().enumerate() {
                if let Some(a) = render_target_row(ui, idx, target, total, lang) {
                    action = Some(a);
                }
                // Avertissements propres à la cible, juste sous sa ligne dans la carte.
                let own = target_row_warnings(&self.settings, idx, target, lang);
                for w in &own {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui::label(ui, "[attention]", 10.5, ui::TEXT);
                        ui.add(egui::Label::new(ui::mono(w, 10.5, ui::TEXT_SOFT)).wrap());
                    });
                }
                if !own.is_empty() {
                    ui.add_space(4.0);
                }
            }
            if total == 0 {
                ui::label(
                    ui,
                    self.tr(
                        "aucun dossier cible · ajoutez-en un pour commencer",
                        "no target folder · add one to get started",
                    ),
                    11.5,
                    ui::MUTED,
                );
            }
            ui.add_space(8.0);
            ui::label(
                ui,
                self.tr(
                    "les règles avec mots-clés, type MIME ou taille (testées en premier) passent avant les extensions · réordonnez avec monter / descendre",
                    "rules with keywords, MIME type or size (tested first) come before extensions · reorder with up / down",
                ),
                10.0,
                ui::MUTED,
            );
        });
        if !warnings.is_empty() {
            ui.add_space(8.0);
            for w in &warnings {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui::label(ui, "[attention]", 11.0, ui::TEXT);
                    ui.add(egui::Label::new(ui::mono(w, 11.0, ui::TEXT_SOFT)).wrap());
                });
            }
        }

        if add_clicked {
            self.open_target_editor(None);
        } else if let Some(act) = action {
            match act {
                TargetAction::Edit(i) => self.open_target_editor(Some(i)),
                TargetAction::MoveUp(i) => {
                    if i > 0 && i < self.settings.targets.len() {
                        self.settings.targets.swap(i - 1, i);
                        self.mark_dirty();
                        self.sync_runtime();
                    }
                }
                TargetAction::MoveDown(i) => {
                    if i + 1 < self.settings.targets.len() {
                        self.settings.targets.swap(i, i + 1);
                        self.mark_dirty();
                        self.sync_runtime();
                    }
                }
            }
        }
    }

    pub(super) fn render_rule_test(&mut self, ui: &mut Ui, col_w: f32) {
        let inner_w = col_w - 32.0;
        ui::card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui::section_title(ui, self.tr("tester une règle", "test a rule"));
            ui.add_space(4.0);
            ui::label(
                ui,
                self.tr(
                    "test sur le nom seul — le tri réel lit aussi le contenu du fichier",
                    "name-only test: real sorting also reads the file content",
                ),
                11.5,
                ui::TEXT_SOFT,
            );
            ui.add_space(8.0);
            ui::text_input(
                ui,
                &mut self.rule_test_name,
                "facture_edf_janvier.pdf",
                inner_w,
            );
            ui.add_space(4.0);
            ui::label(
                ui,
                self.tr(
                    "saisissez un nom de fichier complet, extension comprise (ex. facture_edf.pdf) · rien n'est déplacé ni enregistré",
                    "type a full file name including its extension (e.g. facture_edf.pdf) · nothing is moved or saved",
                ),
                10.0,
                ui::MUTED,
            );
            let typed = self.rule_test_name.trim().to_string();
            if typed.is_empty() {
                return;
            }
            ui.add_space(8.0);
            ui::hsep(ui, inner_w);
            ui.add_space(8.0);
            let test = name_only_test(&self.settings, &typed);
            let Some((kind, mime)) = test.detected else {
                ui::label(
                    ui,
                    self.tr(
                        "[attention] extension absente ou inconnue — indiquez un nom complet avec son extension (ex. rapport.pdf) : le type réel n'est pas déductible",
                        "[attention] missing or unknown extension: give a full name with its extension (e.g. report.pdf); the real type cannot be deduced",
                    ),
                    11.0,
                    ui::TEXT_SOFT,
                );
                return;
            };
            ui::label(
                ui,
                &match self.lang() {
                    crate::i18n::Lang::Fr => format!(
                        "type déduit de l'extension .{} : {} · {}",
                        test.ext,
                        kind.label_fr(),
                        mime
                    ),
                    crate::i18n::Lang::En => format!(
                        "type deduced from extension .{}: {} · {}",
                        test.ext,
                        kind.label(self.lang()),
                        mime
                    ),
                },
                11.0,
                ui::TEXT_SOFT,
            );
            ui.add_space(4.0);
            let Some(w) = test.winner else {
                return;
            };
            let target = w.target.and_then(|i| self.settings.targets.get(i));
            let tname = target.map(|t| t.name.as_str()).unwrap_or("?");
            let lang = self.lang();
            let (line, detail): (String, &'static str) = match (w.role, lang) {
                (NameRole::Explicit, crate::i18n::Lang::Fr) => (
                    format!("règle gagnante : « {tname} » — testée en premier"),
                    "règle explicite : tous ses critères (hors taille) correspondent au nom",
                ),
                (NameRole::Explicit, crate::i18n::Lang::En) => (
                    format!("winning rule: \"{tname}\" (tested first)"),
                    "explicit rule: all its criteria (except size) match the name",
                ),
                (NameRole::SizeUndetermined, crate::i18n::Lang::Fr) => (
                    format!(
                        "règle « {tname} » : correspond au nom mais filtre par taille — non vérifiable ici"
                    ),
                    "taille non vérifiable sur le nom seul : selon la taille réelle du fichier, cette règle gagne ou la suivante l'emporte",
                ),
                (NameRole::SizeUndetermined, crate::i18n::Lang::En) => (
                    format!(
                        "rule \"{tname}\": matches the name but filters by size, not verifiable here"
                    ),
                    "size cannot be checked from the name alone: depending on the real file size, this rule wins or the next one does",
                ),
                (NameRole::ByExtension, crate::i18n::Lang::Fr) => (
                    format!("règle gagnante : « {tname} » — par extension"),
                    "aucune règle explicite ne correspond au nom",
                ),
                (NameRole::ByExtension, crate::i18n::Lang::En) => (
                    format!("winning rule: \"{tname}\" (by extension)"),
                    "no explicit rule matches the name",
                ),
                (NameRole::ByKind, crate::i18n::Lang::Fr) => (
                    format!("règle gagnante : « {tname} » — par type accepté"),
                    "ce dossier n'impose pas d'extension",
                ),
                (NameRole::ByKind, crate::i18n::Lang::En) => (
                    format!("winning rule: \"{tname}\" (by accepted type)"),
                    "this folder requires no specific extension",
                ),
                (NameRole::ByKindFallback, crate::i18n::Lang::Fr) => (
                    format!("règle gagnante : « {tname} » — par type accepté"),
                    "aucune extension ne correspond, orienté par la nature réelle du fichier",
                ),
                (NameRole::ByKindFallback, crate::i18n::Lang::En) => (
                    format!("winning rule: \"{tname}\" (by accepted type)"),
                    "no extension matches; routed by the real nature of the file",
                ),
                (NameRole::DiversFallback, crate::i18n::Lang::Fr) => (
                    format!("repli : « {tname} » (dossier Divers)"),
                    "aucune règle ne correspond au nom — repli « dossier Divers » configuré dans l'écran réglages",
                ),
                (NameRole::DiversFallback, crate::i18n::Lang::En) => (
                    format!("fallback: \"{tname}\" (Misc folder)"),
                    "no rule matches the name: \"Misc folder\" fallback set in Settings",
                ),
                (NameRole::Unsorted, crate::i18n::Lang::Fr) => (
                    "repli : dossier non trié".to_string(),
                    "aucune règle ne correspond au nom — repli « dossier non trié » configuré dans l'écran réglages",
                ),
                (NameRole::Unsorted, crate::i18n::Lang::En) => (
                    "fallback: unsorted folder".to_string(),
                    "no rule matches the name: \"unsorted folder\" fallback set in Settings",
                ),
            };
            ui::label(ui, &line, 12.0, ui::TEXT);
            ui::label(ui, detail, 10.5, ui::MUTED);
            ui.add_space(4.0);
            let mut note = self.tr(
                "non évaluables dans ce test : taille du fichier et contenu du fichier (texte extrait) — seuls le nom et l'extension sont lus",
                "not testable here: file size and file content (extracted text); only the name and extension are read",
            ).to_string();
            if let Some(t) = target {
                if t.min_size_mb > 0.0 || t.max_size_mb > 0.0 {
                    note.push_str(self.tr(" · cette règle filtre aussi par taille", " · this rule also filters by size"));
                }
                if !t.keywords.is_empty() {
                    note.push_str(self.tr(" · ses mots-clés ne sont vérifiés que dans le nom", " · its keywords are only checked in the name"));
                }
            }
            ui.add(egui::Label::new(ui::mono(&note, 10.0, ui::MUTED)).wrap());
        });
    }
}

// ------------------------------------------------------------------ logique pure (testable)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NameRole {
    Explicit,
    SizeUndetermined,
    ByExtension,
    ByKind,
    ByKindFallback,
    DiversFallback,
    Unsorted,
}

struct NameWinner {
    target: Option<usize>,
    role: NameRole,
}

struct NameOnlyTest {
    ext: String,
    /// Nature et MIME déduits de l'extension seule (aucun octet lu).
    detected: Option<(FileKind, &'static str)>,
    winner: Option<NameWinner>,
}

/// Rejoue l'ordre de `plan_choice` sur le seul nom : règles explicites, puis
/// correspondance par nature + extension, puis repli. Ne lit aucun fichier.
fn name_only_test(settings: &Settings, filename: &str) -> NameOnlyTest {
    let trimmed = filename.trim();
    let ext = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let detected = extension_kind_mime(&ext);
    let Some((kind, mime)) = detected else {
        return NameOnlyTest {
            ext,
            detected: None,
            winner: None,
        };
    };
    // 1) règles explicites dans l'ordre de la liste (comme plan_choice). La
    // taille réelle est inconnue : on sonde avec min_size_mb (0 sans borne
    // basse) uniquement pour vérifier les autres critères. Si une règle qui
    // correspond au nom filtre aussi par taille, on ne la déclare pas gagnante.
    for (i, t) in settings.targets.iter().enumerate() {
        if t.has_explicit_criteria()
            && t.accepts(kind)
            && t.matches_conditions(&ext, mime, t.min_size_mb, trimmed)
        {
            let role = if t.min_size_mb > 0.0 || t.max_size_mb > 0.0 {
                NameRole::SizeUndetermined
            } else {
                NameRole::Explicit
            };
            return NameOnlyTest {
                ext,
                detected,
                winner: Some(NameWinner {
                    target: Some(i),
                    role,
                }),
            };
        }
    }
    // 2) correspondance générique, en deux passes distinctes comme planning.rs :
    // d'abord celle qui tient compte de l'extension (ou d'un dossier sans
    // extension imposée), puis seulement si aucune n'a été trouvée, celle qui
    // n'exige qu'un dossier acceptant la nature réelle.
    let generic_match = settings.targets.iter().enumerate().find(|(_, t)| {
        t.enabled
            && t.kind != FolderKind::Divers
            && !t.has_explicit_criteria()
            && t.accepts(kind)
            && (t.extensions.is_empty() || t.extension_matches(&ext))
    });
    if let Some((i, t)) = generic_match {
        let role = if t.extensions.is_empty() {
            NameRole::ByKind
        } else {
            NameRole::ByExtension
        };
        return NameOnlyTest {
            ext,
            detected,
            winner: Some(NameWinner {
                target: Some(i),
                role,
            }),
        };
    }
    let generic_by_kind = settings.targets.iter().enumerate().find(|(_, t)| {
        t.enabled && t.kind != FolderKind::Divers && !t.has_explicit_criteria() && t.accepts(kind)
    });
    if let Some((i, _)) = generic_by_kind {
        return NameOnlyTest {
            ext,
            detected,
            winner: Some(NameWinner {
                target: Some(i),
                role: NameRole::ByKindFallback,
            }),
        };
    }
    // 3) repli.
    if settings.fallback_mode == FallbackMode::Divers {
        if let Some(i) = settings
            .targets
            .iter()
            .position(|t| t.enabled && t.kind == FolderKind::Divers)
        {
            return NameOnlyTest {
                ext,
                detected,
                winner: Some(NameWinner {
                    target: Some(i),
                    role: NameRole::DiversFallback,
                }),
            };
        }
    }
    NameOnlyTest {
        ext,
        detected,
        winner: Some(NameWinner {
            target: None,
            role: NameRole::Unsorted,
        }),
    }
}

/// Avertissements non bloquants d'une cible seule (type/extensions, sous-dossiers,
/// bornes de taille) — partagés entre la liste et l'éditeur de cible.
pub(super) fn local_target_warnings(t: &TargetFolder) -> Vec<String> {
    local_target_warnings_lang(t, crate::i18n::Lang::Fr)
}

pub(super) fn local_target_warnings_lang(t: &TargetFolder, lang: crate::i18n::Lang) -> Vec<String> {
    use crate::i18n::Lang;
    let mut out: Vec<String> = Vec::new();
    let name = if t.name.trim().is_empty() {
        lang.tr("dossier cible", "target folder").to_string()
    } else {
        format!("« {} »", t.name.trim())
    };
    let bad: Vec<String> = t
        .extensions
        .iter()
        .filter_map(|ext| {
            extension_kind_mime(ext).and_then(|(kind, _)| {
                if t.kind.accepts(kind) {
                    None
                } else {
                    Some(format!(".{ext} ({})", kind.label(lang)))
                }
            })
        })
        .collect();
    if !bad.is_empty() {
        out.push(match lang {
            Lang::Fr => format!(
                "{name} ({}) : incohérence entre le type et les extensions — {} ne correspond(ent) pas à ce type",
                t.kind.label(lang),
                bad.join(", ")
            ),
            Lang::En => format!(
                "{name} ({}) : mismatch between type and extensions: {} does not belong to this type",
                t.kind.label(lang),
                bad.join(", ")
            ),
        });
    }
    if t.subfolders && t.kind != FolderKind::Documents {
        out.push(match lang {
            Lang::Fr => format!(
                "{name} ({}) : sous-dossiers par thème ignorés — le moteur ne les crée que pour le type documents",
                t.kind.label(lang)
            ),
            Lang::En => format!(
                "{name} ({}) : themed subfolders ignored; the engine creates them only for documents",
                t.kind.label(lang)
            ),
        });
    }
    if t.min_size_mb > 0.0 && t.max_size_mb > 0.0 && t.min_size_mb > t.max_size_mb {
        out.push(match lang {
            Lang::Fr => format!("{name} : taille minimale supérieure à la taille maximale"),
            Lang::En => format!("{name}: minimum size larger than maximum size"),
        });
    }
    out
}

/// Avertissements propres à une cible (affichés sous sa ligne dans la carte).
fn target_row_warnings(
    settings: &Settings,
    i: usize,
    t: &TargetFolder,
    lang: crate::i18n::Lang,
) -> Vec<String> {
    use crate::i18n::Lang;
    let mut out: Vec<String> = Vec::new();
    let name = if t.name.trim().is_empty() {
        match lang {
            Lang::Fr => format!("dossier cible n°{}", i + 1),
            Lang::En => format!("target folder #{}", i + 1),
        }
    } else {
        format!("« {} »", t.name.trim())
    };
    if t.name.trim().is_empty() || t.path.to_string_lossy().trim().is_empty() {
        out.push(match lang {
            Lang::Fr => {
                format!("{name} sans nom ou sans chemin : cible vide, désactivée et ignorée")
            }
            Lang::En => {
                format!("{name} has no name or path: empty target, disabled and ignored")
            }
        });
    }
    out.extend(local_target_warnings_lang(t, lang));
    if !t.enabled && t.kind == FolderKind::Divers && settings.fallback_mode == FallbackMode::Divers
    {
        out.push(match lang {
            Lang::Fr => format!(
                "{name} est désactivé alors qu'il reçoit le repli « dossier Divers » — les fichiers sans règle iront dans le dossier non trié"
            ),
            Lang::En => format!(
                "{name} is disabled while receiving the \"Misc folder\" fallback: files without a rule will go to the unsorted folder"
            ),
        });
    }
    out
}

/// Avertissements globaux (repli sans cible appropriée), affichés sous la carte.
fn global_warnings(settings: &Settings, lang: crate::i18n::Lang) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if settings.fallback_mode == FallbackMode::Divers && settings.divers_target().is_none() {
        let any_divers = settings
            .targets
            .iter()
            .any(|t| t.kind == FolderKind::Divers);
        if !any_divers {
            out.push(
                lang.tr(
                    "repli « dossier Divers » sélectionné mais aucun dossier cible de type divers n'existe — le repli tombe dans le dossier non trié",
                    "\"Misc folder\" fallback selected but no misc target folder exists: the fallback goes to the unsorted folder",
                )
                .to_string(),
            );
        }
    }
    out
}

/// Tous les avertissements (par cible puis globaux), pour les tests et usages agrégés.
#[cfg(test)]
fn target_warnings(settings: &Settings) -> Vec<String> {
    target_warnings_lang(settings, crate::i18n::Lang::Fr)
}

#[cfg(test)]
fn target_warnings_lang(settings: &Settings, lang: crate::i18n::Lang) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (i, t) in settings.targets.iter().enumerate() {
        out.extend(target_row_warnings(settings, i, t, lang));
    }
    out.extend(global_warnings(settings, lang));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_avec_regle_explicite() -> Settings {
        let mut s = Settings::default_for(PathBuf::from("C:/Users/Teo/Downloads"));
        let mut factures = TargetFolder::new(
            "Factures EDF",
            PathBuf::from("C:/Users/Teo/Downloads/ColdSort/Documents/Factures"),
            FolderKind::Documents,
        );
        factures.keywords = vec!["facture".into(), "edf".into()];
        s.targets.insert(0, factures);
        s
    }

    #[test]
    fn test_sur_le_nom_seul_designe_la_regle_gagnante() {
        let s = settings_avec_regle_explicite();
        let t = name_only_test(&s, "facture_edf_janvier.pdf");
        assert_eq!(t.detected.map(|(k, _)| k), Some(FileKind::Document));
        let w = t.winner.expect("gagnant");
        assert_eq!(w.role, NameRole::Explicit);
        assert_eq!(w.target, Some(0));

        let t = name_only_test(&s, "photo_vacances.jpg");
        let w = t.winner.expect("gagnant");
        assert_eq!(w.role, NameRole::ByExtension);
        assert_eq!(s.targets[w.target.expect("cible")].name, "Images");

        // Deuxième passe generic_by_kind du moteur (extension absente des listes).
        for (name, expected) in [
            ("rapport.ps", "Documents"),
            ("lib.jar", "Archives"),
            ("clip.ogv", "Vidéos"),
        ] {
            let t = name_only_test(&s, name);
            let w = t.winner.expect("gagnant");
            assert_eq!(w.role, NameRole::ByKindFallback, "{name}");
            assert_eq!(s.targets[w.target.expect("cible")].name, expected, "{name}");
        }

        let t = name_only_test(&s, "inconnu.xyz");
        assert!(t.detected.is_none());
        assert!(t.winner.is_none());
    }

    #[test]
    fn regle_a_taille_non_declaree_gagnante() {
        let mut s = Settings::default_for(PathBuf::from("C:/Users/Teo/Downloads"));
        let mut grosses =
            TargetFolder::new("Grosses vidéos", PathBuf::from("X"), FolderKind::Videos);
        grosses.extensions = vec!["mp4".into()];
        grosses.max_size_mb = 50.0;
        s.targets.insert(0, grosses);
        let t = name_only_test(&s, "film.mp4");
        let w = t.winner.expect("candidat");
        assert_eq!(w.role, NameRole::SizeUndetermined);
        assert_eq!(w.target, Some(0));
        // Sans borne de taille, la règle n'est plus explicite : elle gagne
        // par correspondance d'extension (dossier de type vidéos).
        s.targets[0].max_size_mb = 0.0;
        let t = name_only_test(&s, "film.mp4");
        assert_eq!(t.winner.expect("gagnant").role, NameRole::ByExtension);
    }

    #[test]
    fn avertissements_de_configuration() {
        let mut s = Settings::default_for(PathBuf::from("C:/Users/Teo/Downloads"));
        assert!(target_warnings(&s).is_empty());

        // incohérence type/extensions : chaque extension fautive est listée
        s.targets[1].extensions.push("pdf".into());
        s.targets[1].extensions.push("exe".into());
        let w = target_warnings(&s);
        let incoh = w
            .iter()
            .find(|w| w.contains("incohérence"))
            .expect("incohérence");
        assert!(incoh.contains(".pdf") && incoh.contains(".exe"));
        // sous-dossiers hors documents
        s.targets[1].subfolders = true;
        assert!(target_warnings(&s)
            .iter()
            .any(|w| w.contains("sous-dossiers")));
        // repli Divers désactivé
        if let Some(divers) = s.targets.iter_mut().find(|t| t.kind == FolderKind::Divers) {
            divers.enabled = false;
        }
        s.fallback_mode = FallbackMode::Divers;
        assert!(target_warnings(&s).iter().any(|w| w.contains("repli")));
        // cible vide
        s.targets.push(TargetFolder::default());
        assert!(target_warnings(&s).iter().any(|w| w.contains("cible vide")));
        // bornes incohérentes
        s.targets[0].min_size_mb = 10.0;
        s.targets[0].max_size_mb = 2.0;
        assert!(target_warnings(&s)
            .iter()
            .any(|w| w.contains("taille minimale")));
    }
}
