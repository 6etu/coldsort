# coldsort

**tri intelligent, local et réversible du dossier Téléchargements.**

ColdSort est une application de bureau Windows écrite **100 % en Rust** (egui / eframe). Elle analyse les fichiers posés dans votre dossier Téléchargements, devine leur vraie nature, choisit le bon dossier cible et déplace les fichiers — uniquement après votre accord, et toujours de façon réversible.

- interface sombre et minimaliste : fond presque noir, texte monospace, aucune couleur, libellés en minuscules, sans animation ni décoration ;
- configuration TOML et historique SQLite stockés dans `%APPDATA%\ColdSort\` ;
- aucun envoi sur internet, aucune suppression de fichier, aucun écrasement ;
- IA locale **optionnelle** via Ollama, désactivée par défaut ;
- mode simulation par défaut : rien n'est déplacé tant que vous ne l'avez pas confirmé.

![dashboard](docs/screenshots/dashboard.png)

## Sommaire

- [Captures d'écran](#captures-décran)
- [Fonctionnalités](#fonctionnalités)
- [Installation](#installation)
- [Premier lancement](#premier-lancement)
- [Configuration](#configuration)
- [Mode d'emploi](#mode-demploi)
- [Algorithme de tri](#algorithme-de-tri)
- [IA locale avec Ollama (optionnelle)](#ia-locale-avec-ollama-optionnelle)
- [Sécurité et robustesse](#sécurité-et-robustesse)
- [Ligne de commande](#ligne-de-commande)
- [Architecture du projet](#architecture-du-projet)
- [Tests](#tests)
- [Compilation release](#compilation-release)
- [Limitations connues](#limitations-connues)

## Captures d'écran

Les trois images ci-dessous sont de **vraies captures** de l'application en cours d'exécution. Elles ont été prises avec le mode `--screenshot` de ColdSort (interface egui réelle, rendue sous Linux avec Xvfb et les données de démonstration `--demo`), pas des maquettes.

| dashboard | configuration | historique |
| --- | --- | --- |
| ![dashboard](docs/screenshots/dashboard.png) | ![configuration](docs/screenshots/configuration.png) | ![historique](docs/screenshots/historique.png) |

> Les chemins affichés (`C:/Users/Teo/Downloads`) et les 59 décisions viennent du jeu de démonstration intégré (`--demo`). Sur votre machine, ColdSort affiche vos propres dossiers et votre historique réel.

## Fonctionnalités

### dashboard
- compteurs : fichiers analysés, déplacés, en attente, erreurs, espace libéré ;
- état du tri : actif, en pause ou simulation, avec bascules rapides simulation / surveillance auto et bouton pause ;
- derniers fichiers traités avec destination, méthode et statut ;
- répartition par dossier cible, activité des 7 derniers jours et état du moteur en cours ;
- bouton **« Analyser maintenant »** (simulation, aucun déplacement) et **« Trier maintenant »** (déplacement réel, avec confirmation selon les options) ;
- après une simulation, un **aperçu du plan** liste chaque fichier proposé avec sa destination et son explication ; on coche ce qu'on veut et n'exécute que la sélection ;
- surveillance continue par événements (notify) avec repli polling, stabilité des fichiers et nouveaux essais des fichiers verrouillés.

### configuration
- dossier surveillé (par défaut le dossier Téléchargements de Windows) avec sélecteur de dossier intégré ;
- dossiers cibles : nom, chemin, famille de contenu, extensions, mots-clés, types MIME, taille min/max (Mo), sous-dossiers de contenu, activation, ordre de priorité ;
- options : simulation par défaut, confirmation avant déplacement, surveillance continue ou tri à la demande, renommage des conflits, détection des doublons (identiques et visuelles), création automatique des dossiers manquants, démarrage automatique à l'ouverture de session ;
- motifs de règles avec `*` et `?` (extensions, mots-clés, MIME) ;
- repli configurable : dossier `Divers` ou dossier « non trié » séparé ;
- section **IA locale · ollama** : activation, adresse locale, modèle, test de connexion ;
- **sauvegarde automatique** dans `config.toml` (indicateur « enregistré ») et **export/import** de configuration dans le répertoire de données.

### historique
- tableau filtrable : recherche libre, filtre par méthode (règle / analyse / ia) et par statut ;
- colonnes : date, fichier et explication, dossier source, dossier destination, méthode, statut, action ;
- bouton **« annuler »** par ligne et **« annuler la sélection »** en lot pour remettre les fichiers à leur emplacement d'origine (y compris entre disques, avec copie puis suppression de la source) ;
- **double-clic** sur une ligne pour ouvrir le fichier (ou son dossier) ;
- **export CSV** et **export JSON** (séparateur virgule, BOM UTF-8 pour Excel) dans le répertoire de données.

## Installation

### Télécharger l'exécutable (Windows)

Une version compilée pour Windows 10/11 (64 bits) est publiée dans les [releases GitHub](https://github.com/6etu/coldsort/releases/latest) :

- [coldsort.exe](https://github.com/6etu/coldsort/releases/latest/download/coldsort.exe) — exécutable autonome, sans installation ;
- [coldsort-windows-x64.zip](https://github.com/6etu/coldsort/releases/latest/download/coldsort-windows-x64.zip) — l'exécutable accompagné de son empreinte SHA-256 ;
- [coldsort.exe.sha256](https://github.com/6etu/coldsort/releases/latest/download/coldsort.exe.sha256) — empreinte SHA-256 seule.

Lancez simplement `coldsort.exe` : l'exécutable est autonome (bibliothèque d'exécution C intégrée, CRT statique), aucun runtime Visual C++ n'est à installer. La compilation est automatisée par le workflow GitHub Actions [`.github/workflows/build-windows.yml`](.github/workflows/build-windows.yml) : `cargo test --release --locked`, `cargo build --release --locked`, vérification de `coldsort.exe --version` sur `windows-latest`, puis publication des fichiers dans la release `v0.1.0` (étiquette alignée sur la version de `Cargo.toml`).

### Prérequis pour compiler
- Windows 10 ou 11 (également compilable sous Linux pour le développement) ;
- [Rustup](https://rustup.rs) avec une toolchain stable récente (édition 2021) ;
- sur Windows, les *Build Tools* Visual Studio avec la charge de travail « Développement Desktop en C++ » (requis par l'éditeur de liens MSVC).

Aucun runtime externe n'est nécessaire au lancement : pas de WebView, pas de navigateur intégré, pas de service à installer. SQLite est compilé dans le binaire.

### Compiler

```powershell
git clone https://github.com/6etu/coldsort.git
cd coldsort
cargo build --release
```

Le binaire est produit dans `target\release\coldsort.exe`. Copiez-le où vous voulez : il est autonome. Le fichier `Cargo.lock` est versionné : les versions des dépendances sont figées pour des compilations reproductibles. Au premier lancement, la configuration par défaut est créée automatiquement.

## Raccourcis

- `Ctrl+Entrée` : trier (confirmation selon les options) ;
- `Ctrl+Maj+Entrée` : analyser en simulation ;
- `Ctrl+1` / `Ctrl+2` / `Ctrl+3` : tableau de bord / configuration / historique ;
- `Échap` : fermer l'aperçu du plan.

## Premier lancement

Au démarrage, ColdSort :

1. lit `%APPDATA%\ColdSort\config.toml` (ou crée la configuration par défaut si le fichier n'existe pas) ;
2. détecte votre dossier Téléchargements (`%USERPROFILE%\Downloads`, ou via l'API Windows) et crée les dossiers cibles par défaut sous `Téléchargements\ColdSort\` ;
3. ouvre l'historique `%APPDATA%\ColdSort\history.db` ;
4. démarre en **mode simulation** : « Analyser maintenant » et la surveillance continue n'effectuent aucun déplacement.

Les fichiers créés dans `%APPDATA%\ColdSort\` :

| fichier | rôle |
| --- | --- |
| `config.toml` | configuration complète (lisible et modifiable à la main) |
| `history.db` | historique SQLite des décisions |
| `decisions.log` | journal texte horodaté de chaque décision et de son explication |
| `config.toml.bak` | sauvegarde de secours si la configuration existante est illisible |
| `coldsort_historique_AAAAMMJJ_HHMMSS.csv` | exports CSV de l'historique |
| `coldsort_historique_AAAAMMJJ_HHMMSS.json` | exports JSON de l'historique |
| `config_AAAAMMJJ_HHMMSS.toml` | exports de configuration |

Sous Linux/macOS, le répertoire de données est `~/.config/ColdSort/`.

## Configuration

Un exemple complet et commenté est fourni dans [`examples/config.toml`](examples/config.toml). Il est identique à la configuration par défaut générée sous Windows (avec `Teo` comme utilisateur d'exemple).

```toml
watched_folder = "C:/Users/Teo/Downloads"
create_missing_targets = true
simulation_default = true
confirm_before_move = true
continuous_watch = true
launch_at_startup = false              # démarrage automatique à l'ouverture de session
rename_conflicts = true
detect_duplicates = true
fallback_mode = "divers"            # "divers" ou "unsorted"
unsorted_folder = "C:/Users/Teo/Downloads/ColdSort/Non trié"
watch_interval_secs = 3
settle_secs = 2

