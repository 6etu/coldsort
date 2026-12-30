//! Interface egui de ColdSort : tableau de bord, configuration, historique.

use crate::config::{default_data_dir, FallbackMode, FolderKind, Settings, TargetFolder};
use crate::demo::seed_demo;
use crate::engine::{
    count_pending, run_watcher, summary_message, worker_execute_plan, worker_run_job, worker_undo,
    Fingerprint, FrozenPlan, JobEvent, JobMode,
};
use crate::history::{export_csv, export_json, History, HistoryEntry};
use crate::model::{
    format_bytes_fr, format_count_fr, format_int_fr, normalize_text, now_compact_string,
    tail_components, truncate_chars, Method, Stats, Status,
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
        match self {
            Screen::Trier => "trier",
            Screen::Plan => "plan",
            Screen::Regles => "règles",
            Screen::Journal => "journal",
            Screen::Reglages => "réglages",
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

#[derive(Clone, Debug)]
pub struct AppOptions {
    pub demo: bool,
    pub initial_screen: Screen,
    pub screenshot: Option<(Screen, PathBuf)>,
    pub data_dir: Option<PathBuf>,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            demo: false,
            initial_screen: Screen::Trier,
            screenshot: None,
            data_dir: None,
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

    fn navigate(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.current = path;
            self.path_text = self.current.display().to_string();
            self.refresh();
        } else {
            self.error = Some(format!("dossier introuvable : {}", path.display()));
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
            error: None,
        }
    }

    fn build(&self) -> Result<TargetFolder, String> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Err("le nom du dossier cible est obligatoire".into());
        }
        let path_text = self.path_text.trim().trim_matches('"').to_string();
        if path_text.is_empty() {
            return Err("le chemin du dossier cible est obligatoire".into());
        }
        let min = parse_mb(&self.min_size_text, "taille minimale")?;
        let max = parse_mb(&self.max_size_text, "taille maximale")?;
        if max > 0.0 && min > max {
            return Err("la taille minimale ne peut pas dépasser la taille maximale".into());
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
            subfolders: self.subfolders,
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

fn parse_mb(text: &str, label: &str) -> Result<f64, String> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Ok(0.0);
    }
    match t.parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
        _ => Err(format!(
            "{label} invalide : « {text} » (nombre positif attendu, 0 = illimité)"
        )),
    }
}

