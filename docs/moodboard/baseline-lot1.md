# Baseline Lot 1 — Porte environnement et état de départ

Relevé du 2026-12-29 15:17 (+01:00), tâche T0 du plan
`docs/superpowers/plans/2026-12-29-coldsort-lot1-plan-gele.md` (Task 0).
Aucun fichier source modifié pour ce relevé ; rien installé.

## Porte environnement : FERMÉE (BLOCKED-ENV)

Le linker MSVC est absent de cette machine. `cargo test --lib` ne peut pas
compiler les build scripts, donc **aucun test n'a pu être exécuté** : le
verdict est `BLOCKED-ENV` (sortie 101 capturée ci-dessous), jamais un vert
présumé. Lever le blocage = installer les Build Tools Visual Studio (option
« Développement de bureau en C++ ») — décision utilisateur — ou faire rejouer
la suite par la CI `windows-latest` (`.github/workflows/build-windows.yml:14-19`).

### Step 1 — Vérification du linker (sortie exacte)

Commande (PowerShell) :
`where.exe link; & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -all -format json`

```
where.exe : INFO: Could not find files for the given pattern(s).
[]
rustc 1.100.1 (20ddd0171 2026-11-25)
host: x86_64-pc-windows-msvc
release: 1.100.1
```

Lecture : `where.exe link` ne trouve aucun `link.exe` ; `vswhere -all` renvoie
`[]` (aucun produit Visual Studio / Build Tools installé, seul l'installeur VS
est présent). Toolchain active : `stable-x86_64-pc-windows-msvc`, rustc
1.100.1, cible `x86_64-pc-windows-msvc` uniquement.

### Step 2 — `cargo test --lib` : BLOCKED-ENV (exit 101)

Sortie capturée (fin) :

```
Compiling proc-macro2 v1.0.107
Compiling quote v1.0.47
Compiling crc32fast v1.5.6
Compiling khronos_api v3.1.0
Compiling serde_core v1.0.230
Compiling windows_x86_64_msvc v0.52.6
Compiling zerocopy v0.8.66
Compiling ahash v0.8.17
Compiling num-traits v0.2.19
Compiling icu_normalizer_data v2.4.0
Compiling rustversion v1.0.23
Compiling xml-rs v0.8.29
error: linker `link.exe` not found
  |
  = note: program not found
note: the msvc targets depend on the msvc linker but `link.exe` was not found
note: please ensure that Visual Studio 2017 or later, or Build Tools for Visual Studio were installed with the Visual C++ option
note: VS Code is a different product, and is not sufficient
error: could not compile `num-traits` (build script) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `icu_normalizer_data` (build script) due to 1 previous error
error: could not compile `crc32fast` (build script) due to 1 previous error
error: could not compile `windows_x86_64_msvc` (build script) due to 1 previous error
error: could not compile `khronos_api` (build script) due to 1 previous error
error: could not compile `quote` (build script) due to 1 previous error
error: could not compile `ahash` (build script) due to 1 previous error
error: could not compile `proc-macro2` (build script) due to 1 previous error
error: could not compile `serde_core` (build script) due to 1 previous error
error: could not compile `rustversion` (build script) due to 1 previous error
error: could not compile `zerocopy` (build script) due to 1 previous error
EXITCODE=101
```

Aucun verrou cargo lié au travail parallèle de Soren (Task 1) n'a été observé
pendant cet essai : la compilation a démarré immédiatement et a échoué sur le
linker, sans attente ni relance nécessaire.

### Compteur de tests de départ : 46 `#[test]`

Comptage statique des occurrences `#[test]` dans `src/` (relevé au moment de
la baseline, avant les ajouts des Tasks 1-5) :

| Fichier | `#[test]` |
|---|---|
| `src/detector.rs` | 8 |
| `src/config.rs` | 6 |
| `src/classifier.rs` | 5 |
| `src/extractor.rs` | 5 |
| `src/engine/tests.rs` | 10 |
| `src/history.rs` | 4 |
| `src/model.rs` | 4 |
| `src/ollama.rs` | 4 |
| **Total** | **46** |

Écart documentaire : le README (ligne 321) annonce « 40 tests unitaires, tous
verts ». Le compteur réel des sources est **46**, et le statut « verts » n'a
pas pu être revérifié localement (porte fermée). Cet écart est une dette
documentaire à solder au lot 5.

Attendu en fin de lot 1 (plan Task 6) : baseline 46 − 4 tests `ollama.rs`
supprimés (Task 4) + nouveaux tests des Tasks 1/2/3/5.

## Step 3 — Captures de référence figées (hash SHA-256)

Les PNG existants font foi de l'« avant » (les régénérer exige un binaire,
donc le linker). `Get-FileHash docs\screenshots\*.png -Algorithm SHA256` :

| Fichier | Taille | Modification | SHA-256 |
|---|---|---|---|
| `docs/screenshots/dashboard.png` | 31 007 octets | 2026-12-20 13:00:45 | `6E58F68E979E0250455D2F8397469FC35B7E84DE61355F4E35A88E0133D99D3F` |
| `docs/screenshots/configuration.png` | 36 266 octets | 2026-12-20 13:00:45 | `9166C9D631F0A7D4D263373623DC972B6D30999F0971AFEF5EEDE6A4B67D2499` |
| `docs/screenshots/historique.png` | 37 610 octets | 2026-12-20 13:00:45 | `75A59CE50AA3CD3F4E57B099B2EAE6D82C0D5A495EBEF718E17AF1CB790790F9` |

Rappel de reproductibilité : `--screenshot` force le mode démo
(`src/main.rs:53-68`, `src/app.rs:389-421` ; historique mémoire via
`seed_demo`, `src/demo.rs:19`), capture après 1 s (`src/app.rs:1143-1148`),
fenêtre 1360×850 (`src/main.rs:85-89`). L'horodatage démo est relatif à
`Local::now()` (`src/demo.rs:20,249-251`) : captures comparables visuellement,
non identiques au bit près. Aucune capture ne couvre modales/toasts/picker.

## Step 4 — Checkpoint Task 0

- (a) Porte environnement : **fermée** (`BLOCKED-ENV`, linker MSVC absent).
- (b) Compteur de départ : **46** `#[test]` (README:321 périmé sur le nombre).
- (c) Hash des 3 captures : inscrits ci-dessus.
- Fichiers touchés par la Task 0 : uniquement `docs/moodboard/baseline-lot1.md`
  (ce fichier). Les échecs `cargo` ont seulement produit des artefacts dans
  `target/`.

La Task 6 comparera ses résultats à ce relevé ; tant que la porte reste
fermée, chaque « Run » du lot 1 doit conclure `BLOCKED-ENV` avec sa sortie
capturée, jamais un `PASS` affirmé sans exécution.