[ai]
enabled = false                     # désactivée par défaut
endpoint = "http://localhost:11434"
model = "qwen2.5:1.5b"
timeout_secs = 30

[[targets]]
name = "Documents"
path = "C:/Users/Teo/Downloads/ColdSort/Documents"
kind = "documents"                  # documents, images, videos, audio, archives, programs, divers, any
extensions = ["pdf", "docx", "odt", "txt", "xlsx", "pptx", "csv", "epub"]
keywords = []
mime_types = []
min_size_mb = 0.0
max_size_mb = 0.0
subfolders = true                   # sous-dossiers de contenu (Factures, CV, Cours…)
enabled = true
```

Le réglage « démarrage automatique » écrit une entrée dans le `Run` de l'utilisateur courant sous Windows (`HKCU\...\Run`), ou dans `~/.config/autostart` sous Linux. Aucun droit d'administrateur n'est nécessaire ; si le binaire est déplacé ou remplacé, le bouton « mettre à jour le chemin » réécrit l'entrée.

### Barre des tâches et fermeture

Sur Windows et Linux, ColdSort ajoute une icône dans la barre des tâches. Un clic gauche (ou « Ouvrir ColdSort » dans le menu) restaure la fenêtre ; le clic droit ouvre le menu, avec « Quitter » pour terminer l'application. Fermer la fenêtre avec la croix ne la quitte pas : elle se masque dans la barre des tâches. Sous macOS, l'icône de barre d'activité n'est pas gérée et la fermeture de la fenêtre quitte l'application.

### Dossiers cibles par défaut

| dossier | famille (`kind`) | contenu typique |
| --- | --- | --- |
| `Documents` | `documents` | pdf, docx, odt, txt, xlsx, pptx, csv, epub… |
| `Images` | `images` | jpg, png, gif, webp, bmp, tiff, svg, heic, avif |
| `Vidéos` | `videos` | mp4, mkv, avi, mov, webm… |
| `Audio` | `audio` | mp3, wav, flac, ogg, m4a, aac… |
| `Archives` | `archives` | zip, rar, 7z, tar, gz, bz2, xz, iso… |
| `Programmes` | `programs` | exe, msi, bat, cmd, ps1, apk, code source… |
| `Divers` | `divers` | repli quand aucune catégorie ne correspond |

Les documents sont rangés dans des sous-dossiers de contenu : `Factures`, `Contrats`, `CV`, `Cours`, `Reçus`, `Administratif`, `Correspondance`, `Notes`, `Divers`.

### Conditions d'une règle

- `extensions` : liste sans point, comparée au nom du fichier **et** au type réel détecté ;
- `keywords` : mots-clés recherchés dans le nom, l'explication ou le texte extrait du document (accents et casse ignorés) ;
- `mime_types` : types MIME ou types réels détectés (`application/pdf`, `image/jpeg`, `document`, `image`…) ;
- `min_size_mb` / `max_size_mb` : bornes de taille (`0` = pas de borne) ;
- `kind` : famille de contenu. Une règle n'accepte que les fichiers compatibles avec sa famille, sauf `any` : un document ne peut jamais atterrir dans un dossier d'images, et inversement ;
- les valeurs d'une même famille sont des alternatives (OU), les familles renseignées se cumulent (ET) ;
- une règle avec mots-clés, types MIME ou taille est une **règle explicite** : elle est évaluée en premier, dans l'ordre de la liste ;
- `subfolders = true` sur un dossier `documents` active le classement par thème dans des sous-dossiers.

Tout est modifiable depuis l'écran **configuration** (sauvegarde automatique) ou directement dans `config.toml`. En cas de modification manuelle, redémarrez l'application : la configuration est relue au lancement, et une copie `config.toml.bak` est créée si le fichier est illisible.

## Mode d'emploi

1. **Analyser maintenant** (dashboard) : lance une passe en simulation. ColdSort parcourt la racine du dossier surveillé, ouvre chaque fichier pour vérifier sa signature binaire, extrait le texte des documents, applique les règles et écrit chaque décision dans l'historique avec le statut `simulé`. Aucun dossier n'est créé, aucun fichier n'est déplacé.
2. **Trier maintenant** : demande confirmation (si `confirm_before_move` ou `simulation_default` est actif), puis déplace réellement les fichiers. En confirmant, la simulation est désactivée pour les tris suivants. Les fichiers verrouillés ou en cours de téléchargement sont ignorés et retentés plus tard.
3. **Surveillance continue** : si elle est active, le moteur scrute le dossier à intervalle régulier (`watch_interval_secs`), attend qu'un fichier soit stable (`settle_secs`) et applique le mode en cours (simulation ou réel). Le bouton pause suspend cette surveillance sans fermer l'application.
4. **Historique** : filtrez, sélectionnez une ou plusieurs lignes déplacées, puis « annuler » ou « annuler la sélection ». Le fichier est remis à son emplacement d'origine ; si un fichier de même nom occupe déjà cet endroit, il est restauré sous un nom suffixé (`nom (1).pdf`) pour ne rien écraser.
5. **Export CSV** : exporte l'historique complet dans le répertoire de données.

## Algorithme de tri

Pour chaque fichier de la racine du dossier surveillé (les sous-dossiers ne sont pas parcourus), dans cet ordre :

1. **Vraie nature** — lecture des premiers octets (magic bytes / signatures binaires) sans faire confiance à l'extension : JPEG, PNG, GIF, WebP, HEIC/AVIF, MP4, MKV, MP3, FLAC, OGG, WAV, PDF, ZIP, RAR, 7z, gzip, ISO, exécutable PE/ELF/Mach-O, SQLite, formats bureautiques OOXML/ODF/EPUB, HTML, texte, code… Un `.docx` qui contient en réalité un JPEG est traité comme une image et rangé dans `Images`.
2. **Type de contenu concret** — document, image, vidéo, audio, archive, programme, code source, autre. Les archives ZIP sont inspectées pour distinguer DOCX, XLSX, PPTX, ODT, ODS, ODP, EPUB, APK/JAR.
3. **Analyse du contenu des documents** — extraction du texte (PDF via `pdf-extract`, DOCX/ODT/PPTX/EPUB via `zip` + `quick-xml`, XLS/XLSX/ODS via `calamine`, RTF/HTML/texte) puis score thématique : factures, contrats, CV, cours, reçus, administratif, correspondance, notes. Exemple : `facture_edf.pdf` est reconnu comme PDF, son texte contient « facture », « EDF », « kWh »… et il part dans `Documents/Factures`.
4. **Règles explicites de l'utilisateur** — les dossiers cibles dotés de mots-clés, types MIME ou bornes de taille sont testés en premier, dans l'ordre de la liste, et uniquement s'ils sont compatibles avec la famille réelle du fichier.
5. **IA locale si le résultat est ambigu** — si Ollama est activé et joignable, ColdSort envoie au modèle local le nom du fichier, son extension, son type réel et un extrait de texte (ou une miniature PNG encodée en base64 pour les images) et demande une catégorie parmi la liste des dossiers cibles compatibles. En cas d'échec, de délai dépassé ou de réponse invalide, le moteur retombe sur l'heuristique.
6. **Repli** — si aucune catégorie ne correspond : dossier `Divers` ou dossier « non trié » configuré (`fallback_mode = "unsorted"`).

Chaque décision est journalisée avec sa méthode (`règle`, `analyse`, `ia`), son statut et une explication lisible dans l'historique et dans `decisions.log`.

## IA locale avec Ollama (optionnelle)

ColdSort n'a besoin d'aucun service pour fonctionner. L'IA locale sert uniquement à départager les documents ou images ambigus.

1. Installez [Ollama](https://ollama.com/download) pour Windows.
2. Téléchargez un petit modèle gratuit, par exemple :
   ```powershell
   ollama pull qwen2.5:1.5b
   ```
   Modèles suggérés dans l'interface : `qwen2.5:1.5b`, `llama3.2:1b`, `gemma3:1b`, `phi3:mini`.
3. Dans ColdSort, écran **configuration**, section **ia locale · ollama** : activez l'interrupteur, choisissez le modèle, cliquez sur **« tester la connexion »**. L'adresse par défaut est `http://localhost:11434`.
4. Relancez une analyse : les fichiers ambigus sont envoyés au modèle local.

