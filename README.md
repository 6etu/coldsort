# coldsort

[English](README.en.md)

ColdSort range votre dossier Téléchargements à votre place. Il regarde le contenu réel de chaque fichier, pas seulement son extension, puis il vous propose un plan de tri que vous relisez avant de confirmer. Rien ne bouge sans votre accord, et chaque déplacement peut être annulé.

Application Windows en Rust : un seul exécutable, aucune installation, aucun compte, aucune donnée envoyée sur internet.

## Les écrans

Les captures viennent du mode démo (`--demo`). Sur votre machine, vous verrez vos propres fichiers.

- **Trier** : l'état du tri, les compteurs et le bouton pour lancer une analyse.
- **Plan** : le détail fichier par fichier, avec la destination proposée et la raison du choix.
- **Règles** : les dossiers de destination, dans l'ordre où ils sont testés.
- **Journal** : l'historique de tous les déplacements, avec annulation possible fichier par fichier.
- **Réglages** : le dossier surveillé et les options de tri.

![Écran trier](docs/screenshots/trier.png)
![Écran plan](docs/screenshots/plan.png)
![Écran règles](docs/screenshots/regles.png)
![Écran journal](docs/screenshots/journal.png)
![Écran réglages](docs/screenshots/reglages.png)

## Télécharger

