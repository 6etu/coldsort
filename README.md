# coldsort

**tri intelligent, local et réversible du dossier Téléchargements.**

ColdSort range votre dossier Téléchargements à votre place. Il regarde ce que contient vraiment chaque fichier — pas seulement son extension — prépare un **plan de tri complet** (destination, raison en français, preuves) et, en mode simulation par défaut, ne déplace rien avant que vous ne l'ayez relu et confirmé. Tout est annulable, rien n'est supprimé, rien ne quitte votre machine.

Application de bureau Windows, 100 % Rust (egui / eframe) : un seul exécutable, aucune installation, aucun compte, aucune télémétrie, aucune IA.

## Les 5 écrans

Les captures ci-dessous viennent du mode démo (`--demo` / `--screenshot`) : sur votre machine, dossiers et historique sont les vôtres.

| écran | capture |
| --- | --- |
| **trier** | ![trier](docs/screenshots/trier.png) |
| **plan** | ![plan](docs/screenshots/plan.png) |
| **règles** | ![règles](docs/screenshots/regles.png) |
| **journal** | ![journal](docs/screenshots/journal.png) |
| **réglages** | ![réglages](docs/screenshots/reglages.png) |

- **trier** — état du tri (simulation, réel durable, surveillance, pause), conséquences des interrupteurs affichées en permanence, compteurs (en attente, analysés, déplacés, espace dégagé, erreurs), un seul bouton primaire (« Analyser maintenant » ou « revoir le plan (N) »), bloc résultat du dernier tri avec « annuler ce tri (N) », derniers fichiers traités, répartition par destination, activité des 7 derniers jours ;
- **plan** — plan gelé de la dernière analyse, pleine page : résumé chiffré (à déplacer, doublons, ignorés, erreurs, à vérifier), lignes groupées par destination avec raison lisible et preuves repliables, sections doublons / ignorés / erreurs non cochables mais visibles, sélection prudente (décochée pour « à vérifier » et les replis Divers / non trié), tout cocher / ne rien cocher / par groupe, choix ponctuel simulation ou réel sans modifier le réglage durable, exécution avec progression et arrêt entre fichiers, puis retour à `trier` avec le bloc résultat. Sans plan, l'onglet `plan` est visible mais désactivé ;
- **règles** — dossiers cibles par ordre de priorité (badge numéroté, boutons monter / descendre), règles explicites (mots-clés, type MIME, bornes de taille) marquées « testée en premier », éditeur avec aides et section « avancé » repliable, sous-dossiers par thème réservés au type `documents`, avertissements de cohérence (extension hors type, sous-dossiers hors documents, repli, cible vide, bornes incohérentes), et carte « tester une règle » sur le nom seul (type et MIME déduits de l'extension ; taille et contenu signalés non évaluables) ;
- **journal** — recherche libre, filtres méthode / statut, pagination par 200 lignes (« afficher plus ») plafonnée à 1000 lignes (au-delà, affinez les filtres), détail dépliable par ligne (« pourquoi ce fichier est là ? », source, destination, méthode, statut, raison d'annulation possible ou impossible), double-clic pour ouvrir dans l'Explorateur, annulation ligne à ligne ou en lot (« remettre à l'origine (N) » avec confirmation, sur les lignes affichées), exports CSV et JSON des résultats filtrés ;
- **réglages** — dossier surveillé, options de tri (simulation par défaut, surveillance continue, renommer en cas de conflit, détecter les doublons, créer les dossiers manquants), repli (dossier Divers ou dossier non trié), surveillance et intervalles (validation à la sortie du champ, sur Entrée, en quittant l'écran ou à la fermeture ; valeurs invalides refusées et précédentes conservées), démarrage automatique Windows, export / import de configuration ; sauvegarde automatique dans `config.toml`.

## Télécharger

[Releases GitHub](https://github.com/6etu/coldsort/releases/latest) — Windows 10/11, 64 bits, CRT statique, rien à installer :

- [coldsort.exe](https://github.com/6etu/coldsort/releases/latest/download/coldsort.exe) — exécutable autonome ;
- [coldsort-windows-x64.zip](https://github.com/6etu/coldsort/releases/latest/download/coldsort-windows-x64.zip) — l'exécutable accompagné de son empreinte ;
- [coldsort.exe.sha256](https://github.com/6etu/coldsort/releases/latest/download/coldsort.exe.sha256) — empreinte SHA-256 seule.

## Premier lancement

1. lit `%APPDATA%\ColdSort\config.toml` (configuration par défaut créée si absente) ;
2. détecte votre dossier Téléchargements et prépare les dossiers cibles sous `Téléchargements\ColdSort\` — Documents, Images, Vidéos, Audio, Archives, Programmes, Divers ;
3. ouvre l'historique `%APPDATA%\ColdSort\history.db` ;
4. démarre en **mode simulation par défaut** : la surveillance analyse et journalise à blanc, rien ne bouge avant votre accord dans le plan.

| fichier (`%APPDATA%\ColdSort\`) | rôle |
| --- | --- |
| `config.toml` | configuration complète, lisible et modifiable à la main |
| `history.db` | historique SQLite des décisions |
| `decisions.log` | journal texte horodaté de chaque décision |
| `config.toml.bak` | sauvegarde de secours si la configuration est illisible |
| `coldsort_historique_*.csv` / `.json` | exports du journal (résultats filtrés) |
| `config_*.toml` | exports de configuration |

## Ce que le tri fait vraiment

Pour chaque fichier de la **racine** du dossier surveillé (les sous-dossiers ne sont pas parcourus) :

1. **vraie nature** — lecture des premiers octets, sans faire confiance à l'extension : un `.docx` qui contient en réalité un JPEG part dans `Images` ; les ZIP sont inspectés (DOCX, XLSX, PPTX, ODT, EPUB, APK…) ; un fichier vide est classé « fichier vide » (à vérifier) ;
2. **type de contenu** — document, image, vidéo, audio, archive, programme, code source ;
3. **contenu des documents** — extraction du texte (PDF, Word, ODT, tableurs, présentations, RTF, HTML) puis score thématique : factures, contrats, CV, cours, reçus, administratif, correspondance, notes ; un thème ambigu reste « à vérifier » ;
4. **règles explicites** — dossiers cibles dotés de mots-clés, types MIME ou bornes de taille, dans l'ordre de la liste (toujours testées avant les correspondances par extension) ;
5. **correspondance générique** — d'abord par extension / nature réelle, puis par nature seule si aucune extension ne correspond ;
6. **repli** — dossier `Divers` ou dossier « non trié » (`fallback_mode = "unsorted"`), toujours signalé « à vérifier ».

Le classement est **100 % heuristique, local et déterministe** : aucune IA, aucun appel réseau. Les anciennes sections `[ai]` et le champ `confirm_before_move` de `config.toml` sont lus pour compatibilité et ignorés.

## Le plan et la confirmation

- « Analyser maintenant » (ou `Ctrl+Entrée` sans plan) lance une analyse en simulation : cette analyse ne modifie rien sur le disque et journalise à blanc. La surveillance automatique, si elle est active en réel durable, peut de son côté continuer à trier. À la fin, le plan s'ouvre (ou reste accessible via l'onglet `plan`) ;
- le plan est **gelé** : il conserve les règles et le dossier du moment de l'analyse. Si les réglages changent, un bandeau « les règles ont changé — ré-analyser » bloque l'exécution jusqu'à une nouvelle analyse ;
- vous cochez/décochez les fichiers (par ligne, par destination, tout / rien) ; les lignes « à vérifier » et les replis sont décochés par défaut ;
- au pied du plan, radio « simulation · aucun déplacement » (rejouer l'analyse à blanc) ou « réel · ce tri seulement » : ce choix est ponctuel et **ne modifie jamais** le réglage durable « simulation par défaut » ; la conséquence est écrite en toutes lettres avant le clic ;
- l'exécution est progressive et s'arrête proprement entre deux fichiers ; les fichiers restants ne sont ni déplacés ni journalisés ;
- à la fin, retour à `trier` avec le bloc résultat : déplacés, ignorés, erreurs, non traités, raisons, et « annuler ce tri (N) » pour remettre ces fichiers à leur origine (chaque échec est retiré de la liste à annuler ; le détail fichier par fichier des échecs est visible dans le journal, bloc « dernière annulation ») ;
- la revue du plan vaut confirmation pour le tri manuel : aucune modale de confirmation générique en plus. La surveillance automatique, si elle est active en réel durable, trie sans revue.

## Sécurité et robustesse

- **aucune suppression**, **aucun écrasement** : en cas de conflit de nom, le fichier est renommé `facture (1).pdf` ; si le renommage automatique est désactivé, il est ignoré et reste en place ;
- **doublons** identiques (SHA-256) et images visuellement proches (empreinte perceptuelle, limitée aux images ≤ 40 mégapixels) signalés et laissés en place ;
- **autre disque** : déplacement par copie vérifiée (taille comparée avant la suppression de la source) ; si la copie échoue, la source reste en place ;
- **fichiers temporaires** (`.crdownload`, `.part`, `.tmp`, `~$…`) et **verrouillés** détectés, ignorés puis retentés ;
- **arrêt coopératif** entre deux fichiers (tri du plan et passe de surveillance) ;
- **surveillance continue** : événements système (`notify`) avec repli polling, intervalle et délai de stabilité réglables ; elle est suspendue pendant la revue et l'exécution d'un plan, la pause manuelle restant prioritaire ;
- **chemins longs** (`\\?\`) et **Unicode** gérés ; un fichier illisible ou corrompu ne bloque pas la passe ;
- **journalisation** systématique dans SQLite et `decisions.log` ; **aucune télémétrie** ;
- **barre des tâches** : clic gauche pour rouvrir, clic droit pour le menu « Quitter » ; la croix masque la fenêtre sans quitter ;
- **démarrage automatique** : entrée dans le registre `Run` de l'utilisateur courant, sans droits d'administrateur, synchronisée après un import de configuration.

## Raccourcis

- `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` : `trier` / `règles` / `journal` / `réglages` ;
- `Ctrl+Entrée` : ouvre le plan s'il existe, sinon lance l'analyse (simulation) et bascule sur le plan à la fin — jamais d'exécution directe ;
- `Ctrl+Maj+Entrée` : analyse en simulation et bascule sur le plan ;
- `Échap` : quitte l'écran `plan` pour revenir à `trier` (hors opération en cours).

## Ligne de commande

```text
coldsort [options]

  --demo                       lance l'interface avec des données de démonstration (aucune action réelle)
  --screen <écran>             écran initial : trier, plan, regles, journal ou reglages (alias : dashboard, accueil, configuration, historique)
  --window-size <LxH>          taille de la fenêtre au lancement (défaut : 1360x850, minimum : 1120x700)
  --data-dir <dossier>         répertoire de données (par défaut : %APPDATA%\ColdSort)
  --screenshot <écran> <png>   capture réelle de l'interface en mode démo puis quitte
  --version                    affiche la version
  --help                       affiche l'aide
```

L'interface tient à partir de **1120×700** ; `--window-size` est borné à ce minimum.

## Configuration

Exemple complet et commenté : [`examples/config.toml`](examples/config.toml). Tout se règle à l'écran (sauvegarde automatique) ou à la main dans `%APPDATA%\ColdSort\config.toml` — une modification manuelle est relue au redémarrage. Les bornes incohérentes (min > max) sont inversées et les cibles sans nom ou sans chemin sont désactivées au chargement.

Extrait :

```toml
watched_folder = "C:/Users/Teo/Downloads"
simulation_default = true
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
subfolders = true               # sous-dossiers de thème (Factures, CV, Cours…), réservés au type documents
enabled = true
```

Une règle qui porte des mots-clés, des types MIME ou des bornes de taille est évaluée en premier, dans l'ordre de la liste ; une règle n'accepte que les fichiers de sa famille (`kind`). Les conditions de familles différentes se cumulent (ET) ; dans une même liste, une seule valeur suffit (OU).

## Développement

Prérequis : [Rustup](https://rustup.rs) (stable, édition 2021) ; sous Windows, les Build Tools Visual Studio avec « Développement Desktop en C++ » (éditeur de liens MSVC).

```powershell
git clone https://github.com/6etu/coldsort.git
cd coldsort
cargo build --release     # -> target\release\coldsort.exe
cargo test --lib          # 79 tests
```

CI GitHub Actions :

- `.github/workflows/ci.yml` — `fmt --check`, `build --release`, publication de l'artifact `coldsort.exe`, `test --lib` sur `windows-latest`, à chaque push et pull request ;
- `.github/workflows/build-windows.yml` — sur push `main`, compile, teste et publie `coldsort.exe`, le zip et le SHA-256 dans la release `v<version>`.

```text
src/
├── main.rs            point d'entrée, options CLI, fenêtre eframe
├── lib.rs             exposition des modules (cœur + application)
├── ui.rs              thème monochrome, palette, widgets de base
├── app.rs             état de l'application, événements, raccourcis, options
├── app/
│   ├── launch.rs      boucle eframe, sauvegarde à la fermeture
│   ├── trier.rs       écran trier (bandeau, compteurs, résultat, activité)
│   ├── plan.rs        écran plan pleine page (revue, exécution annulable)
│   ├── regles.rs      écran règles (priorités, avertissements, test sur nom)
│   ├── journal.rs     écran journal (filtres, détail, annulations, exports)
│   ├── reglages.rs    écran réglages (dossier, options, intervalles, autostart)
│   ├── modals.rs      modales (import, sélecteur de dossier, confirmations)
│   └── widgets.rs     widgets partagés (cellules, filtres, image de capture)
├── demo.rs            jeu de données --demo / --screenshot
├── model.rs           types partagés, formatage français
├── config.rs          Settings / TargetFolder (TOML), défauts, normalisation
├── detector.rs        signatures binaires, inspection ZIP/OOXML, types MIME
├── extractor.rs       extraction de texte (PDF, DOCX, ODT, PPTX, EPUB, XLSX…)
├── classifier.rs      scoring thématique, seuil d'ambiguïté
├── history.rs         historique SQLite, exports CSV / JSON
├── autostart.rs       entrée Run du démarrage automatique Windows
├── tray.rs            icône et menu de la barre des tâches
└── engine.rs          moteur : analyse, déplacement, journal
    ├── planning.rs    choix de destination (règles, heuristiques, repli)
    ├── plan.rs        plan gelé : construction en simulation et exécution
    ├── runtime.rs     workers, annulation, surveillance continue
    └── tests.rs       tests unitaires du moteur
```

Le cœur (`detector`, `extractor`, `classifier`, `engine`, `history`, `config`) est indépendant de l'interface graphique et testable seul.

## Limitations connues

- **racine du dossier surveillé uniquement** : les sous-dossiers existants ne sont pas parcourus, les dossiers cibles ne sont jamais réanalysés ;
- **extraction de texte** : les PDF scannés et les anciens formats binaires (`.doc` et `.ppt`) n'ont pas de texte et retombent sur les règles et l'extension (les `.xls` sont lus via le moteur tableur) ;
- **historique** : les déplacements faits à la main ne sont pas suivis ; l'annulation d'une entrée dont le fichier a disparu échoue avec la raison exacte ;
- **annulation en lot** : la case « tout sélectionner (annulables affichés) », la sélection et « remettre à l'origine (N) » ne portent que sur les lignes filtrées annulables réellement affichées (page courante, 200 lignes par défaut, 1000 au maximum) ;
- **empreinte visuelle** : au-delà de 40 mégapixels, l'image n'est pas décodée pour l'empreinte perceptuelle ;
- **statut « annulé »** : une entrée déjà annulée ne peut pas l'être une seconde fois ; le détail du journal l'affiche « déjà annulé » et explique pourquoi.

---

*coldsort 0.1.6 — rust · egui · local · aucune donnée envoyée sur internet.*
