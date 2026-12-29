# Refonte structurelle — Lot 1 : moteur plan gelé Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rendre le plan exécuté identique au plan approuvé (plan gelé au chemin final, exécution sans re-planification), retirer l'IA locale Ollama du parcours de tri, et rendre l'arrêt coopératif effectif — sans changer ni `config.toml`, ni le schéma SQLite, ni l'UI (sauf suppressions de compilation imposées par le retrait d'Ollama).

**Architecture:** `process_file` apprend à produire une décision structurée (`raison_fr` + `preuves` + `a_verifier`) ; une passe de simulation construit un `FrozenPlan` (mouvements au chemin final résolu, plus les fichiers laissés en place avec raison) en journalisant exactement comme aujourd'hui ; `execute_plan` consomme ce plan tel quel et ne rejoue que les contrôles de sécurité. L'UI continuera d'appeler l'ancien chemin jusqu'au lot 2, mais `run_paths` (re-planification) est supprimée dès ce lot.

**Tech Stack:** Rust 2021, egui/eframe 0.31, rusqlite (bundled), tests `cargo test` dans `src/engine/tests.rs`.

**Spec:** `docs/superpowers/specs/2026-12-29-coldsort-refonte-design.md` (§2.1, §6, §8 lots 0-1, §1.5/§6.6 pour l'accent — l'accent lui-même est un token `ui.rs` du lot 2, pas de ce lot).

## Global Constraints