fn fmt_mb(v: f64) -> String {
    if (v.fract()).abs() < f64::EPSILON {
        format!("{v:.0}")
    } else {
        format!("{v:.1}").replace('.', ",")
    }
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
        match self {
            RuntimeStatus::Active => "actif",
            RuntimeStatus::Paused => "en pause",
            RuntimeStatus::Simulation => "simulation",
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum DashAction {
    Analyze,
    Sort,
    Preview,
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
    preview_entries: Vec<HistoryEntry>,
    preview_selected: HashSet<i64>,
    preview_open: bool,
    plan_in_progress: bool,
    /// Plan gelé construit par la dernière simulation (source de vérité de l'exécution).
    frozen_plan: Option<FrozenPlan>,
    sim_decisions: Vec<HistoryEntry>,
    config_import_open: bool,
    config_import_path: String,
    paused: bool,
    shared_settings: Arc<RwLock<Settings>>,
    paused_flag: Arc<AtomicBool>,
    simulation_flag: Arc<AtomicBool>,
    job_lock: Arc<Mutex<()>>,
    watch_seen: Arc<Mutex<HashMap<PathBuf, Fingerprint>>>,
    watch_stop: Option<Arc<AtomicBool>>,
    watcher_running: bool,
    tx: Sender<JobEvent>,
    rx: Receiver<JobEvent>,

    config_dirty: bool,
    config_dirty_since: Option<Instant>,
    watched_text: String,
    unsorted_text: String,
    picker: Option<FolderPicker>,
    target_editor: Option<TargetEditor>,
    target_delete_confirm: Option<usize>,

    confirm_sort: bool,
    clear_history_confirm: bool,
    tray: Option<crate::tray::TrayManager>,
    quit_requested: bool,

    filter_text: String,
    filter_method: Option<Method>,
    filter_status: Option<Status>,
    selected: HashSet<i64>,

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
                    startup_warning = Some(format!("historique SQLite indisponible : {e}"));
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
            preview_entries: Vec::new(),
            preview_selected: HashSet::new(),
            preview_open: false,
            plan_in_progress: false,
            frozen_plan: None,
            sim_decisions: Vec::new(),
            config_import_open: false,
            config_import_path: String::new(),
            paused: false,
            shared_settings,
            paused_flag,
            simulation_flag,
            job_lock: Arc::new(Mutex::new(())),
            watch_seen: Arc::new(Mutex::new(HashMap::new())),
            watch_stop: None,
            watcher_running: false,
            tx,
            rx,
            config_dirty: false,
            config_dirty_since: None,
            watched_text,
            unsorted_text,
            picker: None,
            target_editor: None,
            target_delete_confirm: None,
            confirm_sort: false,
            clear_history_confirm: false,
            tray: if screenshot.is_none() {
                crate::tray::TrayManager::new()
            } else {
                None
            },
            quit_requested: false,
            filter_text: String::new(),
            filter_method: None,
            filter_status: None,
            selected: HashSet::new(),
            toast: None,
            startup_warning,
            screenshot,
        };
        if let Some(w) = app.startup_warning.clone() {
            if app.screenshot.is_none() {
                app.toast(w, ToastKind::Warn);
            }
        }
        if !app.demo {
            app.sync_runtime();
        }
        app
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
        self.screen = screen;
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.preview_open {
            self.preview_open = false;
            return;
        }
        if self.config_import_open
            || self.confirm_sort
            || self.target_editor.is_some()
            || self.picker.is_some()
            || self.target_delete_confirm.is_some()
        {
            return;
        }
        let ctrl = ctx.input(|i| i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);
        if !ctrl {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            if shift {
                if self.active_job.is_none() && !self.plan_in_progress {
                    self.start_job(JobMode::Simulate);
                }
            } else if self.active_job.is_none() && !self.plan_in_progress {
                if self.settings.confirm_before_move || self.settings.simulation_default {
                    self.confirm_sort = true;
                } else {
                    self.start_real_sort();
                }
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
        self.paused_flag.store(self.paused, Ordering::Relaxed);
        self.simulation_flag
            .store(self.settings.simulation_default, Ordering::Relaxed);
        if self.demo {
            return;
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
            let spawned = thread::Builder::new()
                .name("coldsort-watch".into())
                .spawn(move || {
                    run_watcher(
                        settings, db_path, log_path, tx, paused, stop, simulation, job_lock, seen,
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
                self.toast(format!("sauvegarde impossible : {e}"), ToastKind::Error);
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
                if mode == JobMode::Simulate {
                    self.sim_decisions.clear();
                }
                self.active_job = Some(ActiveJob {
                    mode,
                    total,
                    done: 0,
                    current: "préparation…".into(),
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
            JobEvent::Decision(entry) => {
                self.history_dirty = true;
                if self.active_job.as_ref().map(|j| j.mode) == Some(JobMode::Simulate)
                    && entry.status == Status::Simulated
                {
                    self.sim_decisions.push(entry);
                }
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
                    self.preview_entries.clear();
                    self.preview_selected.clear();
                    self.frozen_plan = None;
                } else if had_job && summary.mode == Some(JobMode::Simulate) {
                    self.preview_entries = std::mem::take(&mut self.sim_decisions);
                    self.preview_selected = self.preview_entries.iter().map(|e| e.id).collect();
                    self.preview_open = !self.preview_entries.is_empty();
                } else if had_job {
                    self.preview_entries.clear();
                    self.preview_selected.clear();
                    self.preview_open = false;
                    self.frozen_plan = None;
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
                    self.toast(summary_message(&summary), kind);
                }
            }
            JobEvent::UndoFinished {
                restored,
                failed,
                message,
                // Le détail par fichier (failures) sera présenté au lot 4.
                ..
            } => {
                self.undo_running = false;
                self.history_dirty = true;
                self.selected.clear();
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
            }
        }
    }

    fn start_job(&mut self, mode: JobMode) {
        if self.demo {
            self.toast(
                "mode démo · aucune opération réelle n'est effectuée",
                ToastKind::Info,
            );
            return;
        }
        if self.active_job.is_some() {
            self.toast("une opération est déjà en cours", ToastKind::Info);
            return;
        }
        self.frozen_plan = None;
        if mode == JobMode::Simulate {
            self.sim_decisions.clear();
            self.preview_open = false;
        } else {
            self.preview_entries.clear();
            self.preview_selected.clear();
            self.preview_open = false;
        }
        self.active_job = Some(ActiveJob {
            mode,
            total: 0,
            done: 0,
            current: "préparation…".into(),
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

    fn start_real_sort(&mut self) {
        if self.demo {
            self.toast(
                "mode démo · aucune opération réelle n'est effectuée",
                ToastKind::Info,
            );
            return;
        }
        if self.settings.simulation_default {
            self.settings.simulation_default = false;
            self.simulation_flag.store(false, Ordering::Relaxed);
            self.mark_dirty();
            self.sync_runtime();
        }
        self.start_job(JobMode::Sort);
    }

    fn request_sort(&mut self) {
        if self.demo {
            self.toast(
                "mode démo · aucune opération réelle n'est effectuée",
                ToastKind::Info,
            );
            return;
        }
        if self.active_job.is_some() {
            self.toast("une opération est déjà en cours", ToastKind::Info);
            return;
        }
        if self.settings.confirm_before_move || self.settings.simulation_default {
            self.confirm_sort = true;
        } else {
            self.start_real_sort();
        }
    }

    fn start_undo(&mut self, ids: Vec<i64>) {
        if self.demo {
            self.toast(
                "mode démo · aucune opération réelle n'est effectuée",
                ToastKind::Info,
            );
            return;
        }
        if self.undo_running {
            self.toast("une annulation est déjà en cours", ToastKind::Info);
            return;
        }
        if ids.is_empty() {
            return;
        }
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
                "mode démo · aucune opération réelle n'est effectuée",
                ToastKind::Info,
            );
            return;
        }
        if self.active_job.is_some() {
            self.toast("une opération est déjà en cours", ToastKind::Info);
            return;
        }
        if paths.is_empty() {
            return;
        }
        let Some(plan) = self.frozen_plan.clone() else {
            self.toast(
                "plan de tri indisponible — relancez l'analyse avant d'exécuter",
                ToastKind::Warn,
            );
            return;
        };
        self.plan_in_progress = true;
        self.preview_open = false;
        let total = paths.len();
        self.active_job = Some(ActiveJob {
            mode: JobMode::Sort,
            total,
            done: 0,
            current: "préparation…".into(),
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
                worker_execute_plan(settings, db_path, log_path, plan, paths, job_lock, tx);
            });
    }

    fn open_picker(&mut self, target: PickerTarget, start: &Path) {
        self.picker = Some(FolderPicker::new(target, start));
    }

    fn open_target_editor(&mut self, index: Option<usize>) {
        let target = match index {
            Some(i) => self.settings.targets.get(i).cloned().unwrap_or_default(),
            None => {
                let mut t = TargetFolder::new(
                    "Nouveau dossier",
                    self.settings
                        .watched_folder
                        .join("ColdSort")
                        .join("Nouveau dossier"),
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
        match export_csv(&filtered, &path) {
            Ok(()) => self.toast(
                format!(
                    "export csv · {} décision(s) → {}",
                    filtered.len(),
                    path.display()
                ),
                ToastKind::Success,
            ),
            Err(e) => self.toast(format!("export csv impossible : {e}"), ToastKind::Error),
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
                format!(
                    "export json · {} décision(s) → {}",
                    filtered.len(),
                    path.display()
                ),
                ToastKind::Success,
            ),
            Err(e) => self.toast(format!("export json impossible : {e}"), ToastKind::Error),
        }
    }

    fn open_history_entry(&mut self, entry: &HistoryEntry) {
        let target = if !entry.dest_path.is_empty() && Path::new(&entry.dest_path).exists() {
            PathBuf::from(&entry.dest_path)
        } else if !entry.source_path.is_empty() && Path::new(&entry.source_path).exists() {
            PathBuf::from(&entry.source_path)
        } else if !entry.dest_dir.is_empty() && Path::new(&entry.dest_dir).exists() {
            PathBuf::from(&entry.dest_dir)
        } else if !entry.source_dir.is_empty() && Path::new(&entry.source_dir).exists() {
            PathBuf::from(&entry.source_dir)
        } else {
            self.toast(
                "fichier introuvable — déplacé ou supprimé hors ColdSort",
                ToastKind::Warn,
            );
            return;
        };
        match open_path(&target) {
            Ok(()) => {}
            Err(e) => self.toast(format!("ouverture impossible : {e}"), ToastKind::Error),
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

use widgets::{filter_entries, open_path, save_color_image};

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
    }
}
