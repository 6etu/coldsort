//! Interface egui de ColdSort : tableau de bord, configuration, historique.

use crate::config::{default_data_dir, FallbackMode, FolderKind, Settings, TargetFolder};
use crate::demo::seed_demo;
use crate::engine::{
    count_pending, run_watcher, summary_message, worker_execute_plan, worker_run_job, worker_undo,
    Fingerprint, FrozenPlan, JobEvent, JobMode, PlannedMove, StopToken,
};
use crate::history::{export_json, History, HistoryEntry};
use crate::i18n::{format_bytes_lang, format_count_lang, format_int_lang, Lang};
use crate::model::{
    normalize_text, now_compact_string, tail_components, truncate_chars, Method, Stats, Status,
};
use crate::ui::{self, BtnKind, CheckState};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Area, CentralPanel, Color32, ComboBox, Context, Event, FontId,
    Frame, Id, Layout, Margin, Order, Rect, ScrollArea, Sense, Stroke, Ui, UserData,
    ViewportCommand, Window,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

const HEADER_H: f32 = 56.0;
const FOOTER_H: f32 = 28.0;
const PAGE_MARGIN: f32 = 32.0;
const MAX_CONTENT_W: f32 = 1320.0;
/// Taille de page du journal (le reste se charge via « afficher plus »).
const JOURNAL_PAGE: usize = 200;
/// Plafond d'affichage du journal : au-delà, on demande d'affiner les filtres.
const JOURNAL_PAGE_CAP: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Trier,
    Plan,
    Regles,
    Journal,
    Reglages,
}

impl Screen {
    /// Alias ASCII et anciens noms acceptés (`--screen`, `--screenshot`).
    pub fn parse(s: &str) -> Option<Self> {
        if let Some(screen) = Self::parse_en(s) {
            return Some(screen);
        }
        match s.trim().to_ascii_lowercase().as_str() {
            "trier" | "dashboard" | "accueil" => Some(Screen::Trier),
            "plan" => Some(Screen::Plan),
            "regles" | "règles" => Some(Screen::Regles),
            "journal" | "historique" | "history" => Some(Screen::Journal),
            "reglages" | "réglages" | "configuration" | "config" => Some(Screen::Reglages),
            _ => None,
        }
    }

    #[allow(dead_code)]
    fn label(self) -> &'static str {
        self.label_lang(Lang::Fr)
    }

    fn label_lang(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Screen::Trier, Lang::Fr) => "trier",
            (Screen::Trier, Lang::En) => "sort",
            (Screen::Plan, _) => "plan",
            (Screen::Regles, Lang::Fr) => "règles",
            (Screen::Regles, Lang::En) => "rules",
            (Screen::Journal, Lang::Fr) => "journal",
            (Screen::Journal, Lang::En) => "history",
            (Screen::Reglages, Lang::Fr) => "réglages",
            (Screen::Reglages, Lang::En) => "settings",
        }
    }

    /// Alias anglais acceptés par `--screen` / `--screenshot`.
    fn parse_en(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sort" => Some(Screen::Trier),
            "rules" => Some(Screen::Regles),
            "settings" => Some(Screen::Reglages),
            _ => None,
        }
    }

    fn index(self) -> usize {
        match self {
            Screen::Trier => 0,
            Screen::Plan => 1,
            Screen::Regles => 2,
            Screen::Journal => 3,
            Screen::Reglages => 4,
        }
    }
}

/// Taille minimale de la fenêtre (et des captures).
pub const WINDOW_MIN_SIZE: (f32, f32) = (1120.0, 700.0);
/// Taille par défaut de la fenêtre au lancement.
pub const WINDOW_DEFAULT_SIZE: (f32, f32) = (1360.0, 850.0);

/// Parse `--window-size <LxH>` ; borne la taille au minimum 1120×700.
pub fn parse_window_size(raw: &str) -> Result<(f32, f32), String> {
    let text = raw.trim().to_ascii_lowercase();
    let (w_raw, h_raw) = text
        .split_once('x')
        .ok_or_else(|| format!("taille invalide « {raw} » (format attendu : LxH, ex. 1280x800)"))?;
    let parse_dim = |s: &str, nom: &str| -> Result<f32, String> {
        let v: f32 = s
            .trim()
            .parse()
            .map_err(|_| format!("{nom} invalide dans « {raw} » (nombre attendu)"))?;
        if !v.is_finite() || v <= 0.0 {
            return Err(format!("{nom} invalide dans « {raw} » (positif attendu)"));
        }
        Ok(v)
    };
    let w = parse_dim(w_raw, "largeur")?;
    let h = parse_dim(h_raw, "hauteur")?;
    Ok((w.max(WINDOW_MIN_SIZE.0), h.max(WINDOW_MIN_SIZE.1)))
}

#[derive(Clone, Debug)]
pub struct AppOptions {
    pub demo: bool,
    pub initial_screen: Screen,
    pub screenshot: Option<(Screen, PathBuf)>,
    pub data_dir: Option<PathBuf>,
    pub window_size: (f32, f32),
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            demo: false,
            initial_screen: Screen::Trier,
            screenshot: None,
            data_dir: None,
            window_size: WINDOW_DEFAULT_SIZE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToastKind {
    Info,
    Success,
    Warn,
    Error,
}

struct Toast {
    text: String,
    kind: ToastKind,
    at: Instant,
}

struct ActiveJob {
    mode: JobMode,
    total: usize,
    done: usize,
    current: String,
    #[allow(dead_code)]
    started: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickerTarget {
    Watched,
    Unsorted,
    TargetEditorPath,
}

struct FolderPicker {
    target: PickerTarget,
    current: PathBuf,
    path_text: String,
    entries: Vec<PathBuf>,
    error: Option<String>,
}

impl FolderPicker {
    fn new(target: PickerTarget, start: &Path) -> Self {
        let mut current = start.to_path_buf();
        if !current.is_dir() {
            let mut found = None;
            for anc in start.ancestors().skip(1) {
                if anc.is_dir() {
                    found = Some(anc.to_path_buf());
                    break;
                }
            }
            current = found
                .or_else(|| dirs::home_dir().filter(|p| p.is_dir()))
                .unwrap_or_else(|| PathBuf::from("."));
        }
        let mut picker = Self {
            target,
            path_text: current.display().to_string(),
            current,
            entries: Vec::new(),
            error: None,
        };
        picker.refresh();
        picker
    }