- Format `config.toml` et schéma SQLite **inchangés** ; la croissance du journal simulé→déplacé (deux lignes par fichier exécuté) est assumée par le spec §6.1.
- Aucune suppression de fichier utilisateur, aucun écrasement : suffixe `nom (1).ext` résolu à l'analyse, jamais renommé en douce à l'exécution.
- Aucune nouvelle dépendance.
- Textes UI/journal en français, dans le ton factuel existant ; l'explication composée pour l'historique garde le format actuel (compatibilité `decisions.log` et captures).
- Le bouton primaire et la palette restent inchangés dans ce lot (l'accent `SIGNAL #E8A33D` arrive au lot 2 avec les écrans).
- Dossier sans dépôt git : pas d'étape `git commit` ; chaque tâche se termine par un checkpoint = liste exacte des fichiers modifiés relue par le Lead.
- **Porte environnement (bloquante, héritée de l'audit Jonas)** : `cargo test` exige le linker MSVC, absent de cette machine (`link.exe not found`, `vswhere` = `[]`). Chaque étape « Run » de ce plan a donc deux issues honnêtes : `PASS` si le linker est présent, ou `BLOCKED-ENV` explicite avec la sortie capturée — jamais un vert prétendu sans exécution. Lever le blocage = soit l'utilisateur installe les Build Tools C++ (décision utilisateur, jamais silencieuse), soit la CI `windows-latest` existante rejoue la suite.

## Review Focus

1. **Fichier modifié entre analyse et exécution** (contenu, taille ou mtime) : l'utilisateur s'attend à « ignoré avec raison », jamais déplacé à l'aveugle. → Testé en Task 3 (`execute_plan_skips_file_changed_since_plan`).
2. **Conflit de nom ou doublon apparu dans la destination entre analyse et exécution** : l'utilisateur s'attend à « ignoré », jamais à un renommage silencieux `nom (2)`. → Testé en Task 3 (`execute_plan_skips_name_conflict_appeared`, `execute_plan_skips_duplicate_appeared_in_destination`).
3. **Plan exécuté après changement du dossier surveillé** : l'utilisateur s'attend à un refus net, rien ne bouge. → Testé en Task 3 (`execute_plan_refuses_plan_from_other_watched_folder`).
4. **Arrêt demandé pendant un gros lot** (le fichier en cours — copie inter-volume ou hash — va à son terme, les suivants ne sont pas traités et n'écrivent rien au journal) : → Testé en Task 5 (`execute_plan_stop_after_first_file_leaves_rest_untouched`).
5. **Fichier ambigu sans IA** (document sans thème, image sans cible) : l'utilisateur s'attend à une ligne « à vérifier » en repli Divers, décochée — pas à une disparition ni à une attente réseau. → Testé en Task 2 (`build_plan_fallback_marked_a_verifier`) et Task 4 (`ambiguous_document_falls_back_in_divers_without_ai`).

## File Structure

- Create: `src/engine/plan.rs` — types du plan gelé (`FrozenPlan`, `PlannedMove`, `LeftInPlace`, `LeftCategory`, `ExecutionReport`, `UnprocessedFile`, `StopToken`) + `compose_explanation`. Responsabilité unique : les données du plan, aucune E/S.
- Modify: `src/engine.rs` — `PlanChoice` structuré, `build_plan`, `execute_plan`, suppression de `run_paths` et du chemin IA, jeton d'arrêt dans `run_job`.
- Modify: `src/engine/planning.rs` — `plan_choice` sans paramètre IA, branches produisant `raison_fr`/`preuves`/`a_verifier`.
- Delete: `src/ollama.rs` ; Modify: `src/lib.rs` (retrait de `pub mod ollama`).
- Modify: `src/engine/tests.rs` — tests des Tasks 1-5 (helpers temporaires existants réutilisés tels quels).
- Modify: `src/engine/runtime.rs` — `UndoReport.failures`, propagation du jeton d'arrêt au watcher.
- Modify (compilation minimale imposée, lot 2 refondra) : `src/app.rs`, `src/app/modals.rs`, `src/app/dash.rs`, `src/demo.rs` — constructions `EngineCtx` sans `ai`, retrait de l'arm `AiProbed`, retrait du bouton « tester la connexion » Ollama, appel d'exécution via `execute_plan` sur le plan construit par la simulation d'aperçu.
- Create: `docs/moodboard/baseline-lot1.md` — relevé de baseline (Task 0), aucun code.

---

### Task 0: Baseline et porte environnement

**Files:**
- Create: `docs/moodboard/baseline-lot1.md`

**Interfaces:**
- Consumes: rien.
- Produces: le relevé `baseline-lot1.md` (compteur de tests, présence linker, hash des 3 captures) que la Task 6 comparera.

- [ ] **Step 1: Vérifier le linker**

Run (PowerShell): `where.exe link; & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -all -format json`
Expected: soit un chemin `link.exe` + un produit VS/Build Tools, soit la sortie vide confirmant `BLOCKED-ENV`. Noter la sortie exacte dans `baseline-lot1.md`.

- [ ] **Step 2: Tenter la suite et compter les tests présents**

Run: `cargo test --lib`
Expected: `PASS` (nombre de tests relevé) ou `BLOCKED-ENV` sortie 101 capturée. Puis compter les `#[test]` dans `src/` (attendu au départ : 46 — detector 8, config 6, classifier 5, extractor 5, engine/tests 10, history/model/ollama 4 chacun) et l'inscrire, en signalant l'écart avec le « 40 tests » du README comme dette documentaire du lot 5.

- [ ] **Step 3: Figer les captures de référence**

Run (PowerShell): `Get-FileHash docs\screenshots\*.png | Format-Table`
Expected: trois hash inscrits dans `baseline-lot1.md` (les PNG existants font foi de l'« avant » ; les régénérer exige un binaire, donc le linker).

- [ ] **Step 4: Checkpoint**

Relire `baseline-lot1.md` : un lecteur doit y trouver (a) la porte environnement ouverte ou fermée, (b) le compteur de départ, (c) les hash des captures. Aucun autre fichier touché.

### Task 1: Décision structurée dans `PlanChoice`

**Files:**
- Modify: `src/engine.rs` (`PlanChoice`, lignes 92-97)
- Modify: `src/engine/planning.rs` (`plan_choice` et ses branches)
- Test: `src/engine/tests.rs`

**Interfaces:**
- Consumes: `PlanChoice { dest_dir, method, explanation }` actuel.
- Produces: `PlanChoice { dest_dir: PathBuf, method: Method, raison_fr: String, preuves: Vec<String>, a_verifier: bool, explanation: String }` où `explanation` reste composé par `compose_choice_explanation(choice: &PlanChoice) -> String` (dans `planning.rs`, `pub(super)`) — les appelants actuels ne changent pas encore.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn structured_decision_facture_has_reason_and_proof() {
    // réutiliser le helper existant qui construit un PDF texte « facture EDF »
    // et des Settings démo pointant Documents avec subfolders=true
    let choice = /* plan_choice via le chemin déjà testé facture→Factures */;
    assert!(choice.raison_fr.contains("Factures"), "raison: {}", choice.raison_fr);
    assert!(choice.preuves.iter().any(|p| p.contains("EDF") || p.contains("facture")));
    assert!(!choice.a_verifier);
    assert!(choice.explanation.contains("Factures")); // format historique préservé
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib structured_decision_facture_has_reason_and_proof`
Expected: FAIL — `no field named raison_fr` (ou `BLOCKED-ENV` si Task 0 l'a fermée : le test est écrit, son exécution est différée et tracée, pas sautée).

- [ ] **Step 3: Implement the structured fields in the three branches of `plan_choice`**

- Branche règle explicite : `raison_fr = format!("règle « {} » : {}", target.name, explicit_criteria_text(target))`, `preuves = vec![format!("type réel {}", detected.type_label())]`, `a_verifier = false`.
- Branche thème (documents, `theme.folder` présent) : `raison_fr = format!("le texte parle de {} → {}", theme.folder.unwrap(), target.name)`, `preuves = vec![theme.explanation()]`, `a_verifier = false` quand le score n'est pas ambigu (`theme.ambiguous == false`), sinon `true`.
- Branche nature/repli générique : `raison_fr = format!("par nature {} → {}", detected.type_label(), target.name)`, `preuves = vec![format!("extension .{}", detected.extension)]`, `a_verifier = true` si la destination est le repli (`Divers`/`non trié`), sinon `false`.
- `explanation` : composer avec `compose_choice_explanation` en réutilisant les chaînes actuelles de chaque branche (le texte journalisé ne change pas d'un caractère dans ce lot).

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --lib structured_decision_facture_has_reason_and_proof`
Expected: PASS (ou `BLOCKED-ENV` tracé). Puis `cargo test --lib` complet : aucun test existant ne doit changer de verdict.

- [ ] **Step 5: Checkpoint**

Fichiers : `src/engine.rs`, `src/engine/planning.rs`, `src/engine/tests.rs`. Vérifier au diff qu'aucune chaîne `explanation` n'a changé.

### Task 2: `FrozenPlan` et construction du plan en simulation

**Files:**
- Create: `src/engine/plan.rs`
- Modify: `src/engine.rs` (déclaration du module, refactor de `process_file`/`run_job` en simulation, ré-export `pub use plan::{FrozenPlan, PlannedMove, LeftInPlace, LeftCategory, ExecutionReport, UnprocessedFile, StopToken};`)
- Test: `src/engine/tests.rs`

**Interfaces:**
- Consumes: `PlanChoice` structuré (Task 1) ; `Fingerprint = (u64, u128)` (`engine.rs:100`) ; `resolve_destination` (`engine.rs:323`) ; `HistoryEntry.id: i64`.
- Produces (signatures exactes, utilisées par les Tasks 3-5 et le lot 2) :

```rust
pub struct PlannedMove {
    pub source: PathBuf,
    pub destination: PathBuf,          // chemin final résolu, suffixe inclus
    pub raison_fr: String,
    pub preuves: Vec<String>,
    pub method: Method,
    pub kind: FileKind,
    pub size_bytes: u64,
    pub fingerprint: Fingerprint,
    pub content_hash: Option<String>,  // seulement s'il a déjà été calculé
    pub a_verifier: bool,
    pub simulated_entry_id: i64,       // l'entrée `simulé` journalisée à l'analyse
}
pub enum LeftCategory { Duplicate, Skipped, Error }
pub struct LeftInPlace { pub source: PathBuf, pub category: LeftCategory, pub raison_fr: String }
pub struct FrozenPlan {
    pub created_at: String,
    pub watched_folder: PathBuf,
    pub moves: Vec<PlannedMove>,
    pub left_in_place: Vec<LeftInPlace>,
}
pub fn compose_explanation(m: &PlannedMove) -> String; // == PlanChoice.explanation de la Task 1
pub fn build_plan(ctx: &EngineCtx<'_>, emit: &mut dyn FnMut(JobEvent)) -> FrozenPlan;
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn build_plan_resolves_final_destination_with_suffix() {
    // dossier destination contenant déjà « facture_edf.pdf »
    let plan = /* build_plan en simulation sur le dossier temporaire */;
    let m = plan.moves.iter().find(|m| m.source.ends_with("facture_edf.pdf")).unwrap();
    assert!(m.destination.ends_with("facture_edf (1).pdf"), "{}", m.destination.display());
    assert_eq!(m.fingerprint.0, /* taille du fichier créé */);
}

#[test]
fn build_plan_includes_duplicate_left_in_place() {
    // même contenu déjà présent dans la destination (fixture doublon existante)
    let plan = /* build_plan */;
    assert!(plan.moves.iter().all(|m| !m.source.ends_with("deja_range.pdf")));
    assert!(plan.left_in_place.iter().any(|l| l.category == LeftCategory::Duplicate
        && l.source.ends_with("deja_range.pdf")));
}

#[test]
fn build_plan_fallback_marked_a_verifier() {
    // PDF sans aucun thème reconnu, aucun texte décisif
    let plan = /* build_plan */;
    let m = plan.moves.iter().find(|m| m.source.ends_with("inconnu.pdf")).unwrap();
    assert!(m.a_verifier);
    assert!(m.destination.ends_with("Divers"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --lib build_plan_`
Expected: FAIL — `no function named build_plan` (ou `BLOCKED-ENV`).

- [ ] **Step 3: Implement `src/engine/plan.rs` and rewire the simulation path**

- `build_plan` liste les candidats comme `run_job` aujourd'hui, appelle la décision par fichier, journalise chaque décision `simulé` via le chemin actuel (mêmes entrées, mêmes `Decision` émises), et remplit le plan : `moves` avec le chemin final résolu par `resolve_destination` (suffixe anti-écrasement appliqué à l'analyse, comme aujourd'hui en `engine.rs:821-847`), `left_in_place` pour doublons (catégorie `Duplicate`), verrouillés et fichiers disparus (`Skipped`, raison en français), erreurs d'écriture du journal (`Error`).
- Empreinte : taille + mtime systématiques ; `content_hash` repris seulement s'il a déjà été calculé pour le doublon (`detect_duplicates`), jamais calculé exprès.
- `run_job(ctx, JobMode::Simulate, emit)` délègue à `build_plan` et en dérive son `JobSummary` (compteurs inchangés) — un seul chemin de décision, pas deux. `run_job(ctx, JobMode::Sort, …)` garde son comportement frais (watcher réel et tri direct hérité ; le lot 2 les fera passer par le plan).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --lib build_plan_` puis `cargo test --lib`
Expected: 3 nouveaux PASS ; suite complète sans régression (compteur de départ + 3).

- [ ] **Step 5: Checkpoint**

Fichiers : `src/engine/plan.rs` (nouveau), `src/engine.rs`, `src/engine/tests.rs`. Vérifier que le journal de simulation émet les mêmes entrées qu'avant (les tests moteur existants de simulation sont le filet).

### Task 3: `execute_plan` — exécution du plan gelé, suppression de `run_paths`

**Files:**
- Modify: `src/engine/plan.rs` (ajouter `ExecutionReport`, `UnprocessedFile`)
- Modify: `src/engine.rs` (nouveau `execute_plan`, suppression de `run_paths` lignes 519-568 et de son commentaire)
- Modify (branchement minimal, refondu au lot 2) : `src/app.rs`, `src/app/modals.rs` — l'aperçu stocke le `FrozenPlan` construit par la simulation et l'exécution de la sélection appelle `execute_plan` avec les sources cochées ; plus aucun appelant de `run_paths`.
- Test: `src/engine/tests.rs`

**Interfaces:**
- Consumes: `FrozenPlan`/`PlannedMove` (Task 2) ; `move_file` privé existant (copie inter-volume incluse) ; `Fingerprint`.
- Produces :

```rust
pub struct UnprocessedFile { pub source: PathBuf, pub reason: String }
pub struct ExecutionReport {
    pub moved_ids: Vec<i64>,
    pub ignored: Vec<UnprocessedFile>,
    pub errors: Vec<UnprocessedFile>,
    pub not_processed: Vec<PathBuf>,
    pub stopped: bool,
    pub bytes_freed: u64,
    pub fatal: Option<String>,
}
pub fn execute_plan(
    ctx: &EngineCtx<'_>,
    plan: &FrozenPlan,
    selected: &[PathBuf],
    stop: &StopToken,
    emit: &mut dyn FnMut(JobEvent),
) -> ExecutionReport;
pub type StopToken = Arc<AtomicBool>;
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn execute_plan_moves_only_selected_at_exact_destination() { /* 2 fichiers au plan, 1 sélectionné : l'autre reste, destination exacte du premier */ }
#[test]
fn execute_plan_skips_file_changed_since_plan() { /* réécrire le fichier après build_plan (taille différente) → ignoré, raison contient « modifié » */ }
#[test]
fn execute_plan_skips_file_deleted_since_plan() { /* supprimer le fichier après build_plan → ignoré, raison contient « disparu » */ }
#[test]
fn execute_plan_skips_name_conflict_appeared() { /* créer le fichier destination exact après build_plan → ignoré, aucun « (2) » inventé */ }
#[test]
fn execute_plan_skips_duplicate_appeared_in_destination() { /* copier un contenu identique dans la destination après build_plan → ignoré */ }
#[test]
fn execute_plan_refuses_plan_from_other_watched_folder() { /* ctx.settings.watched_folder différent de plan.watched_folder → fatal, rien déplacé */ }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --lib execute_plan_`
Expected: FAIL — `no function named execute_plan` (ou `BLOCKED-ENV`).

- [ ] **Step 3: Implement `execute_plan` and delete `run_paths`**

Ordre des gardes, non négociable :
1. Si `plan.watched_folder != ctx.settings.watched_folder` (comparaison `same_path` existante) → `ExecutionReport { fatal: Some("plan construit pour un autre dossier surveillé — ré-analyser"), … }`, rien n'est déplacé, aucun événement `Decision`.
2. Pour chaque `PlannedMove` dont `source ∈ selected` (les non sélectionnés ne produisent ni déplacement ni entrée) : vérifier, dans cet ordre, présence du fichier, fingerprint (taille+mtime, hash si présent dans le plan), verrouillage (même test d'ouverture que `process_file`), nom final toujours libre (`destination` n'existe pas), aucun doublon apparu dans le dossier destination, dossier cible présent ou créable selon `create_missing_targets`. Tout échec → `ignored` (ou `errors` pour les échecs d'E/S) avec raison en français, et on continue au suivant.
3. Déplacer vers `destination` exactement (jamais de nouveau nom), par le `move_file` existant ; journaliser l'entrée `déplacé` (seconde ligne assumée, spec §6.1) avec `compose_explanation(move)` ; émettre `Decision`.
4. `JobSummary` n'est pas produit par `execute_plan` : l'appelant UI du lot 2 construira son résumé depuis `ExecutionReport`. Le branchement minimal de ce lot mappe `ExecutionReport` sur le toast existant.
5. Supprimer `run_paths` ; dans `app.rs`/`modals.rs`, l'exécution de l'aperçu passe le `FrozenPlan` conservé depuis la simulation (le preview actuel garde ses entrées pour l'affichage lot 2, mais la source de vérité d'exécution devient le plan).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --lib execute_plan_` puis `cargo test --lib`
Expected: 6 nouveaux PASS, aucun appelant de `run_paths` ne reste (vérifiable par grep : zéro occurrence hors commentaire supprimé).

- [ ] **Step 5: Checkpoint**

Fichiers : `src/engine/plan.rs`, `src/engine.rs`, `src/app.rs`, `src/app/modals.rs`, `src/engine/tests.rs`. Relecture Soren demandée sur ce diff en priorité (invariant de confiance).

### Task 4: Retrait de l'IA locale (Ollama)

**Files:**
- Delete: `src/ollama.rs`
- Modify: `src/lib.rs` (retirer `pub mod ollama`), `src/engine.rs` (retirer le champ `ai` de `EngineCtx`, l'arm `JobEvent::AiProbed`, le paramètre IA de `plan_choice` via `planning.rs`), `src/engine/planning.rs` (supprimer la branche IA lignes 143-222 et ses imports), `src/app.rs` (constructions `EngineCtx` sans `ai`, retrait de l'arm `AiProbed`, retrait du chemin bouton « tester la connexion »), `src/demo.rs` (réglages démo sans IA — le champ `Settings.ai` parsé dans `config.rs` reste, ignoré, compatibilité TOML §6.6), `src/app/config.rs` (retrait minimal de la section Ollama pour compiler ; l'écran réglages complet est le lot 4)
- Test: `src/engine/tests.rs`

**Interfaces:**
- Consumes: branche IA de `plan_choice` (`planning.rs:143-222`), `OllamaClient`, `AiDecision.confidence` par défaut 0,5 (`ollama.rs:242`).
- Produces: `plan_choice(settings: &Settings, path: &Path, detected: &DetectedFile, file_name: &str, size_bytes: u64, text: Option<&str>, theme: &ThemeResult) -> PlanChoice` — sans IA ; document ambigu → repli existant avec `a_verifier = true` (Task 1). `EngineCtx` sans champ `ai`. Aucun nouvel événement.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn ambiguous_document_falls_back_in_divers_without_ai() {
    // PDF au texte vide/non décisif, réglages par défaut (IA absente par construction)
    let plan = /* build_plan */;
    let m = plan.moves.iter().find(|m| m.source.ends_with("ambigu.pdf")).unwrap();
    assert!(m.a_verifier);
    assert!(m.destination.ends_with("Divers"));
    assert_eq!(m.method, Method::Rule); // jamais Method::Ia sur une décision neuve
}
```

Expected avant implémentation : le test ne compile pas contre la signature `plan_choice(..., ai: Option<&OllamaClient>, ...)` qu'il remplace — c'est l'échec visé (ou `BLOCKED-ENV`, auquel cas compiler reste impossible à démontrer et le diff doit être relu d'autant plus).

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib ambiguous_document_falls_back_without_ai`
Expected: FAIL à la compilation (signature IA encore présente) ou `BLOCKED-ENV`.

- [ ] **Step 3: Remove the AI path end to end**

Supprimer la branche IA de `plan_choice` (les documents ambigus et les images sans cible suivent le repli heuristique existant, déjà en place derrière l'échec IA), retirer le paramètre `ai` partout où `plan_choice`/`process_file` le propagent, supprimer `src/ollama.rs` et son entrée dans `lib.rs`, retirer `EngineCtx.ai`, `JobEvent::AiProbed` et le bouton de test de connexion. Ne pas toucher au parsing `[ai]` de `config.rs` : le champ reste lu et ignoré (spec §6.6), les anciennes entrées d'historique `ia` restent lisibles (le filtre du journal est du lot 4).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --lib`
Expected: PASS complet ; compteur = baseline − 4 (tests `ollama.rs` supprimés avec le module), écart expliqué dans le checkpoint. Grep de contrôle : `ollama`/`OllamaClient` ne subsistent que dans le parsing `[ai]` ignoré et d'éventuels libellés d'historique ancien — liste exacte au checkpoint.

- [ ] **Step 5: Checkpoint**

Fichiers : `src/ollama.rs` (supprimé), `src/lib.rs`, `src/engine.rs`, `src/engine/planning.rs`, `src/app.rs`, `src/app/config.rs`, `src/demo.rs`, `src/engine/tests.rs`. Relecture Mira : confirmer que l'écran configuration transitoire ne promet plus de connexion IA (le lot 4 le refondra).

### Task 5: Arrêt coopératif et échecs d'annulation par fichier

**Files:**
- Modify: `src/engine.rs` (`execute_plan` : consultation du jeton entre fichiers ; `run_job` reçoit le jeton), `src/engine/runtime.rs` (`UndoReport.failures`, propagation au watcher), `src/app.rs` + `src/engine/runtime.rs` appelants de `run_job` (passer un `StopToken` : nouveau à chaque job manuel, partagé avec le watcher pour la surveillance), `src/app.rs` (arm `UndoFinished` : résumé inchangé ce lot, le détail par fichier est affiché au lot 4)
- Test: `src/engine/tests.rs`, tests watcher existants dans `src/engine/tests.rs` si présents

**Interfaces:**
- Consumes: `StopToken = Arc<AtomicBool>` (Task 3), `ExecutionReport` (Task 3), `UndoReport` (`runtime.rs:13`).
- Produces: `run_job(ctx: &EngineCtx<'_>, mode: JobMode, stop: &StopToken, emit: &mut dyn FnMut(JobEvent)) -> JobSummary` ; `UndoReport { restored: usize, failed: usize, failures: Vec<(String, String)>, message: String }` ; `JobEvent::UndoFinished` gagne le champ `failures: Vec<(String, String)>` (nom de fichier, raison en français).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn execute_plan_stop_pre_set_moves_nothing() {
    let stop: StopToken = Arc::new(AtomicBool::new(true)); // déjà arrêté avant l'appel
    let report = /* execute_plan sur 3 fichiers */;
    assert!(report.stopped);
    assert_eq!(report.moved_ids.len(), 0);
    assert_eq!(report.not_processed.len(), 3);
}

#[test]
fn execute_plan_stop_after_first_file_leaves_rest_untouched() {
    // le closure `emit` met le jeton à true au premier Progress(done>=1)
    let report = /* execute_plan sur 3 fichiers */;
    assert!(report.stopped);
    assert_eq!(report.moved_ids.len(), 1);
    assert_eq!(report.not_processed.len(), 2);
}

#[test]
fn undo_report_lists_failure_reason() {
    // déplacer un fichier via execute_plan, supprimer sa destination, annuler
    let report = /* worker_undo */;
    assert_eq!(report.failed, 1);
    assert!(report.failures[0].1.contains("absent"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --lib stop_`
Expected: FAIL — `run_job` n'a pas de paramètre jeton / `UndoReport` n'a pas de champ `failures` (ou `BLOCKED-ENV`).

- [ ] **Step 3: Implement cooperative stop and failure reporting**

Entre chaque fichier, `execute_plan` et `run_job` testent `stop.load(Ordering::Relaxed)` : si vrai, arrêt propre — les restants partent dans `not_processed` (exécution) ou sont simplement dénombrés `ignored` sans entrée (passe), `stopped = true` dans le rapport/summary, `JobFinished` émis comme d'habitude. Aucune entrée d'historique fabriquée pour un fichier non traité. Dans `worker_undo`, collecter chaque échec (`destination absente`, `source recréée`, renommage en `(1)` — les raisons existent déjà dans `runtime.rs:54-92`) dans `failures` au lieu de ne garder que le compteur. Mettre à jour tous les appelants de `run_job` (app, watcher runtime, tests) avec le jeton-argument : `Arc::new(AtomicBool::new(false))` par job manuel ; le token du watcher reste celui du runtime existant, partagé.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --lib` complet.
Expected: 3 nouveaux PASS, watcher et passes existantes inchangées en verdict.

- [ ] **Step 5: Checkpoint**

Fichiers : `src/engine.rs`, `src/engine/runtime.rs`, `src/app.rs`, `src/engine/tests.rs`. Vérifier au grep qu'il ne reste aucun appel `run_job` à l'ancienne signature.

### Task 6: Vérification du lot et relecture croisée

**Files:**
- Modify: `docs/moodboard/baseline-lot1.md` (résultats du lot, écarts expliqués)

**Interfaces:**
- Consumes: les checkpoints des Tasks 0-5.
- Produces: le verdict du lot (PASS/BLOCKED-ENV par commande), condition d'entrée du plan du lot 2.

- [ ] **Step 1: Suite complète et build**

Run: `cargo test --lib` puis `cargo test` puis `cargo build --release`
Expected: tout vert, ou `BLOCKED-ENV` ligne par ligne avec sorties — dans ce cas le lot n'est pas déclaré terminé fonctionnellement, seulement écrit et relu, et la porte reste inscrite en tête du plan du lot 2.

- [ ] **Step 2: Fumée CLI**

Run: `.\target\release\coldsort.exe --version` et `--help`
Expected: version affichée (0.1.4), aide inchangée.

- [ ] **Step 3: Non-régression visuelle transitoire**

Run: `.\target\release\coldsort.exe --screenshot dashboard docs\screenshots\dashboard.png` (+ configuration, historique)
Expected: captures comparables à la baseline Task 0 — seuls écarts tolérés : la section Ollama absente de configuration (Task 4) ; tout autre écart = régression à expliquer avant de continuer. (Les nouvelles vues seront capturées au lot 2 via le seed démo étendu.)

- [ ] **Step 4: Relectures croisées**

Soren relit le diff moteur (Tasks 1-5) sur l'invariant « exécuté == approuvé » ; Jonas rejoue son protocole (compteur de tests attendu = baseline − 4 ollama + nouveaux tests des Tasks 1/2/3/5, captures, parcours `--demo` : analyser → aperçu → exécuter la sélection → annuler) ; Mira confirme qu'aucun écran n'a gagné de couleur ni promis d'IA. Findings consignés dans `baseline-lot1.md`, pas corrigés en silence.

- [ ] **Step 5: Checkpoint du lot**

Inscrire dans `baseline-lot1.md` : liste des fichiers du lot, compteur de tests final vs baseline, état de la porte environnement, captures avant/après. Le plan du lot 2 (écrans `trier`/`plan`, token `SIGNAL`, navigation) ne démarre qu'après ce checkpoint relu.
