# coldsort

**tri intelligent, local et réversible du dossier Téléchargements.**

ColdSort range votre dossier Téléchargements à votre place. Il regarde ce que contient vraiment chaque fichier — pas seulement son extension — lui choisit un dossier cible et le déplace après votre accord. Tout est annulable, rien n'est supprimé, rien ne quitte votre machine.

Application de bureau Windows, 100 % Rust (egui / eframe) : un seul exécutable, aucune installation, aucun compte, aucune télémétrie.

![dashboard](docs/screenshots/dashboard.png)

## Ce qu'il fait

- **vraie nature des fichiers** : signatures binaires (PDF, images, vidéos, audio, archives, exécutables…), inspection des archives OOXML/ODF/EPUB, extraction du texte des documents (PDF, Word, ODT, tableurs, présentations, RTF, HTML) ;
- **rangement par règles ou par thème** : dossiers cibles configurables (extensions, mots-clés, types MIME, bornes de taille, sous-dossiers de contenu) ; pour les documents, le thème (factures, contrats, CV, cours, reçus, administratif…) affine la destination ;
- **simulation par défaut** : « Analyser maintenant » affiche le plan proposé — fichier, destination, explication — et vous cochez ce que vous voulez exécuter ; « Trier maintenant » déplace réellement ;
- **réversible** : chaque déplacement est journalisé (SQLite + `decisions.log`) ; l'écran historique annule ligne par ligne ou en lot, y compris entre disques ;
- **prudent** : aucun écrasement (`facture (1).pdf`), doublons repérés par SHA-256 et empreinte visuelle, fichiers verrouillés ou en cours de téléchargement ignorés puis retentés, arrêt propre d'un tri en cours ;
- **surveillance continue** : le dossier est suivi en temps réel (événements système, repli polling) ; l'application vit dans la barre des tâches.

## Télécharger