    fn refresh(&mut self) {
        self.entries.clear();
        self.error = None;
        match fs::read_dir(&self.current) {
            Ok(rd) => {
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        self.entries.push(entry.path());
                    }
                }
                self.entries
                    .sort_by(|a, b| a.file_name().cmp(&b.file_name()));
            }
            Err(e) => self.error = Some(format!("lecture impossible : {e}")),
        }
    }

    fn navigate(&mut self, path: PathBuf, lang: Lang) {
        if path.is_dir() {
            self.current = path;
            self.path_text = self.current.display().to_string();
            self.refresh();
        } else {
            self.error = Some(match lang {
                Lang::Fr => format!("dossier introuvable : {}", path.display()),
                Lang::En => format!("folder not found: {}", path.display()),
            });
        }
    }
}

struct TargetEditor {
    index: Option<usize>,
    name: String,
    path_text: String,
    kind: FolderKind,
    extensions_text: String,
    keywords_text: String,
    mime_text: String,
    min_size_text: String,
    max_size_text: String,
    subfolders: bool,
    enabled: bool,
    advanced_open: bool,
    error: Option<String>,
}

impl TargetEditor {
    fn new(index: Option<usize>, target: &TargetFolder) -> Self {
        Self {
            index,
            name: target.name.clone(),
            path_text: target.path.display().to_string(),
            kind: target.kind,
            extensions_text: target.extensions.join(", "),
            keywords_text: target.keywords.join(", "),
            mime_text: target.mime_types.join(", "),
            min_size_text: if target.min_size_mb > 0.0 {
                fmt_mb(target.min_size_mb)
            } else {
                String::new()
            },
            max_size_text: if target.max_size_mb > 0.0 {
                fmt_mb(target.max_size_mb)
            } else {
                String::new()
            },
            subfolders: target.subfolders,
            enabled: target.enabled,
            // Si des réglages avancés existent déjà, ne pas les masquer repliés.
            advanced_open: !target.mime_types.is_empty()
                || target.min_size_mb > 0.0
                || target.max_size_mb > 0.0,
            error: None,
        }
    }

    fn build(&self) -> Result<TargetFolder, String> {
        self.build_lang(Lang::Fr)
    }

    fn build_lang(&self, lang: Lang) -> Result<TargetFolder, String> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Err(lang
                .tr(
                    "le nom du dossier cible est obligatoire",
                    "target folder name is required",
                )
                .into());
        }
        let path_text = self.path_text.trim().trim_matches('"').to_string();
        if path_text.is_empty() {
            return Err(lang
                .tr(
                    "le chemin du dossier cible est obligatoire",
                    "target folder path is required",
                )
                .into());
        }
        let (min_label, max_label) = match lang {
            Lang::Fr => ("taille minimale", "taille maximale"),
            Lang::En => ("minimum size", "maximum size"),
        };
        let min = parse_mb(&self.min_size_text, min_label, lang)?;
        let max = parse_mb(&self.max_size_text, max_label, lang)?;
        if max > 0.0 && min > max {
            return Err(lang
                .tr(
                    "la taille minimale ne peut pas dépasser la taille maximale",
                    "minimum size cannot exceed maximum size",
                )
                .into());
        }
        Ok(TargetFolder {
            name,
            path: PathBuf::from(path_text),
            kind: self.kind,
            extensions: split_list(&self.extensions_text)
                .into_iter()
                .map(|s| s.trim_start_matches('.').to_ascii_lowercase())
                .collect(),
            keywords: split_list(&self.keywords_text),
            mime_types: split_list(&self.mime_text)
                .into_iter()
                .map(|s| s.to_ascii_lowercase())
                .collect(),
            min_size_mb: min,
            max_size_mb: max,
            // Le moteur ne crée de sous-dossiers par thème que pour les documents.
            subfolders: self.subfolders && self.kind == FolderKind::Documents,
            enabled: self.enabled,
        })
    }
}

fn split_list(text: &str) -> Vec<String> {
    text.split([',', ';', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Vrai si le chemin existe, en passant par `api_path` (chemins longs Windows sûrs).
fn path_here(s: &str) -> bool {
    !s.is_empty() && crate::engine::api_path(Path::new(s)).exists()
}

fn parse_mb(text: &str, label: &str, lang: Lang) -> Result<f64, String> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Ok(0.0);
    }
    match t.parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
        _ => Err(match lang {
            Lang::Fr => {
                format!("{label} invalide : « {text} » (nombre positif attendu, 0 = illimité)")
            }
            Lang::En => {
                format!("{label} invalid: \"{text}\" (positive number expected, 0 = unlimited)")
            }
        }),
    }
}

fn fmt_mb(v: f64) -> String {
    crate::i18n::fmt_mb_lang(Lang::Fr, v)
}

struct ScreenshotRequest {
    #[allow(dead_code)]
    screen: Screen,
    path: PathBuf,
    started: Instant,
    requested: bool,
    requested_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RuntimeStatus {
    Active,
    Paused,
    Simulation,
}

impl RuntimeStatus {
    fn label(self) -> &'static str {
        self.label_lang(Lang::Fr)
    }