Garanties :

- l'adresse doit pointer vers la machine locale (`http://localhost`, `http://127.0.0.1` ou `http://[::1]`, tout port) ; toute autre adresse est refusée ;
- seuls le nom, l'extension, le type réel et un court extrait (ou une miniature) sont transmis, uniquement à Ollama sur votre machine ;
- aucune requête n'est envoyée si l'option est désactivée (état par défaut) ;
- en cas d'indisponibilité, le tri continue avec les heuristiques.

## Sécurité et robustesse

- **Simulation par défaut** : aucune création de dossier, aucun déplacement avant confirmation explicite.
- **Aucune suppression** : ColdSort ne supprime jamais un fichier utilisateur ; seuls des déplacements sont effectués.
- **Aucun écrasement** : si la destination existe, le nom reçoit un suffixe propre (`facture (1).pdf`, `facture (2).pdf`…).
- **Doublons** : comparaison SHA-256 avec les fichiers déjà déplacés vers la même destination ; un doublon est signalé et ignoré (aucune suppression).
- **Fichiers en cours de téléchargement** : extensions temporaires (`.crdownload`, `.part`, `.tmp`, `.download`, `.opdownload`, `.partial`), fichiers cachés et préfixes `~$` ignorés.
- **Fichiers verrouillés ou occupés** : détectés pendant l'analyse/déplacement, ignorés avec explication et nouvel essai lors d'une passe ultérieure.
- **Threads** : l'analyse, le tri, les annulations et le test Ollama tournent dans des threads séparés ; l'interface reste réactive et affiche une barre de progression.
- **Chemins longs et caractères spéciaux** : les chemins Windows longs sont préfixés (`\\?\`) au besoin ; les noms Unicode (accents, espaces, symboles) sont gérés ; les fichiers illisibles ou corrompus ne bloquent pas la passe.
- **Confinement** : seuls les fichiers de la racine du dossier surveillé sont traités ; les dossiers cibles et le dossier « non trié » ne sont jamais parcourus.
- **Journalisation** : chaque décision est écrite dans SQLite et dans `decisions.log`.
- **Confidentialité** : aucune télémétrie, aucun appel réseau en dehors de l'adresse locale Ollama si vous l'activez.

## Ligne de commande

```text
coldsort [options]

  --demo                       lance l'interface avec des données de démonstration (aucune action réelle)
  --screen <écran>             écran initial : dashboard, configuration ou historique
  --data-dir <dossier>         répertoire de données (par défaut : %APPDATA%\ColdSort)
  --screenshot <écran> <png>   capture réelle de l'interface en mode démo puis quitte
  --version                    affiche la version
  --help                       affiche l'aide
```

L'option `--screenshot` est celle qui a servi à produire les images de `docs/screenshots/` : elle démarre la vraie fenêtre egui, attend une seconde que l'interface soit dessinée, capture le tampon de rendu et enregistre un PNG.

## Architecture du projet

```text
coldsort/
├── .cargo/config.toml            lie la bibliothèque d'exécution C statique sous Windows
├── .github/workflows/build-windows.yml   tests, compilation Windows et publication de la release
├── Cargo.toml
├── Cargo.lock                    versions verrouillées des dépendances
├── README.md
├── examples/config.toml          exemple de configuration par défaut
├── docs/screenshots/             captures réelles (dashboard, configuration, historique)
└── src/
    ├── main.rs                   point d'entrée, options de ligne de commande, fenêtre eframe
    ├── lib.rs                    exports des modules (cœur testable sans interface)
    ├── ui.rs                     thème minimal monochrome (fond sombre, texte seul), boutons, interrupteurs, champs
    ├── app.rs                    état de l'application, logique d'interface, événements
    ├── app/
    │   ├── dash.rs               en-tête, pied de page, tableau de bord
    │   ├── config.rs             écran de configuration
    │   ├── history.rs            écran d'historique
    │   ├── modals.rs             modales et toast
    │   └── launch.rs             boucle eframe et helpers d'affichage
    ├── demo.rs                   jeu de données de démonstration pour --demo et --screenshot
    ├── model.rs                  types partagés (FileKind, Method, Status, Stats), formatage français
    ├── config.rs                 Settings/TargetFolder en TOML, valeurs par défaut, normalisation
    ├── detector.rs               détection par magic bytes, inspection ZIP/OOXML, type MIME
    ├── extractor.rs              extraction de texte (PDF, DOCX, ODT, PPTX, EPUB, XLSX, RTF, HTML…)
    ├── classifier.rs             scoring thématique des documents et seuil d'ambiguïté
    ├── ollama.rs                 client Ollama local (tags, chat, miniature PNG), validation d'adresse
    ├── history.rs                historique SQLite (rusqlite), requêtes, export CSV
    └── engine.rs                 moteur : types, analyse, déplacement, journal
        ├── planning.rs           choix de destination (règles, IA locale, repli)
        ├── runtime.rs            workers, annulation, surveillance continue
        └── tests.rs              tests unitaires du moteur
```

Le cœur (`detector`, `extractor`, `classifier`, `ollama`, `engine`, `history`, `config`) est indépendant de l'interface graphique et testable seul.

## Tests

```powershell
cargo test
```

La suite couvre notamment :

- **détection de type** : signatures binaires, faux `.docx` contenant un JPEG, archives ZIP/OOXML, incohérences extension/type ;
- **extraction de texte** : PDF, DOCX, ODT, PPTX, TXT, RTF, HTML, classeur corrompu sans panique ;
- **règles de tri** : `facture_edf.pdf` → `Documents/Factures`, compatibilité contenu/dossier, règles explicites prioritaires, repli `Divers` ou non trié, doublons, renommage `nom (1).pdf`, simulation sans effet de bord, déplacement réel, annulation simple et en lot, fichiers verrouillés, IA locale indisponible ;
- **configuration** : valeurs par défaut, parseur de l'exemple `examples/config.toml`, correspondance des conditions ;
- **historique** : schéma SQLite, statistiques, export CSV ;
- **Ollama** : validation d'adresses locales, analyse des réponses JSON, miniature PNG.

État actuel : **40 tests unitaires, tous verts** (`cargo test --lib`, exécutés aussi sur Windows par le workflow de release).

## Compilation release

```powershell
cargo build --release
```

Profil release : `opt-level = 3`, LTO « thin », `codegen-units = 1`, symboles retirés. Le résultat est `target\release\coldsort.exe`.

> Note : ce dépôt a été développé et vérifié dans un environnement Linux (tests unitaires, build release Linux et captures réelles via Xvfb). L'exécutable Windows est compilé et testé sur Windows par GitHub Actions (`build-windows.yml`, runner `windows-latest`), avec CRT statique, puis publié dans la release `v0.1.0` ; il peut aussi être compilé localement sous Windows avec la commande ci-dessus. Le code utilise `eframe` avec le backend `glow` (OpenGL), compatible Windows 10/11.

## Limitations connues

- **Déplacement sur le même volume uniquement** : ColdSort utilise `rename` et ne fait jamais de copie-puis-suppression. Un déplacement vers un autre disque est refusé avec une explication claire (le fichier reste en place) plutôt que de risquer une perte de données.
- **Racine du dossier surveillé uniquement** : les sous-dossiers existants de Téléchargements ne sont pas parcourus ; les dossiers cibles ne sont jamais réanalysés.
- **Extraction de texte** : PDF scannés (images sans texte) et formats propriétaires anciens (`.doc`, `.xls`, `.ppt` binaires) ne fournissent pas de texte ; ils retombent sur les règles, l'extension ou l'IA locale.
- **Historique des décisions** : l'annulation remet le fichier à sa place mais les déplacements effectués manuellement hors de ColdSort ne sont pas détectés au-delà d'une destination absente.
- **IA locale** : nécessite Ollama lancé séparément ; sans lui, l'interface le signale et le tri heuristique continue normalement.

---

*coldsort 0.1.0 — rust · egui · local · aucune donnée envoyée sur internet.*