Dernière version sur la page des [releases GitHub](https://github.com/6etu/coldsort/releases/latest), pour Windows 10 et 11 en 64 bits. Il n'y a rien à installer : téléchargez `coldsort.exe`, placez-le où vous voulez et lancez-le.

La page de release propose aussi un fichier `.zip` (l'exécutable et son empreinte SHA-256) et le fichier `.sha256` seul, si vous voulez vérifier l'intégrité du téléchargement.

## Premier lancement

1. ColdSort lit votre dossier Téléchargements et crée, dedans, un dossier `ColdSort\` avec les destinations par défaut : Documents, Images, Vidéos, Audio, Archives, Programmes et Divers.
2. La configuration démarre en mode simulation. La surveillance peut analyser et noter ce qu'elle ferait, mais aucun fichier n'est déplacé avant votre confirmation dans le plan.
3. Cliquez sur « Analyser maintenant » pour voir une première proposition de tri, puis relisez-la dans le plan.

La fenêtre se ferme avec la croix ? ColdSort reste alors en arrière-plan, dans la zone de notification de Windows. Un clic gauche sur son icône rouvre la fenêtre. Un clic droit ouvre un menu avec « Ouvrir ColdSort » et « Quitter ». Pour arrêter complètement le programme, passez par ce menu.

## Comment ça marche

1. **Analyse** : ColdSort examine les fichiers à la racine du dossier surveillé. Il lit les premiers octets pour connaître la vraie nature du fichier, et il extrait le texte des documents (PDF, Word, tableurs, présentations) pour repérer les factures, contrats, CV ou cours.
2. **Plan** : chaque fichier reçoit une destination, une raison en français et, quand c'est utile, des preuves. Les cas ambigus sont marqués « à vérifier » et décochés par défaut.
3. **Confirmation** : vous cochez ce que vous acceptez. Vous pouvez aussi choisir, pour ce tri seulement, entre simulation (aucun déplacement) et tri réel. Ce choix ponctuel ne change pas votre réglage durable.
4. **Tri réel** : les fichiers cochés sont déplacés, un par un. Le résultat s'affiche ensuite sur l'écran Trier, avec un bouton pour annuler tout le tri d'un coup.
5. **Journal** : chaque décision est enregistrée. Vous pouvez y annuler un déplacement précis, des mois plus tard s'il le faut.

Le classement est fait localement, par des règles que vous pouvez modifier dans l'écran Règles. Il n'y a ni intelligence artificielle, ni appel réseau.

## Sécurité

- ColdSort déplace les fichiers, il ne les supprime jamais.
- En cas de conflit de nom, le fichier est renommé, par exemple `facture (1).pdf`. Rien n'est écrasé.
- Chaque fichier peut être remis à sa place d'origine depuis le journal, ligne par ligne.
- Les fichiers en cours de téléchargement ou verrouillés sont ignorés, puis réessayés plus tard.
- Si le fichier doit changer de disque, il est copié puis vérifié avant que l'original soit retiré. Si la copie échoue, l'original reste en place.
- Aucune donnée ne quitte votre machine : pas de compte, pas de télémétrie.

## Raccourcis

| Raccourci | Action |
| --- | --- |
| `Ctrl+1` à `Ctrl+4` | Aller aux écrans Trier, Règles, Journal, Réglages |
| `Ctrl+Entrée` | Ouvrir le plan, ou lancer une analyse en simulation qui l'ouvrira |
| `Ctrl+Maj+Entrée` | Lancer une analyse en simulation et ouvrir le plan |
| `Échap` | Quitter le plan pour revenir à l'écran Trier |

## Options en ligne de commande

| Option | Effet |
| --- | --- |
| `--demo` | Lance l'interface avec des données de démonstration |
| `--screen <écran>` | Écran de départ : `trier`, `plan`, `regles`, `journal` ou `reglages` |
| `--window-size <LxH>` | Taille de la fenêtre au lancement (défaut 1360x850, minimum 1120x700) |
| `--data-dir <dossier>` | Dossier des données (défaut : `%APPDATA%\ColdSort`) |
| `--screenshot <écran> <png>` | Enregistre une capture de l'interface en mode démo, puis quitte |
| `--version` | Affiche la version |
| `--help` | Affiche l'aide |

## Configuration

Les réglages se trouvent dans `%APPDATA%\ColdSort\config.toml`. Le fichier est créé au premier lancement si nécessaire, et il est sauvegardé automatiquement dès que vous changez une option à l'écran. Vous pouvez aussi le modifier à la main : il est relu au démarrage suivant.

La langue de l'interface se choisit dans l'écran Réglages (section « langue », Français / English) et est enregistrée sous `lang = "fr"` ou `lang = "en"` dans ce même fichier. Les anciens fichiers sans ce champ démarrent en français.

Un exemple complet et commenté est fourni dans [`examples/config.toml`](examples/config.toml). En bref, le fichier indique le dossier surveillé, les options de tri (simulation par défaut, surveillance continue, renommage des conflits, détection des doublons) et la liste des dossiers cibles avec leurs extensions, mots-clés et bornes de taille.

Dans le même dossier `%APPDATA%\ColdSort\`, vous trouverez aussi :

| Fichier | Rôle |
| --- | --- |
| `config.toml` | Vos réglages, lisibles et modifiables à la main |
| `history.db` | L'historique des décisions, utilisé par l'écran Journal |
| `decisions.log` | Un journal texte horodaté de chaque décision |

## Développement

Prérequis : [Rustup](https://rustup.rs) en version stable, et sous Windows les Build Tools Visual Studio avec « Développement Desktop en C++ ».

```powershell
git clone https://github.com/6etu/coldsort.git
cd coldsort
cargo build --release   # produit target\release\coldsort.exe
cargo test --lib        # lance les tests
```

Le code est rangé ainsi : `src/main.rs` pour le lancement et les options, `src/app/` pour les cinq écrans, `src/engine/` pour le moteur de tri (analyse, plan, déplacements), et les modules `detector`, `extractor`, `classifier`, `history` et `config` pour la reconnaissance des fichiers, l'extraction de texte, le classement, l'historique et les réglages. Le moteur tourne sans interface graphique, ce qui le rend testable à part.

## Limitations connues

- Seuls les fichiers à la racine du dossier surveillé sont triés. Les sous-dossiers existants ne sont pas parcourus.
- Les PDF scannés (des images de pages) n'ont pas de texte extractible : ColdSort retombe alors sur le nom et l'extension du fichier.
- Les déplacements faits à la main, hors de ColdSort, ne sont pas suivis. Si un fichier a disparu, son annulation échoue et le journal explique pourquoi.
- La détection d'images quasi identiques devient plus lente sur les très grandes images, et elle est désactivée au-delà de 40 mégapixels.

---

*coldsort 0.1.6 : Rust, egui, 100 % local.*