    fn label_lang(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (RuntimeStatus::Active, Lang::Fr) => "actif",
            (RuntimeStatus::Active, Lang::En) => "active",
            (RuntimeStatus::Paused, Lang::Fr) => "en pause",
            (RuntimeStatus::Paused, Lang::En) => "paused",
            (RuntimeStatus::Simulation, _) => "simulation",
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum DashAction {
    Analyze,
    OpenPlan,
}

/// Bloc résultat du dernier tri exécuté depuis le plan (écran trier).
#[derive(Clone, Debug, Default)]
struct SortResult {
    moved_ids: Vec<i64>,
    ignored: Vec<(String, String)>,
    errors: Vec<(String, String)>,
    not_processed: Vec<String>,
    stopped: bool,
    bytes_freed: u64,
    fatal: Option<String>,
}

/// Retour par fichier de la dernière annulation, affiché dans le journal.
#[derive(Clone, Debug, Default)]
struct UndoFeedback {
    restored: usize,
    failed: usize,
    successes: Vec<(i64, String)>,
    failures: Vec<(String, String)>,
    message: String,
}

#[derive(Clone, Debug)]
struct JournalFilterCache {
    revision: u64,
    query: String,
    method: Option<Method>,
    status: Option<Status>,
    indices: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
enum TargetAction {
    Edit(usize),
    MoveUp(usize),
    MoveDown(usize),
}

pub struct ColdSortApp {
    demo: bool,
    screen: Screen,

    settings: Settings,
    last_saved: Settings,
    config_path: PathBuf,
    data_dir: PathBuf,
    db_path: PathBuf,
    log_path: PathBuf,
    history: History,
    entries: Vec<HistoryEntry>,
    stats: Stats,
    pending: u64,
    demo_pending: u64,
    daily_counts: Vec<(String, u64)>,
    history_dirty: bool,

    active_job: Option<ActiveJob>,
    undo_running: bool,
    plan_in_progress: bool,
    /// Plan gelé construit par la dernière simulation (source de vérité de l'exécution).
    frozen_plan: Option<FrozenPlan>,
    /// Réglages instantanés au moment de l'analyse : toute modification rend le plan caduc.
    plan_built_from: Option<Settings>,
    /// Sources cochées dans l'écran plan (format natif de execute_plan).
    plan_selected: HashSet<PathBuf>,
    /// Lignes dont le détail des preuves est déplié.
    plan_expanded: HashSet<PathBuf>,
    /// Réglages au lancement de l'analyse en cours (snapshot du plan à venir).
    plan_request_settings: Option<Settings>,
    /// Choix ponctuel réel/simulation au pied du plan (None = suit le réglage durable).
    plan_run_real: Option<bool>,
    /// Ouvre l'écran plan dès que le plan est prêt (analyse demandée depuis trier).
    open_plan_on_ready: bool,
    /// Surveillance automatiquement suspendue pendant la revue/exécution du plan.
    plan_hold: bool,
    /// Jeton d'arrêt coopératif de l'exécution du plan en cours.
    exec_plan_stop: Option<StopToken>,
    /// Résultat du dernier tri exécuté depuis le plan.
    last_result: Option<SortResult>,
    config_import_open: bool,
    config_import_path: String,
    paused: bool,
    shared_settings: Arc<RwLock<Settings>>,
    paused_flag: Arc<AtomicBool>,
    simulation_flag: Arc<AtomicBool>,
    job_lock: Arc<Mutex<()>>,
    watch_seen: Arc<Mutex<HashMap<PathBuf, Fingerprint>>>,
    watch_stop: Option<Arc<AtomicBool>>,
    watch_wake: Arc<AtomicBool>,
    watcher_running: bool,
    tx: Sender<JobEvent>,
    rx: Receiver<JobEvent>,

    config_dirty: bool,
    config_dirty_since: Option<Instant>,
    watched_text: String,
    unsorted_text: String,
    watch_interval_text: String,
    settle_text: String,
    /// Ligne du journal dont le détail est déplié (une seule à la fois).
    history_expanded: Option<i64>,
    /// Nombre de lignes du journal affichées (pagination « afficher plus »).
    journal_limit: usize,
    /// Annulation en lot en attente de confirmation (ids).
    undo_confirm: Option<Vec<i64>>,
    /// Dernier retour d'annulation par fichier (journal).
    undo_feedback: Option<UndoFeedback>,
    picker: Option<FolderPicker>,
    target_editor: Option<TargetEditor>,
    target_delete_confirm: Option<usize>,

    clear_history_confirm: bool,
    tray: Option<crate::tray::TrayManager>,
    quit_requested: bool,

    filter_text: String,
    filter_method: Option<Method>,
    filter_status: Option<Status>,
    selected: HashSet<i64>,
    /// Révision des entrées de l'historique (incrémentée à chaque rechargement).
    entries_revision: u64,
    /// Cache du filtre du journal (invalidé par révision ou changement de filtre).
    journal_filter_cache: Option<JournalFilterCache>,
    /// Nom saisi dans la carte « tester une règle » (écran règles, nom seul).
    rule_test_name: String,

    toast: Option<Toast>,
    startup_warning: Option<String>,
    screenshot: Option<ScreenshotRequest>,
}

impl ColdSortApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: AppOptions) -> Self {
        ui::apply_theme(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let demo = opts.demo || opts.screenshot.is_some();
        let data_dir = opts.data_dir.clone().unwrap_or_else(|| {
            if demo {
                std::env::temp_dir().join("coldsort-demo")
            } else {
                default_data_dir()
            }
        });
        let _ = fs::create_dir_all(&data_dir);
        let config_path = data_dir.join("config.toml");
        let db_path = data_dir.join("history.db");
        let log_path = data_dir.join("decisions.log");

        let mut startup_warning: Option<String> = None;
        let (settings, history, entries, stats, pending, demo_pending) = if demo {
            let settings = Settings::demo();
            let history = History::open_in_memory()
                .unwrap_or_else(|_| History::open_in_memory().expect("historique mémoire"));
            if let Err(e) = seed_demo(&history) {
                // Le mode démo reste en français par conception (captures FR).
                startup_warning = Some(format!("données de démonstration partielles : {e}"));
            }
            let entries = history.all().unwrap_or_default();
            let mut stats = history.stats().unwrap_or_default();
            let demo_pending = 12u64;
            stats.pending = demo_pending;
            (
                settings,
                history,
                entries,
                stats,
                demo_pending,
                demo_pending,
            )
        } else {
            let (mut settings, warning) = Settings::load_or_default(&config_path);
            settings.normalize();
            startup_warning = warning;
            let history = match History::open(&db_path) {
                Ok(h) => h,
                Err(e) => {
                    startup_warning = Some(match settings.lang {
                        Lang::Fr => format!("historique SQLite indisponible : {e}"),
                        Lang::En => format!("SQLite history unavailable: {e}"),
                    });
                    History::open_in_memory()
                        .unwrap_or_else(|_| History::open_in_memory().expect("historique mémoire"))
                }
            };
            let entries = history.all().unwrap_or_default();
            let mut stats = history.stats().unwrap_or_default();
            let pending = count_pending(&settings) as u64;
            stats.pending = pending;
            (settings, history, entries, stats, pending, 0)
        };

        let daily_counts = history.daily_counts(7).unwrap_or_default();
        let watched_text = settings.watched_folder.display().to_string();
        let unsorted_text = settings.unsorted_folder.display().to_string();
        let watch_interval_text = settings.watch_interval_secs.to_string();
        let settle_text = settings.settle_secs.to_string();
        let screen = opts
            .screenshot
            .as_ref()
            .map(|(s, _)| *s)
            .unwrap_or(opts.initial_screen);
        let screenshot = opts.screenshot.map(|(screen, path)| ScreenshotRequest {
            screen,
            path,
            started: Instant::now(),
            requested: false,
            requested_at: None,
        });
        let shared_settings = Arc::new(RwLock::new(settings.clone()));
        let paused_flag = Arc::new(AtomicBool::new(false));
        let simulation_flag = Arc::new(AtomicBool::new(settings.simulation_default));
        let last_saved = settings.clone();

        let mut app = Self {
            demo,
            screen,
            settings,
            last_saved,
            config_path,
            data_dir,
            db_path,
            log_path,
            history,
            entries,
            stats,
            pending,
            demo_pending,
            daily_counts,
            history_dirty: false,
            active_job: None,
            undo_running: false,
            plan_in_progress: false,
            frozen_plan: None,
            plan_built_from: None,
            plan_selected: HashSet::new(),
            plan_expanded: HashSet::new(),
            plan_request_settings: None,
            plan_run_real: None,
            open_plan_on_ready: false,
            plan_hold: false,
            exec_plan_stop: None,
            last_result: None,
            config_import_open: false,
            config_import_path: String::new(),
            paused: false,
            shared_settings,
            paused_flag,
            simulation_flag,
            job_lock: Arc::new(Mutex::new(())),
            watch_seen: Arc::new(Mutex::new(HashMap::new())),
            watch_stop: None,
            watch_wake: Arc::new(AtomicBool::new(false)),
            watcher_running: false,
            tx,
            rx,
            config_dirty: false,
            config_dirty_since: None,
            watched_text,
            unsorted_text,
            watch_interval_text,
            settle_text,
            history_expanded: None,
            journal_limit: JOURNAL_PAGE,
            undo_confirm: None,
            undo_feedback: None,
            picker: None,
            target_editor: None,
            target_delete_confirm: None,
            clear_history_confirm: false,
            tray: if screenshot.is_none() {
                let lang0 = settings.lang;
                crate::tray::create_tray_lang(cc.egui_ctx.clone(), lang0)
            } else {
                None
            },
            quit_requested: false,
            filter_text: String::new(),
            filter_method: None,
            filter_status: None,
            selected: HashSet::new(),
            entries_revision: 0,
            journal_filter_cache: None,
            rule_test_name: if demo {
                "facture_edf_janvier_2026.pdf".to_string()
            } else {
                String::new()
            },
            toast: None,
            startup_warning,
            screenshot,
        };
        if let Some(w) = app.startup_warning.clone() {
            if app.screenshot.is_none() {
                app.toast(w, ToastKind::Warn);
            }
        }
        if app.demo {
            let plan = crate::demo::demo_plan(&app.settings);
            app.frozen_plan = Some(plan);
            app.plan_built_from = Some(app.settings.clone());
            app.init_plan_selection();
        } else {
            app.sync_runtime();
        }
        app
    }

    /// Langue courante de l'interface (source : `settings.lang`).
    fn lang(&self) -> Lang {
        self.settings.lang
    }

    /// Choisit la chaîne FR/EN selon la langue courante.
    fn tr(&self, fr: &'static str, en: &'static str) -> &'static str {
        self.lang().tr(fr, en)
    }

    fn fmt_bytes(&self, v: f64) -> String {
        format_bytes_lang(self.lang(), v)
    }

    fn fmt_count(&self, v: f64) -> String {
        format_count_lang(self.lang(), v)
    }

    fn fmt_int(&self, v: u64) -> String {
        format_int_lang(self.lang(), v)
    }

    fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            text: text.into(),
            kind,
            at: Instant::now(),
        });
    }

    fn mark_dirty(&mut self) {
        self.config_dirty = true;
        self.config_dirty_since = Some(Instant::now());
    }

    fn set_screen(&mut self, screen: Screen) {
        if self.screen == Screen::Reglages && screen != Screen::Reglages {
            self.commit_pending_intervals();
        }
        if self.screen == Screen::Plan && screen != Screen::Plan {
            self.plan_run_real = None;
        }
        self.screen = screen;
    }

    /// Applique les intervalles saisis dans les champs (commit au blur/Entrée,
    /// et aussi à la sortie de l'écran réglages ou à la fermeture).
    fn commit_pending_intervals(&mut self) {
        let mut changed = false;
        if let Ok(v) = self.watch_interval_text.trim().parse::<u64>() {
            if (1..=3600).contains(&v) && v != self.settings.watch_interval_secs {
                self.settings.watch_interval_secs = v;
                changed = true;
            }
        }
        if let Ok(v) = self.settle_text.trim().parse::<u64>() {
            if v <= 120 && v != self.settings.settle_secs {
                self.settings.settle_secs = v;
                changed = true;
            }
        }
        if changed {
            self.mark_dirty();
            self.sync_runtime();
        }
    }

    /// Indices filtrés du journal, mémoïsés tant que la révision des entrées et
    /// les critères de filtre n'ont pas changé.
    fn journal_filter_indices(&mut self) -> Vec<usize> {
        let fresh = self.journal_filter_cache.as_ref().is_some_and(|c| {
            c.revision == self.entries_revision
                && c.query == self.filter_text
                && c.method == self.filter_method
                && c.status == self.filter_status
        });
        if !fresh {
            let indices = widgets::filter_entry_indices(
                &self.entries,
                &self.filter_text,
                self.filter_method,
                self.filter_status,
            );
            self.journal_filter_cache = Some(JournalFilterCache {
                revision: self.entries_revision,
                query: self.filter_text.clone(),
                method: self.filter_method,
                status: self.filter_status,
                indices,
            });
        }
        self.journal_filter_cache
            .as_ref()
            .map(|c| c.indices.clone())
            .unwrap_or_default()
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        if self.any_modal_open() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && self.screen == Screen::Plan
            && self.active_job.is_none()
            && !self.plan_in_progress
        {
            self.set_screen(Screen::Trier);
            return;
        }
        let ctrl = ctx.input(|i| i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);
        if !ctrl {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            // Jamais d'exécution directe : Ctrl+Entrée ouvre le plan s'il existe,
            // sinon lance l'analyse et bascule sur le plan à PlanReady.
            if shift {
                if self.active_job.is_none() && !self.plan_in_progress {
                    self.open_plan_on_ready = true;
                    self.start_job(JobMode::Simulate);
                }
            } else {
                self.open_or_build_plan();
            }
            return;
        }
        let screen = if ctx.input(|i| i.key_pressed(egui::Key::Num1)) {
            Some(Screen::Trier)
        } else if ctx.input(|i| i.key_pressed(egui::Key::Num2)) {
            Some(Screen::Regles)
        } else if ctx.input(|i| i.key_pressed(egui::Key::Num3)) {
            Some(Screen::Journal)
        } else if ctx.input(|i| i.key_pressed(egui::Key::Num4)) {
            Some(Screen::Reglages)
        } else {
            None
        };
        if let Some(screen) = screen {
            self.set_screen(screen);
        }
    }

    fn refresh_history(&mut self) {
        self.entries = self.history.all().unwrap_or_default();
        self.entries_revision = self.entries_revision.wrapping_add(1);
        self.journal_filter_cache = None;
        self.daily_counts = self.history.daily_counts(7).unwrap_or_default();
        let mut s = self.history.stats().unwrap_or_default();
        s.pending = if self.demo {
            self.demo_pending
        } else {
            self.pending
        };
        self.stats = s;
    }

    fn refresh_pending_async(&self) {
        if self.demo {
            return;
        }
        let settings = self.settings.clone();
        let tx = self.tx.clone();
        let _ = thread::Builder::new()
            .name("coldsort-pending".into())
            .spawn(move || {
                let n = count_pending(&settings);
                let _ = tx.send(JobEvent::Pending(n));
            });
    }

    /// Met à jour les réglages partagés et démarre/arrête la surveillance continue si besoin.
    fn sync_runtime(&mut self) {
        if let Ok(mut shared) = self.shared_settings.write() {
            *shared = self.settings.clone();
        }
        self.paused_flag
            .store(self.paused || self.plan_hold, Ordering::Relaxed);
        self.simulation_flag
            .store(self.settings.simulation_default, Ordering::Relaxed);
        if self.demo {
            return;
        }
        if self.watcher_running {
            // Réveille la boucle de surveillance pour qu'elle relise aussitôt
            // les réglages (intervalle, stabilité, dossier surveillé).
            self.watch_wake.store(true, Ordering::Relaxed);
        }
        let want = self.settings.continuous_watch;
        if want == self.watcher_running {
            return;
        }
        if let Some(stop) = self.watch_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.watcher_running = false;
        if want {
            let stop = Arc::new(AtomicBool::new(false));
            self.watch_stop = Some(stop.clone());
            let settings = self.shared_settings.clone();
            let db_path = self.db_path.clone();
            let log_path = self.log_path.clone();
            let tx = self.tx.clone();
            let paused = self.paused_flag.clone();
            let simulation = self.simulation_flag.clone();
            let job_lock = self.job_lock.clone();
            let seen = self.watch_seen.clone();
            let wake = self.watch_wake.clone();
            let spawned = thread::Builder::new()
                .name("coldsort-watch".into())
                .spawn(move || {
                    run_watcher(
                        settings, db_path, log_path, tx, paused, stop, simulation, job_lock, seen,
                        wake,
                    );
                });
            if spawned.is_ok() {
                self.watcher_running = true;
            }
        }
    }

    fn save_config_now(&mut self) {
        if self.demo {
            self.config_dirty = false;
            self.config_dirty_since = None;
            self.last_saved = self.settings.clone();
            return;
        }
        self.settings.normalize();
        let old = self.last_saved.clone();
        match self.settings.save(&self.config_path) {
            Ok(()) => {
                self.config_dirty = false;
                self.config_dirty_since = None;
                let changed = old != self.settings;
                self.last_saved = self.settings.clone();
                if changed {
                    if let Ok(mut seen) = self.watch_seen.lock() {
                        seen.clear();
                    }
                    if old.watched_folder != self.settings.watched_folder {
                        self.refresh_pending_async();
                    }
                }
                self.sync_runtime();
            }
            Err(e) => {
                self.config_dirty = false;
                self.config_dirty_since = None;
                self.toast(
                    match self.lang() {
                        Lang::Fr => format!("sauvegarde impossible : {e}"),
                        Lang::En => format!("save failed: {e}"),
                    },
                    ToastKind::Error,
                );
            }
        }
    }

    fn on_settings_edited(&mut self, old: Settings) {
        if old.continuous_watch != self.settings.continuous_watch && self.settings.continuous_watch
        {
            self.paused = false;
        }
        if old.watched_folder != self.settings.watched_folder {
            self.refresh_pending_async();
        }
        self.mark_dirty();
        self.sync_runtime();
    }

    fn current_status(&self) -> RuntimeStatus {
        if let Some(job) = &self.active_job {
            return match job.mode {
                JobMode::Sort => RuntimeStatus::Active,
                JobMode::Simulate => RuntimeStatus::Simulation,
            };
        }
        if self.paused && self.settings.continuous_watch {
            return RuntimeStatus::Paused;
        }
        if self.settings.simulation_default {
            RuntimeStatus::Simulation
        } else if self.settings.continuous_watch {
            RuntimeStatus::Active
        } else {
            RuntimeStatus::Paused
        }
    }

    fn handle_event(&mut self, ev: JobEvent) {
        match ev {
            JobEvent::JobStarted { mode, total } => {
                self.active_job = Some(ActiveJob {
                    mode,
                    total,
                    done: 0,
                    current: self.tr("préparation…", "preparing…").into(),
                    started: Instant::now(),
                });
            }
            JobEvent::Progress {
                done,
                total,
                current,
            } => {
                if let Some(job) = &mut self.active_job {
                    job.done = done;
                    job.total = total;
                    job.current = current;
                }
            }
            JobEvent::Decision(_) => {
                self.history_dirty = true;
            }
            JobEvent::Pending(n) => {
                if !self.demo {
                    self.pending = n as u64;
                    self.stats.pending = self.pending;
                }
            }
            JobEvent::JobFinished(summary) => {
                let had_job = self.active_job.is_some();
                self.active_job = None;
                if self.plan_in_progress {
                    self.plan_in_progress = false;
                    self.exec_plan_stop = None;
                    self.frozen_plan = None;
                    self.plan_built_from = None;
                    self.plan_selected.clear();
                    self.plan_expanded.clear();
                    self.plan_run_real = None;
                    if had_job {
                        self.set_screen(Screen::Trier);
                    }
                } else if self.open_plan_on_ready && summary.fatal.is_some() {
                    self.open_plan_on_ready = false;
                }
                self.history_dirty = true;
                if !self.demo {
                    self.pending = summary.pending_after as u64;
                    self.stats.pending = self.pending;
                }
                self.selected.clear();
                if let Some(fatal) = &summary.fatal {
                    self.toast(fatal.clone(), ToastKind::Error);
                } else {
                    let kind = if summary.errors > 0 {
                        ToastKind::Warn
                    } else {
                        ToastKind::Success
                    };
                    self.toast(summary_message(&summary, self.lang()), kind);
                }
            }
            JobEvent::UndoFinished {
                restored,
                failed,
                successes,
                failures,
                message,
            } => {
                self.undo_running = false;
                self.history_dirty = true;
                self.selected.clear();
                self.undo_feedback = Some(UndoFeedback {
                    restored,
                    failed,
                    successes,
                    failures: failures.clone(),
                    message: message.clone(),
                });
                // Consomme les échecs par fichier : seuls les ids restaurables
                // (échec réel) restent proposés à « annuler ce tri ».
                let entries_snapshot: Vec<(i64, String)> = self
                    .entries
                    .iter()
                    .map(|e| (e.id, e.file_name.clone()))
                    .collect();
                if let Some(res) = &mut self.last_result {
                    if !res.moved_ids.is_empty() {
                        if failed == 0 {
                            res.moved_ids.clear();
                        } else {
                            let failed_names: Vec<String> =
                                failures.iter().map(|(n, _)| n.clone()).collect();
                            let original = res.moved_ids.clone();
                            let retained: Vec<i64> = original
                                .iter()
                                .copied()
                                .filter(|id| {
                                    entries_snapshot
                                        .iter()
                                        .find(|(eid, _)| eid == id)
                                        .map(|(_, name)| failed_names.iter().any(|n| n == name))
                                        .unwrap_or(false)
                                })
                                .collect();
                            res.moved_ids = if retained.is_empty() {
                                original
                            } else {
                                retained
                            };
                        }
                    }
                }
                let kind = if failed > 0 {
                    if restored > 0 {
                        ToastKind::Warn
                    } else {
                        ToastKind::Error
                    }
                } else {
                    ToastKind::Success
                };
                self.toast(message, kind);
            }
            JobEvent::Notice(msg) => self.toast(msg, ToastKind::Warn),
            JobEvent::PlanReady(plan) => {
                self.frozen_plan = Some(plan);
                self.plan_built_from = self
                    .plan_request_settings
                    .take()
                    .or_else(|| Some(self.settings.clone()));
                self.plan_expanded.clear();
                self.plan_run_real = None;
                self.init_plan_selection();
                if self.open_plan_on_ready {
                    self.open_plan_on_ready = false;
                    self.set_screen(Screen::Plan);
                }
            }
            JobEvent::PlanExecuted(report) => {
                let name_of = |p: &Path| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| p.display().to_string())
                };
                self.last_result = Some(SortResult {
                    moved_ids: report.moved_ids,
                    ignored: report
                        .ignored
                        .iter()
                        .map(|u| (name_of(&u.source), u.reason.clone()))
                        .collect(),
                    errors: report
                        .errors
                        .iter()
                        .map(|u| (name_of(&u.source), u.reason.clone()))
                        .collect(),
                    not_processed: report.not_processed.iter().map(|p| name_of(p)).collect(),
                    stopped: report.stopped,
                    bytes_freed: report.bytes_freed,
                    fatal: report.fatal,
                });
            }
        }
    }

    fn start_job(&mut self, mode: JobMode) {
        if self.demo {
            self.toast(
                self.tr(
                    "mode démo · aucune opération réelle n'est effectuée",
                    "demo mode · no real operation is performed",
                ),
                ToastKind::Info,
            );
            return;
        }
        if self.active_job.is_some() {
            self.toast(
                self.tr(
                    "une opération est déjà en cours",
                    "an operation is already running",
                ),
                ToastKind::Info,
            );
            return;
        }
        self.undo_feedback = None;
        self.frozen_plan = None;
        self.plan_built_from = None;
        self.plan_selected.clear();
        self.plan_expanded.clear();
        self.plan_run_real = None;
        if mode == JobMode::Simulate {
            self.plan_request_settings = Some(self.settings.clone());
        }
        self.active_job = Some(ActiveJob {
            mode,
            total: 0,
            done: 0,
            current: self.tr("préparation…", "preparing…").into(),
            started: Instant::now(),
        });
        let settings = self.settings.clone();
        let db_path = self.db_path.clone();
        let log_path = self.log_path.clone();
        let job_lock = self.job_lock.clone();
        let tx = self.tx.clone();
        // Jeton d'arrêt neuf pour chaque job manuel (un bouton d'arrêt pourra
        // l'activer dans une prochaine itération d'interface).
        let stop: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let _ = thread::Builder::new()
            .name("coldsort-job".into())
            .spawn(move || {
                worker_run_job(settings, db_path, log_path, mode, job_lock, stop, tx);
            });
    }

    /// Ouvre le plan existant, sinon lance l'analyse et basculera sur le plan.
    /// Le tri manuel passe toujours par l'écran plan : jamais d'exécution directe.
    fn open_or_build_plan(&mut self) {
        if self.demo {
            if self.frozen_plan.is_some() {
                self.set_screen(Screen::Plan);
            } else {
                self.toast(
                    self.tr(
                        "mode démo · aucune opération réelle n'est effectuée",
                        "demo mode · no real operation is performed",
                    ),
                    ToastKind::Info,
                );
            }
            return;
        }
        if self.active_job.is_some() || self.plan_in_progress {
            self.toast(
                self.tr(
                    "une opération est déjà en cours",
                    "an operation is already running",
                ),
                ToastKind::Info,
            );
            return;
        }
        if self.frozen_plan.is_some() {
            self.set_screen(Screen::Plan);
        } else {
            self.open_plan_on_ready = true;
            self.start_job(JobMode::Simulate);
        }
    }

    fn plan_is_stale(&self) -> bool {
        match &self.plan_built_from {
            Some(snapshot) => snapshot != &self.settings,
            None => false,
        }
    }

    fn move_is_prudent(&self, mv: &PlannedMove) -> bool {
        if mv.a_verifier {
            return false;
        }
        let dest_dir = mv.destination.parent().unwrap_or_else(|| Path::new(""));
        let dest_s = dest_dir.display().to_string();
        if path_starts_with(&dest_s, &self.settings.unsorted_folder) {
            return false;
        }
        if let Some(divers) = self.settings.divers_target() {
            if path_starts_with(&dest_s, &divers.path) {
                return false;
            }
        }
        true
    }

    fn init_plan_selection(&mut self) {
        let prudent: HashSet<PathBuf> = match &self.frozen_plan {
            Some(plan) => plan
                .moves
                .iter()
                .filter(|m| self.move_is_prudent(m))
                .map(|m| m.source.clone())
                .collect(),
            None => HashSet::new(),
        };
        self.plan_selected = prudent;
    }

    fn plan_selected_count(&self) -> usize {
        match &self.frozen_plan {
            Some(plan) => plan
                .moves
                .iter()
                .filter(|m| self.plan_selected.contains(&m.source))
                .count(),
            None => 0,
        }
    }

    fn sync_plan_hold(&mut self) {
        let hold =
            self.plan_in_progress || (self.screen == Screen::Plan && self.frozen_plan.is_some());
        if hold != self.plan_hold {
            self.plan_hold = hold;
            self.paused_flag
                .store(self.paused || self.plan_hold, Ordering::Relaxed);
        }
    }

    fn start_undo(&mut self, ids: Vec<i64>) {
        if self.demo {
            self.toast(
                self.tr(
                    "mode démo · aucune opération réelle n'est effectuée",
                    "demo mode · no real operation is performed",
                ),
                ToastKind::Info,
            );
            return;
        }
        if self.undo_running {
            self.toast(
                self.tr(
                    "une annulation est déjà en cours",
                    "an undo is already running",
                ),
                ToastKind::Info,
            );
            return;
        }
        if ids.is_empty() {
            return;
        }
        self.undo_feedback = None;
        self.undo_running = true;
        let settings = self.settings.clone();
        let db_path = self.db_path.clone();
        let log_path = self.log_path.clone();
        let job_lock = self.job_lock.clone();
        let tx = self.tx.clone();
        let _ = thread::Builder::new()
            .name("coldsort-undo".into())
            .spawn(move || {
                worker_undo(settings, db_path, log_path, ids, job_lock, tx);
            });
    }

    fn start_plan(&mut self, paths: Vec<PathBuf>) {
        if self.demo {
            self.toast(
                self.tr(
                    "mode démo · aucune opération réelle n'est effectuée",
                    "demo mode · no real operation is performed",
                ),
                ToastKind::Info,
            );
            return;
        }
        if self.active_job.is_some() {
            self.toast(
                self.tr(
                    "une opération est déjà en cours",
                    "an operation is already running",
                ),
                ToastKind::Info,
            );
            return;
        }
        if paths.is_empty() {
            return;
        }
        if self.plan_is_stale() {
            self.toast(
                self.tr(
                    "les règles ont changé — ré-analyser avant d'exécuter",
                    "rules changed: re-analyze before executing",
                ),
                ToastKind::Warn,
            );
            return;
        }
        let Some(plan) = self.frozen_plan.clone() else {
            self.toast(
                self.tr(
                    "plan de tri indisponible — relancez l'analyse avant d'exécuter",
                    "sorting plan unavailable: run the analysis again before executing",
                ),
                ToastKind::Warn,
            );
            return;
        };
        self.undo_feedback = None;
        self.plan_in_progress = true;
        self.plan_hold = true;
        self.paused_flag
            .store(self.paused || self.plan_hold, Ordering::Relaxed);
        let stop: StopToken = Arc::new(AtomicBool::new(false));
        self.exec_plan_stop = Some(stop.clone());
        let total = paths.len();
        self.active_job = Some(ActiveJob {
            mode: JobMode::Sort,
            total,
            done: 0,
            current: self.tr("préparation…", "preparing…").into(),
            started: Instant::now(),
        });
        let settings = self.settings.clone();
        let db_path = self.db_path.clone();
        let log_path = self.log_path.clone();
        let job_lock = self.job_lock.clone();
        let tx = self.tx.clone();
        let _ = thread::Builder::new()
            .name("coldsort-plan".into())
            .spawn(move || {
                worker_execute_plan(settings, db_path, log_path, plan, paths, job_lock, stop, tx);
            });
    }

    fn open_picker(&mut self, target: PickerTarget, start: &Path) {
        self.picker = Some(FolderPicker::new(target, start));
    }

    fn open_target_editor(&mut self, index: Option<usize>) {
        let target = match index {
            Some(i) => self.settings.targets.get(i).cloned().unwrap_or_default(),
            None => {
                let new_name = self.tr("Nouveau dossier", "New folder");
                let mut t = TargetFolder::new(
                    new_name,
                    self.settings.watched_folder.join("ColdSort").join(new_name),
                    FolderKind::Any,
                );
                t.enabled = true;
                t
            }
        };
        self.target_editor = Some(TargetEditor::new(index, &target));
    }

    fn export_history(&mut self) {
        let filtered: Vec<HistoryEntry> = filter_entries(
            &self.entries,
            &self.filter_text,
            self.filter_method,
            self.filter_status,
        )
        .into_iter()
        .cloned()
        .collect();
        let path = self
            .data_dir
            .join(format!("coldsort_historique_{}.csv", now_compact_string()));
        match crate::history::export_csv_lang(&filtered, &path, self.lang()) {
            Ok(()) => self.toast(
                match self.lang() {
                    Lang::Fr => format!(
                        "export csv · {} décision{} → {}",
                        filtered.len(),
                        widgets::accord_s(filtered.len()),
                        path.display()
                    ),
                    Lang::En => format!(
                        "csv export · {} decision{} → {}",
                        filtered.len(),
                        widgets::accord_s(filtered.len()),
                        path.display()
                    ),
                },
                ToastKind::Success,
            ),
            Err(e) => self.toast(
                match self.lang() {
                    Lang::Fr => format!("export csv impossible : {e}"),
                    Lang::En => format!("csv export failed: {e}"),
                },
                ToastKind::Error,
            ),
        }
    }

    fn export_history_json(&mut self) {
        let filtered: Vec<HistoryEntry> = filter_entries(
            &self.entries,
            &self.filter_text,
            self.filter_method,
            self.filter_status,
        )
        .into_iter()
        .cloned()
        .collect();
        let path = self
            .data_dir
            .join(format!("coldsort_historique_{}.json", now_compact_string()));
        match export_json(&filtered, &path) {
            Ok(()) => self.toast(
                match self.lang() {
                    Lang::Fr => format!(
                        "export json · {} décision{} → {}",
                        filtered.len(),
                        widgets::accord_s(filtered.len()),
                        path.display()
                    ),
                    Lang::En => format!(
                        "json export · {} decision{} → {}",
                        filtered.len(),
                        widgets::accord_s(filtered.len()),
                        path.display()
                    ),
                },
                ToastKind::Success,
            ),
            Err(e) => self.toast(
                match self.lang() {
                    Lang::Fr => format!("export json impossible : {e}"),
                    Lang::En => format!("json export failed: {e}"),
                },
                ToastKind::Error,
            ),
        }
    }

    fn open_history_entry(&mut self, entry: &HistoryEntry) {
        let target = if path_here(&entry.dest_path) {
            PathBuf::from(&entry.dest_path)
        } else if path_here(&entry.source_path) {
            PathBuf::from(&entry.source_path)
        } else if path_here(&entry.dest_dir) {
            PathBuf::from(&entry.dest_dir)
        } else if path_here(&entry.source_dir) {
            PathBuf::from(&entry.source_dir)
        } else {
            self.toast(
                self.tr(
                    "fichier introuvable — déplacé ou supprimé hors ColdSort",
                    "file not found: moved or deleted outside ColdSort",
                ),
                ToastKind::Warn,
            );
            return;
        };
        match open_path(&target) {
            Ok(()) => {}
            Err(e) => self.toast(
                match self.lang() {
                    Lang::Fr => format!("ouverture impossible : {e}"),
                    Lang::En => format!("could not open: {e}"),
                },
                ToastKind::Error,
            ),
        }
    }

    fn open_history_entry_by_id(&mut self, id: i64) {
        if let Some(entry) = self.entries.iter().find(|e| e.id == id).cloned() {
            self.open_history_entry(&entry);
        }
    }

    // ------------------------------------------------------------------ update

    fn handle_screenshot_events(&mut self, ctx: &Context) {
        let Some(req) = &self.screenshot else { return };
        if !req.requested {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        let mut image_opt = None;
        for ev in events {
            if let Event::Screenshot { image, .. } = ev {
                image_opt = Some(image);
                break;
            }
        }
        if let Some(image) = image_opt {
            let path = req.path.clone();
            let result = save_color_image(&image, &path);
            self.screenshot = None;
            match result {
                Ok(()) => {
                    println!("capture enregistrée : {}", path.display());
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Err(e) => {
                    eprintln!("échec de l'enregistrement de la capture : {e}");
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    std::process::exit(1);
                }
            }
        }
    }

    fn handle_screenshot_request(&mut self, ctx: &Context) {
        let Some(req) = &mut self.screenshot else {
            return;
        };
        if req.requested {
            if let Some(t) = req.requested_at {
                if t.elapsed() > Duration::from_secs(8) {
                    eprintln!("délai dépassé pour la capture d'écran");
                    std::process::exit(1);
                }
            }
            return;
        }
        if req.started.elapsed() >= Duration::from_millis(1000) {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
            req.requested = true;
            req.requested_at = Some(Instant::now());
            ctx.request_repaint();
        }
    }
}

mod journal;
mod launch;
mod modals;
mod plan;
mod reglages;
mod regles;
mod trier;
mod widgets;

use widgets::{filter_entries, open_path, path_starts_with, save_color_image};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing_des_ecrans_avec_alias() {
        // Nouveaux noms.
        assert_eq!(Screen::parse("trier"), Some(Screen::Trier));
        assert_eq!(Screen::parse("plan"), Some(Screen::Plan));
        assert_eq!(Screen::parse("regles"), Some(Screen::Regles));
        assert_eq!(Screen::parse("journal"), Some(Screen::Journal));
        assert_eq!(Screen::parse("reglages"), Some(Screen::Reglages));
        // Anciens noms compatibles (scripts et captures existants).
        assert_eq!(Screen::parse("dashboard"), Some(Screen::Trier));
        assert_eq!(Screen::parse("configuration"), Some(Screen::Reglages));
        assert_eq!(Screen::parse("config"), Some(Screen::Reglages));
        assert_eq!(Screen::parse("historique"), Some(Screen::Journal));
        assert_eq!(Screen::parse("history"), Some(Screen::Journal));
        // Tolérance casse/espaces, inconnus rejetés.
        assert_eq!(Screen::parse("  Trier "), Some(Screen::Trier));
        assert_eq!(Screen::parse("inconnu"), None);
        // Alias anglais.
        assert_eq!(Screen::parse("sort"), Some(Screen::Trier));
        assert_eq!(Screen::parse("rules"), Some(Screen::Regles));
        assert_eq!(Screen::parse("settings"), Some(Screen::Reglages));
        assert_eq!(Screen::parse("history"), Some(Screen::Journal));
        assert_eq!(Screen::Trier.label_lang(Lang::En), "sort");
        assert_eq!(Screen::Reglages.label_lang(Lang::En), "settings");
    }

    #[test]
    fn parse_window_size_borne_et_rejette() {
        assert_eq!(parse_window_size("1280x800"), Ok((1280.0, 800.0)));
        assert_eq!(parse_window_size(" 1600X1000 "), Ok((1600.0, 1000.0)));
        // Borné au minimum de la fenêtre (1120×700).
        assert_eq!(parse_window_size("800x500"), Ok((1120.0, 700.0)));
        assert_eq!(parse_window_size("1120x900"), Ok((1120.0, 900.0)));
        assert!(parse_window_size("1280").is_err());
        assert!(parse_window_size("1280*800").is_err());
        assert!(parse_window_size("0x800").is_err());
        assert!(parse_window_size("1280x-5").is_err());
        assert!(parse_window_size("large x haut").is_err());
    }
}