[Releases GitHub](https://github.com/6etu/coldsort/releases/latest) — Windows 10/11, 64 bits, CRT statique, rien à installer :

- [coldsort.exe](https://github.com/6etu/coldsort/releases/latest/download/coldsort.exe) — exécutable autonome ;
- [coldsort-windows-x64.zip](https://github.com/6etu/coldsort/releases/latest/download/coldsort-windows-x64.zip) — l'exécutable accompagné de son empreinte ;
- [coldsort.exe.sha256](https://github.com/6etu/coldsort/releases/latest/download/coldsort.exe.sha256) — empreinte SHA-256 seule.

## Premier lancement

1. lit `%APPDATA%\ColdSort\config.toml` (configuration par défaut créée si absente) ;
2. détecte votre dossier Téléchargements et crée les dossiers cibles sous `Téléchargements\ColdSort\` — Documents, Images, Vidéos, Audio, Archives, Programmes, Divers ;
3. ouvre l'historique `%APPDATA%\ColdSort\history.db` ;
4. démarre en **mode simulation** : rien ne bouge avant votre accord.

| fichier (`%APPDATA%\ColdSort\`) | rôle |
| --- | --- |
| `config.toml` | configuration complète, lisible et modifiable à la main |
| `history.db` | historique SQLite des décisions |
| `decisions.log` | journal texte horodaté de chaque décision |
| `config.toml.bak` | sauvegarde de secours si la configuration est illisible |
| `coldsort_historique_*.csv` / `.json` | exports de l'historique |
| `config_*.toml` | exports de configuration |

## Les trois écrans

| dashboard | configuration | historique |
| --- | --- | --- |
| ![dashboard](docs/screenshots/dashboard.png) | ![configuration](docs/screenshots/configuration.png) | ![historique](docs/screenshots/historique.png) |

- **dashboard** — compteurs (analysés, déplacés, en attente, erreurs, espace libéré), état du tri (simulation ou réelle, surveillance), derniers fichiers traités avec méthode et statut, répartition par destination, activité des 7 derniers jours ;
- **configuration** — dossier surveillé, options de tri, dossiers cibles et leurs conditions, repli, démarrage automatique, export / import ; sauvegarde automatique dans `config.toml` ;
- **historique** — recherche libre, filtres par méthode et par statut, annulation par ligne ou en lot, double-clic pour ouvrir le fichier ou son dossier, export CSV et JSON.

Les captures viennent du mode démo (`--demo`) : sur votre machine, dossiers et historique sont les vôtres.

## Configuration

Exemple complet et commenté : [`examples/config.toml`](examples/config.toml). Tout se règle à l'écran (sauvegarde automatique) ou à la main dans `%APPDATA%\ColdSort\config.toml` — une modification manuelle est relue au redémarrage.

Extrait :

```toml
watched_folder = "C:/Users/Teo/Downloads"
simulation_default = true
confirm_before_move = true
continuous_watch = true
rename_conflicts = true
detect_duplicates = true
fallback_mode = "divers"        # "divers" ou "unsorted"
watch_interval_secs = 3
settle_secs = 2

[[targets]]
name = "Documents"
path = "C:/Users/Teo/Downloads/ColdSort/Documents"
kind = "documents"              # documents, images, videos, audio, archives, programs, divers, any
extensions = ["pdf", "docx", "odt", "txt", "xlsx", "pptx", "csv", "epub"]
keywords = []
mime_types = []
min_size_mb = 0.0
max_size_mb = 0.0
subfolders = true               # sous-dossiers de contenu (Factures, CV, Cours…)
enabled = true
```

Une règle qui porte des mots-clés, des types MIME ou des bornes de taille est évaluée en premier, dans l'ordre de la liste ; une règle n'accepte que les fichiers de sa famille (`kind`). Les anciennes sections `[ai]` sont lues et ignorées (compatibilité).

- **démarrage automatique** : entrée dans `Run` de l'utilisateur courant (Windows) ou `~/.config/autostart` (Linux), sans droits d'administrateur ;
- **barre des tâches** : clic gauche pour rouvrir la fenêtre, clic droit pour le menu « Quitter » ; la croix masque la fenêtre sans quitter (Windows et Linux).

## Raccourcis

- `Ctrl+Entrée` : trier (confirmation selon les options) ;
- `Ctrl+Maj+Entrée` : analyser en simulation ;
- `Ctrl+1` / `Ctrl+2` / `Ctrl+3` : dashboard / configuration / historique ;
- `Échap` : fermer l'aperçu du plan.

## Ligne de commande

```text
coldsort [options]

  --demo                       interface avec des données de démonstration (aucune action réelle)
  --screen <écran>             écran initial : dashboard, configuration ou historique
  --data-dir <dossier>         répertoire de données (par défaut : %APPDATA%\ColdSort)
  --screenshot <écran> <png>   capture réelle de l'interface en mode démo puis quitte
  --version                    affiche la version
  --help                       affiche l'aide
```

## Comment le tri décide

Pour chaque fichier de la racine du dossier surveillé (les sous-dossiers ne sont pas parcourus) :

1. **vraie nature** — lecture des premiers octets, sans faire confiance à l'extension : un `.docx` qui contient en réalité un JPEG part dans `Images` ;
2. **type de contenu** — document, image, vidéo, audio, archive, programme, code source ; les archives ZIP sont inspectées (DOCX, XLSX, PPTX, ODT, EPUB, APK…) ;
3. **contenu des documents** — extraction du texte puis score thématique : factures, contrats, CV, cours, reçus, administratif, correspondance, notes ;
4. **règles explicites** — dossiers cibles dotés de mots-clés, types MIME ou bornes de taille, dans l'ordre de la liste ;
5. **repli** — dossier `Divers` ou dossier « non trié » (`fallback_mode = "unsorted"`).

Le classement est **100 % heuristique, local et déterministe** : aucune IA, aucun appel réseau. Quand le thème d'un document reste ambigu, la décision le signale et laisse le fichier à vérifier.

## Sécurité et robustesse

- **simulation par défaut** et confirmation avant déplacement ;
- **aucune suppression**, **aucun écrasement** : les conflits de nom reçoivent un suffixe (`facture (1).pdf`) ;
- **doublons** identiques (SHA-256) et visuels signalés et ignorés ;
- **fichiers temporaires** (`.crdownload`, `.part`, `.tmp`, `~$…`) et **verrouillés** détectés, ignorés puis retentés ;
- **confinement** : seuls les fichiers de la racine du dossier surveillé sont traités ;
- **chemins longs** (`\\?\`) et **Unicode** gérés ; un fichier illisible ou corrompu ne bloque pas la passe ;
- **journalisation** systématique dans SQLite et `decisions.log` ; **aucune télémétrie**.

## Développement

Prérequis : [Rustup](https://rustup.rs) (stable, édition 2021) ; sous Windows, les Build Tools Visual Studio avec « Développement Desktop en C++ » (éditeur de liens MSVC).

```powershell
git clone https://github.com/6etu/coldsort.git
cd coldsort
cargo build --release     # -> target\release\coldsort.exe
cargo test --lib          # 69 tests
```

CI GitHub Actions :

- `.github/workflows/ci.yml` — `fmt --check`, `build --release`, `test --lib` sur `windows-latest`, à chaque push et pull request ;
- `.github/workflows/build-windows.yml` — sur push `main`, compile, teste et publie `coldsort.exe`, le zip et le SHA-256 dans la release `v<version>`.

```text
src/
├── main.rs            point d'entrée, options, fenêtre eframe
├── ui.rs / app.rs     thème monochrome, état et logique d'interface
├── app/               dash, config, history, modals, launch
├── demo.rs            jeu de données --demo / --screenshot
├── model.rs           types partagés, formatage français
├── config.rs          Settings / TargetFolder (TOML), défauts, normalisation
├── detector.rs        magic bytes, inspection ZIP/OOXML, types MIME
├── extractor.rs       extraction de texte (PDF, DOCX, ODT, PPTX, EPUB, XLSX…)
├── classifier.rs      scoring thématique, seuil d'ambiguïté
├── history.rs         historique SQLite, exports CSV / JSON
└── engine.rs          moteur : analyse, déplacement, journal
    ├── planning.rs    choix de destination (règles, heuristiques, repli)
    ├── plan.rs        plan gelé : construction en simulation et exécution
    ├── runtime.rs     workers, annulation, surveillance continue
    └── tests.rs       tests unitaires du moteur
```

Le cœur (`detector`, `extractor`, `classifier`, `engine`, `history`, `config`) est indépendant de l'interface graphique et testable seul.

## Limitations connues

- **déplacement sur le même volume uniquement** : un déplacement vers un autre disque est refusé avec une explication claire (le fichier reste en place) ;
- **racine du dossier surveillé uniquement** : les sous-dossiers existants ne sont pas parcourus, les dossiers cibles ne sont jamais réanalysés ;
- **extraction de texte** : les PDF scannés et les anciens formats binaires (`.doc`, `.xls`, `.ppt`) n'ont pas de texte et retombent sur les règles et l'extension ;
- **historique** : un fichier déplacé manuellement hors de ColdSort n'est pas détecté au-delà d'une destination absente.

---

*coldsort 0.1.5 — rust · egui · local · aucune donnée envoyée sur internet.*
