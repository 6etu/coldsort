# ColdSort — refonte structurelle : design

Date : 2026-12-29 · Approche choisie par l'utilisateur : **B (refonte structurelle)**
Statut : **approuvé** — design et moodboard (`docs/moodboard/`) validés par
l'utilisateur le 2026-12-29, accent ambre signal (§1.5) inclus.

## 1. Intent et pourquoi

ColdSort trie les Téléchargements en local, en simulation par défaut, de façon
réversible (`README.md:5-11`). Le moteur est fiable ; ce qui ne l'est pas encore,
c'est la **compréhension par un nouvel utilisateur Windows** de ce que l'app va
faire, pourquoi, et comment revenir en arrière.

L'utilisateur a validé quatre décisions qui cadrent tout le reste :

1. **Identité : garder et densifier** le monochrome actuel (noir, monospace,
   minuscules, coins nets, zéro couleur/animation/décoration —
   `src/ui.rs:9-22`, `README.md:7`). Pas de nouvelle DA.
2. **Ordre de priorité** : le moment du tri d'abord, puis la vue d'ensemble,
   puis configuration/historique.
3. **Anti-slop double** : ni le SaaS générique (dégradés, cartes arrondies,
   buzzwords, émojis), ni le « beau mais vide » (joli, mais décisions
   illisibles et sans feedback). Chaque écran doit aider à décider.
4. **Public** : d'autres utilisateurs Windows qui découvrent l'app, pas
   seulement l'auteur. La première ouverture doit être évidente sans lire le
   README.
5. **Accent unique ambre signal `#E8A33D`** (décision utilisateur après
   recherche web sourcée et audit de Mira) : une seule signification —
   « actif maintenant / demande une action immédiate » — et une whitelist
   fermée : piste du toggle activé, soulignement de l'onglet actif,
   contour de focus clavier, remplissage de la barre du job en cours
   (jamais les barres de répartition statiques), petit carré de statut
   « à vérifier » ou erreurs > 0 toujours doublé de son libellé texte.
   Budget ≤ 5 % de la surface ; l'app reste ≥ 95 % monochrome. Contraste
   mesuré (WCAG) : 9,18:1 sur `#0A0A0A`, 8,95:1 sur `#0E0E0E` — au-delà du
   seuil AAA petit texte. Interdit : fonds et bordures de cartes, texte
   courant et titres, liens, logo, bouton primaire (il reste blanc
   inversé), succès/erreurs/danger (monochrome + tags texte), texte blanc
   sur l'accent, dégradés et toute teinte dérivée. Le moodboard validé
   illustre la base monochrome ; l'accent s'y superpose selon cette
   whitelist aux lots concernés.

## 2. Constats (audits lecture seule de l'équipe, 2026-12-29)

### 2.1 Critique — le plan validé n'est pas le plan exécuté (Soren)

L'exécution du plan re-planifie chaque fichier (re-détection, re-classement,
rappel IA) au lieu d'exécuter la décision simulée et cochée
(`src/app/modals.rs:294-304` → `src/engine.rs:519-546`). La destination réelle
peut donc différer silencieusement de celle validée à l'écran. C'est le défaut
n°1 à corriger, avant tout travail d'écran.

Constats satellites du même flux :

- l'explication est tronquée à 90 caractères et visible seulement au survol
  dans l'aperçu (`src/app/modals.rs:246-256`) ;
- doublons, ignorés et erreurs de la simulation sont absents du plan
  (`src/app.rs:760-763`) ;
- la confiance IA est acceptée sans seuil, avec un défaut inventé à 0,5
  (`src/engine/planning.rs:185-201`, `src/ollama.rs:242`) ;
- tout est coché par défaut (`src/app.rs:780-782`) ;
- « Trier maintenant » désactive durablement la simulation comme effet de bord
  (`src/app.rs:889-895`) ;
- aucun arrêt possible pendant un job manuel ;
- l'annulation est reléguée à l'écran historique et ses échecs par fichier ne
  sont jamais affichés (`src/engine/runtime.rs:245-249`).

### 2.2 Écrans actuels (Mira)

À préserver, car c'est l'âme actuelle : palette monochrome (`src/ui.rs:9-22`),
monospace (`src/ui.rs:27-33`), coins nets et sans ombre
(`src/ui.rs:50-53,102-116`), bouton primaire en inversion vidéo
(`src/ui.rs:184-190`), logo « > » (`src/ui.rs:488-498`), statuts entre
crochets (`src/app/dash.rs:185`).

À corriger :

- aperçu du plan sans résumé chiffré ni pied d'exécution compté
  (`src/app/modals.rs:114,156-276`) ; confirmation sans nombre de fichiers,
  avertissement réduit à un simple chip (`src/app/modals.rs:437,442`) ;
- toggles du dashboard sans conséquence affichée (`src/app/dash.rs:180-207`) ;
  « espace libéré » trompeur (`src/app/dash.rs:289-292`) ; compteur
  « en attente » non actionnable ;
- aides de configuration uniquement au survol (`src/app/launch.rs:132`) ;
  erreur de dossier sans tag `[erreur]` (`src/app/config.rs:96-99`) ;
  priorité des règles reléguée en pied de carte (`src/app/config.rs:561-566`) ;
- radius 8 parasite dans l'historique (`src/app/history.rs:75,171`), dates
  tronquées (`src/app/history.rs:278`), bouton Danger répété par ligne
  (`src/app/history.rs:312`) ;
- les captures `docs/screenshots/` sont en retard sur le code (aperçu du
  plan, démarrage auto, exports JSON absents des PNG).

### 2.3 Configuration et historique (Nadia)

Bien expliqué aujourd'hui : dossier surveillé/racine, repli, mots-clés,
Ollama et vie privée. Jargon nu ou caché au survol : les 6 toggles
(`src/app/launch.rs:118-132`), MIME, le verrou `kind`, la priorité `^v`,
« fichiers stables ».

Risques silencieux à rendre visibles (sans changer la sémantique) :

- incohérence kind/extensions non signalée ;
- ajouter un critère = restreindre (ET) : non dit ;
- la nature réelle prime sur l'extension : non dit ;
- repli Divers désactivé → bascule en « non trié » sans avertissement
  (`src/engine/planning.rs:301-316`) ;
- `subfolders` sans effet hors Documents : non dit.

Historique : le « pourquoi » est tronqué à 52 caractères et visible seulement
au survol (`src/app/history.rs:286-288`) ; méthodes/statuts non définis ;
exports filtrés non annoncés comme tels ; raison d'un « — » non annulable
absente.

### 2.4 Vérification (Jonas)

- `cargo test` / `cargo test --lib` échouent ici avant tout test :
  `linker link.exe not found`, toolchain `x86_64-pc-windows-msvc` sans
  Visual Studio/Build Tools C++ (`vswhere` = `[]`). Le « 40 tests verts » du
  README (`README.md:321`) n'est donc **pas vérifiable sur cette machine** ;
  le comptage statique donne 46 `#[test]`. Aucune affirmation de tests verts
  ne sera faite sans exécution réelle (CI `windows-latest` du workflow
  existant, ou machine avec Build Tools installé par l'utilisateur).
- Zéro test sur `src/app/`, `src/ui.rs`, `src/app/modals.rs` : la refonte UI
  sera vérifiée par captures `--screenshot` avant/après et parcours `--demo`,
  pas par des tests unitaires UI.
- Le mode `--screenshot` est reproductible (données démo en mémoire, capture
  après 1 s, fenêtre 1360×850), à horodatage relatif près.

## 3. Objectifs, non-objectifs, anti-objectifs

### Objectifs

1. **Invariant de confiance** : le plan exécuté est exactement le plan
   approuvé à l'écran. Aucune re-planification silencieuse.
2. **Compréhension en 10 secondes** sur l'écran d'accueil : mode actuel
   (simulation ou réel), combien de fichiers attendent, quelle action next.
3. **Chaque décision est lisible** : destination + pourquoi en une phrase
   complète, visible sans survol, dans le plan comme dans le journal.
4. **Aucun effet de bord caché** : un bouton ne change pas un réglage durable
   sans le dire avant ; un export le dit quand il est filtré ; une règle qui
   ne peut pas matcher le dit.
5. **Retour arrière immédiat** : après un tri, « annuler ce tri (N) » est
   proposé sur place, avec les échecs par fichier affichés.

### Non-objectifs

- Pas de changement du format `config.toml` (source de vérité, sauvegarde
  automatique inchangées), ni du schéma SQLite, ni des garanties actuelles
  (aucune suppression, aucun écrasement, simulation par défaut,
  aucun appel réseau — l'IA locale est retirée, §6.6).
- Pas de nouvelle dépendance sans justification par rapport à un besoin
  démontré des lots.
- Pas d'IA, locale ou distante, dans cette refonte (§6.6) : aucun modèle
  embarqué n'est introduit en douce sous prétexte de vitesse.
- Pas de balayage récursif des sous-dossiers (limite documentée
  `README.md:336` inchangée). La copie inter-volume existe déjà (copie
  vérifiée puis suppression de la source, `src/engine.rs:245-276`) —
  contrairement à `README.md:335`, périmé : le README sera corrigé au lot 5
  et ce comportement ne doit pas régresser.

### Anti-objectifs (ce qui ferait échouer la refonte même si elle « marche »)

- Introduire une couleur décorative, un arrondi SaaS, un dégradé, un émoji
  ou une icône décorative — seule exception : l'accent ambre signal de
  §1.5, strictement dans sa whitelist fermée.
- Rendre un seul écran plus beau sans le rendre plus compréhensible.
- Faire perdre à un testcase existant sa couverture sans équivalent.

## 4. Approches considérées

- **A — Densifier sans changer de peau** (écartée par l'utilisateur) :
  même structure à 3 écrans, travail uniquement sur hiérarchie et feedback.
  Plus sûr, mais ne règle pas la structure (plan en modale, dashboard et
  tri séparés, config fourre-tout).
- **B — Refonte structurelle (choisie)** : nouvelle navigation en 4 écrans,
  plan comme étape pleine page, découpage de `app.rs`, invariant « plan
  gelé » côté moteur. Contrepartie acceptée : plus risquée et plus lente,
  risque de régression UI non couvert par des tests — d'où les lots
  incrémentaux et les captures avant/après (§7).
- **C — Polish visuel seul** (écartée) : `src/ui.rs` uniquement. C'est le
  « beau mais vide » rejeté par l'utilisateur.

## 5. Nouvelle structure d'écrans

Navigation actuelle : `dashboard / configuration / historique`
(`src/app.rs:35-59`), raccourcis Ctrl+1/2/3.

Nouvelle navigation (libellés minuscules, même idiome) :

| Écran | Rôle | Remplace |
|---|---|---|
| `trier` | Accueil + état + compteurs + boutons analyser/trier + accès au plan + résultat du dernier tri avec annulation directe | dashboard |
| `plan` | Étape pleine page de revue du plan gelé, groupé par destination | modale d'aperçu (`src/app/modals.rs`) |
| `règles` | Dossiers cibles édités comme des règles lisibles, avec aides permanentes et avertissements | partie configuration |
| `journal` | Historique filtrable, détail « pourquoi ce fichier est là », annulation avec retours par fichier, exports annoncés filtrés/non filtrés | historique |
| `réglages` | Options d'app (surveillance, simulation par défaut, démarrage auto), dossier surveillé, repli, exports/imports de config. Aucune section IA (§6.6) | reste de configuration |

Décisions de compatibilité :

- `--screen dashboard|configuration|historique` et les anciens noms restent
  acceptés comme alias (`dashboard`→`trier`, `configuration`→`réglages`,
  `historique`→`journal`) ; nouveaux noms : `trier`, `plan`, `regles`,
  `journal`, `reglages` (sans accents, ASCII).
- Raccourcis : Ctrl+1 `trier`, Ctrl+2 `règles`, Ctrl+3 `journal`,
  Ctrl+4 `réglages` ; Ctrl+Maj+Entrée analyser (inchangé) ;
  Ctrl+Entrée ouvre le plan s'il existe, sinon lance l'analyse — il
  n'exécute jamais directement (l'exécution reste le bouton compté du
  plan, §6.3b) ; Échap quitte le plan (inchangé).
- `plan` n'est pas un onglet toujours visible : accessible quand un plan en
  simulation existe, et toujours après une analyse. Le builder tranche le
  détail d'affichage (onglet désactivé vs masqué) — contrainte : jamais
  d'écran vide incompréhensible.

### Écran `trier` (priorité 2 de l'utilisateur, mais livré avec le plan)

- Bandeau d'état permanent qui dit la conséquence, pas seulement le mode :
  `[simulation] aucun fichier n'est déplacé, chaque décision est journalisée`
  aujourd'hui (`src/app/dash.rs`) → conserver l'idiome `[mode]` et ajouter
  la conséquence des toggles surveillance/simulation en texte permanent
  (plus de tooltip seul).
- Compteurs hiérarchisés : « en attente » devient actionnable (bouton vers
  analyser/plan) ; « espace libéré » renommé pour dire ce qu'il mesure
  (« espace dégagé du dossier surveillé ») ou retiré s'il reste ambigu.
- Bouton primaire compté quand un plan existe (« trier la sélection (N) »).
  Règle générale d'écran, valable partout : **un seul bouton primaire visible
  à la fois** (aujourd'hui trois peuvent coexister : `dash.rs:125`,
  `dash.rs:334`, `modals.rs:114` — la hiérarchie se dilue).
- Après exécution : bloc résultat listant déplacés, ignorés, erreurs avec
  raisons, et action « annuler ce tri (N) » sur place.

### Écran `plan` (priorité 1)

Le cœur de la refonte. Une passe d'analyse (bouton « analyser maintenant »)
produit un **plan gelé** (§6) affiché en pleine page :

- résumé en tête, chiffré : `N à déplacer · N doublons · N ignorés · N erreurs`
  — les catégories aujourd'hui absentes du plan (`src/app.rs:760-763`)
  deviennent des sections visibles et non cochables ;
- lignes groupées par destination, chaque ligne : nom du fichier, destination
  complète, **pourquoi en phrase complète visible** (pas tronquée, pas au
  survol), méthode (`règle`/`analyse` ; `ia` n'existe plus que dans les
  anciennes entrées d'historique), taille ;
- explication en deux niveaux (constat Soren : aujourd'hui une seule phrase
  concaténée tronquée à 90 caractères, dont les 90 premiers sont du jargon) :
  ligne 1 = raison en français clair, sans score, MIME, SHA-256 ni
  « heuristique » (« analyse du contenu » à la place) ; détail technique
  (preuves : mot-clé trouvé, type réel détecté…) repliable sous la ligne ;
- sélection prudente par défaut : seules les décisions confiantes sont
  cochées ; ambiguës et replis Divers/non trié sont **décochées**, avec un
  compteur « N à vérifier » en tête de plan — l'utilisateur peut les cocher
  manuellement s'il les accepte ; doublons/ignorés/erreurs ne sont jamais
  cochables ; actions « tout cocher », « ne rien cocher », et sélection par
  destination (cocher un groupe) ;
- aucun pourcentage de confiance n'est affiché : le plan dit où part le
  fichier et pourquoi en une phrase, pas un score (le score IA actuel,
  non calibré, avec défaut inventé à 0,5, disparaît avec l'IA locale, §6.6) ;
- pied d'exécution permanent : bouton primaire compté
  (« déplacer N fichiers »), rappel du mode, conséquence annoncée ;
- pendant l'exécution : progression avec fichier courant et **arrêt possible**
  entre fichiers (jeton coopératif côté worker) ;
- à la fin : retour à `trier` avec le bloc résultat (§5) et annulation
  directe.

### Écran `règles`

- Chaque dossier cible lu comme une phrase : nom, famille, conditions —
  avec la priorité affichée en tête de carte (pas en pied, `config.rs:561`),
  en badges numérotés 1..n, boutons « monter/descendre » libellés (remplace
  les `^`/`v` cryptiques, `launch.rs:238-247`), et chip « testée en premier »
  sur les règles explicites. La case « sous-dossiers par thème » n'est
  proposée que pour la famille Documents (le moteur ne l'applique qu'à
  elle, `planning.rs:103-108`) ou affichée désactivée avec sa raison.
  L'avertissement en tête de liste couvre aussi `min_size > max_size`
  détecté au chargement (`config.rs:483-488` laisse passer aujourd'hui).
- Aides **permanentes** sous les champs (remplacement des tooltips seuls de
  `launch.rs:118-132`), en français simple : ce que « kind » verrouille,
  MIME, bornes de taille, et la règle ET/OU (« tous les critères renseignés
  doivent correspondre ; dans un critère, un seul suffit »).
- Section « avancé » repliable dans l'éditeur de cible (MIME, taille,
  priorité) pour ne pas noyer un débutant, sans cacher les avertissements.
- Avertissements visibles et non bloquants, dans l'idiome `[attention]` /
  `[erreur]` : incohérence kind/extensions ; `subfolders` hors Documents ;
  repli Divers désactivé alors que le repli est « divers » ; dossier cible
  désactivé qui reçoit le repli.
- « Tester une règle » à blanc, **explicitement limité au nom seul** :
  saisir un nom de fichier (+ extension) et voir la règle qui gagnerait sur
  le nom — kind et MIME déduits de l'extension, critères de taille et de
  contenu affichés « non évaluables dans ce test ». Libellé honnête :
  « test sur le nom seul — le tri réel lit aussi le contenu du fichier ».
  Réutilise `matches_conditions`/`accepts` en lecture seule ; aucun
  `DetectedFile` synthétique qui prétendrait connaître les octets d'un
  fichier inventé. N'écrit rien.

### Écran `journal`

- Recherche + filtres méthode/statut conservés ; méthodes et statuts définis
  en une ligne d'aide permanente.
- Détail par ligne dépliable : explication complète, source, destination,
  méthode, statut, et raison explicite quand l'annulation est impossible
  (fichier absent, déjà annulé, jamais déplacé…) au lieu d'un « — » muet ;
  boutons explicites « ouvrir la destination » et « copier le chemin »
  (le double-clic actuel n'est annoncé qu'en sous-titre).
- Bouton « réinitialiser les filtres » ; états vides distincts (« aucun
  résultat pour ces filtres » vs « historique vide ») ; case « tout
  sélectionner » libellée.
- Annulation en lot avec retour par fichier réussi/échoué affiché (aujourd'hui
  seulement `runtime.rs:245-249` journalise).
- Hiérarchie des actions : « annuler » par ligne en Ghost (pas Danger répété
  à chaque ligne, `history.rs:312`) ; le Danger est réservé à l'annulation en
  lot et à l'effacement d'historique. Dates en format court complet
  (« 18 déc. 18:31 »), jamais tronquées au caractère (`history.rs:278`).
  La colonne source, réduite au dernier composant répété (`history.rs:291`),
  soit s'affiche utile (chemin relatif complet), soit disparaît si elle
  répète le dossier surveillé — le builder tranche selon la largeur réelle.
- Exports : libellé disant « exporter la sélection filtrée (N) » vs
  « exporter tout l'historique » avant le clic ; CSV/JSON inchangés.

### Écran `réglages`

- Dossier surveillé (avec l'aide racine-only déjà présente), repli
  divers/non trié expliqué avec sa conséquence, toggles avec conséquences
  permanentes, démarrage auto, intervalles, détection de doublons.
- **Pas de section IA** : l'IA locale est retirée dans cette refonte
  (décision utilisateur, §6.6). Aucun réglage, aucun test de connexion,
  aucune attente réseau dans le parcours de tri.
- Export/import de configuration conservés.

## 6. Moteur : le plan gelé (lot 0, avant les écrans)

Nouveau type central, côté moteur (p. ex. `src/engine/plan.rs` ou extension
de `src/engine/planning.rs` — le builder choisit selon la lisibilité, la
contrainte est le comportement) :

```text
Plan {
  created_at, watched_folder (instantané),
  moves:      [PlannedMove { source, destination,
                             raison_fr, preuves, method, kind,
                             size_bytes, fingerprint, a_verifier }],
  duplicates: [PlannedMove…],   // détectés, jamais exécutés
  skipped:    [{ source, reason }],
  errors:     [{ source, reason }],
}
fingerprint = taille + mtime (+ hash SHA-256 déjà calculé pour les doublons
              quand il est disponible)
```

Règles qui font la confiance :

1. **Simulation et réel consomment le même plan.** Analyser produit un `Plan`
   et journalise les décisions `simulé` (comportement actuel conservé).
   L'exécution reçoit ce `Plan` (sélection incluse) et ne re-planifie jamais :
   ni re-détection, ni re-classement.
   **Journalisation assumée (décision utilisateur)** : l'exécution écrit une
   seconde entrée `déplacé` par fichier — le journal garde donc deux lignes
   par fichier exécuté depuis un plan (simulé, puis déplacé), sans changement
   de schéma SQLite. Les compteurs d'écran parlent de « décisions
   journalisées » ; la répartition par destination ne compte que les
   `déplacé` (le builder vérifie et ajuste la requête d'affichage,
   `src/history.rs:329-347`, sans toucher au schéma). « Annuler ce tri »
   utilise les identifiants de la session ; après redémarrage, l'annulation
   passe par le journal, comme aujourd'hui.
2. **Revalidation avant chaque déplacement** : `destination` est le **chemin
   final exact** gelé à l'analyse — dossier cible *et* nom résolu, suffixe
   anti-écrasement inclus (`src/engine.rs:821-847`). À l'exécution seuls les
   contrôles de sécurité sont rejoués : fichier toujours présent, fingerprint
   correspondante, non verrouillé, nom final toujours libre
   (`src/engine.rs:913-935`), aucun doublon apparu entre-temps dans le
   dossier destination (`src/engine.rs:735-795`), dossier cible présent ou
   créable selon `create_missing_targets` (`src/engine.rs:798-819`).
   Tout échec ⇒ ligne ignorée avec raison affichée — jamais un nouveau nom,
   un nouveau dossier, ni un doublon déplacé en douce. Symétriquement, un
   doublon ou un ignoré du plan ne peut jamais être « promu » à l'exécution.
   Une destination sur un autre volume garde le comportement actuel (copie
   vérifiée puis suppression de la source, `src/engine.rs:245-276`), mais la
   ligne du plan l'annote (« copie vérifiée — autre volume ») *avant*
   approbation ; le README sera corrigé au lot 5.
3. **Modes sans plan approuvé** : la surveillance continue en mode réel (non
   simulation) garde son comportement (planification fraîche à chaque passe,
   journalisée) ; dès qu'un humain a approuvé un plan à l'écran, c'est lui
   qui est exécuté.
3b. **Le tri manuel passe toujours par un plan revu.** Le contournement
   actuel (bouton « Trier maintenant » du dashboard + confirmation générique
   sans destinations, `src/app/dash.rs:125`, `src/app/modals.rs:423-437`)
   disparaît : sans plan, le bouton manuel lance une analyse et ouvre le
   plan ; avec un plan, il exécute la sélection affichée. Seule la
   surveillance continue, en mode réel explicite, exécute sans revue.
   La décision devient structurée (`raison_fr` + `preuves`),
   au lieu de la chaîne unique tronquée à 600 puis 90 caractères
   (`engine.rs:1068`, `modals.rs:246`) ; l'historique et le journal texte
   continuent d'afficher une phrase composée à partir de ces champs.
   Corollaire (décision utilisateur) : **la revue du plan est la
   confirmation** — cocher puis « déplacer N fichiers » suffit, aucune
   modale générique en plus. Le réglage `confirm_before_move` reste parsé
   dans `config.toml` pour compatibilité mais n'est plus affiché ni
   consulté dans le parcours manuel.
3c. **Surveillance pendant la revue** : tant qu'un plan est affiché ou en
    cours d'exécution, la surveillance continue est mise en pause
    automatiquement (le bandeau de `trier` le dit ; reprise à la fermeture
    du plan ou à la fin de l'exécution). Personne ne déplace les fichiers
    sous les yeux de l'utilisateur pendant qu'il les relit — sinon ses
    lignes passeraient en masse à « disparu » à la revalidation. Une pause
    manuelle déjà active reste prioritaire.
3d. **Durée de vie du plan** : session uniquement (jamais persisté comme
    exécutable). Toute modification des règles, des réglages ou du dossier
    surveillé invalide un plan en attente : bandeau « les règles ont changé
    — ré-analyser » plutôt qu'une exécution fondée sur d'anciennes règles.
    Fingerprint du plan : taille + mtime systématiquement ; SHA-256
    seulement s'il a déjà été calculé (`detect_duplicates`), jamais calculé
    exprès pour le plan (coût sur gros fichiers).
4. **« Trier maintenant » ne change plus la simulation durablement.** Passer
   en réel est un choix explicite et annoncé (« la surveillance passera en
   mode réel » ou « ce tri-ci seulement ») — le builder modélise l'état
   (réglage durable vs exécution ponctuelle) et l'UI l'annonce avant le clic.
   Contrainte : aucun changement de `simulation_default` comme simple effet
   de bord d'un bouton d'exécution.
5. **Arrêt coopératif** : les workers vérifient un jeton d'annulation entre
   fichiers — exécution du plan, analyse et annulation en lot. Un appel IA
   en cours n'est pas interrompable (il va à son timeout) et l'UI le dit.
   Les fichiers non traités sont listés dans le bloc résultat (« non
   traités — arrêt demandé ») sans aucune entrée d'historique fabriquée :
   pas de décision n'a été prise pour eux, et le journal ne doit pas
   prétendre le contraire.
6. **IA locale retirée (décision utilisateur)** : ColdSort n'appelle plus
   aucun modèle. Motif : « très rapide sur n'importe quel système » —
   Ollama exige une installation séparée et un téléchargement de modèle
   par machine, et coûte jusqu'à `timeout_secs` (30 s par défaut,
   `src/config.rs:282`) par fichier ambigu, en séquentiel. Sans IA, le tri
   est déterministe, immédiat et identique partout ; les cas ambigus
   tombent dans les replis existants (règles, analyse du contenu, Divers)
   et leurs lignes sont décochées « à vérifier » dans le plan (§5),
   cochables manuellement. Conséquences techniques (lot 1 moteur, lot 4
   écrans) : suppression de l'appel IA dans `planning.rs:143-222` et du
   client `src/ollama.rs` (+ ses tests) ; la section `[ai]` des anciens
   `config.toml` reste parsée et ignorée (aucune perte silencieuse d'un
   fichier utilisateur : le bloc n'est ni utilisé ni présenté) ; les
   anciennes entrées d'historique de méthode `ia` restent lisibles et
   filtrables dans le journal, étiquetées comme historique. Aucune
   réintroduction d'IA, même « rapide », n'est dans le périmètre de cette
   refonte : ce serait un autre projet, avec son propre design.
7. **Annulation** : l'annulation d'un lot retourne un résultat par fichier
   (remis / échoué + raison), consommé par l'écran `trier` après exécution
   et par le `journal`.

Tests nouveaux exigés (moteur, dans `src/engine/tests.rs` ou équivalent) :

- exécution d'un plan dont un fichier a changé depuis la simulation ⇒ ignoré
  avec raison, destination inchangée pour les autres ;
- exécution d'un plan dont un fichier a disparu ⇒ ignoré avec raison ;
- un doublon du plan n'est jamais déplacé, même coché par erreur d'appel ;
- ligne ambiguë ou en repli Divers/non trié ⇒ décochée par défaut, jamais
  exécutée tant qu'elle n'est pas cochée manuellement ;
- arrêt coopératif en plein lot ⇒ traités gardent leur statut, restants au
  bloc résultat « non traités », aucune entrée d'historique pour eux ;
- conflit de nom ou doublon apparu entre analyse et exécution ⇒ ligne
  ignorée avec raison, aucun nouveau nom inventé.

## 7. Découpage du code (sans nouvelle dépendance a priori)

- `src/app.rs` (état global, actuellement le plus gros fichier) : extraire
  l'état et les actions par écran ; `src/app/dash.rs` → `trier.rs`,
  `src/app/config.rs` → `règles.rs` + `réglages.rs`, `src/app/history.rs` →
  `journal.rs` (nom de fichier technique au choix du builder, ex.
  `journal.rs`), `src/app/modals.rs` → `plan.rs` (écran) + confirmations
  réduites. `launch.rs` (aides/tooltips) : les aides permanentes vivent
  dans les écrans ; `launch.rs` ne garde que la boucle/screenshot.
- `src/ui.rs` : palette inchangée, plus un seul token ajouté, `SIGNAL` =
  `#E8A33D`, **séparé de `ACCENT`** (le fond du bouton primaire reste le
  blanc actuel, `ui.rs:184-190`). Tous les usages « indicateur » de la
  whitelist §1.5 lisent `SIGNAL`, jamais `ACCENT` : retirer l'accent =
  remettre ce token au gris, une ligne, zéro autre changement. Aucune
  teinte dérivée (pas de variante hover). Harmoniser les rayons parasites — historique radius 8
  (`history.rs:75,171`), picker radius 6 (`modals.rs:665`), lignes de
  dossiers radius 4 (`launch.rs:275`) → retour à 0 ou 2 comme les widgets
  actuels, jamais au-delà. Renforcer la séparation carte/fond sans nouvelle
  teinte : bordure externe des cartes en `BORDER` (les filets internes
  restent en `BORDER_SOFT`), car `CARD` 13 sur `BG` 10 fusionne à l'écran
  (`ui.rs:10-16`, constat Mira). Ajouter les composants nécessaires dans
  l'idiome existant : bandeau de conséquence, ligne `[attention]`/`[erreur]`,
  aide permanente, bouton primaire compté, ligne de progression annulable,
  détail dépliable. Aucune couleur nouvelle — les statuts restent texte et
  carrés (`dot`, `chip` actuels).
- Suppression de l'IA : `src/ollama.rs` et son appel dans
  `src/engine/planning.rs` disparaissent (lot 1), les exports de `lib.rs`
  et les réglages démo ajustés ; le filtre de méthode `ia` du journal
  reste, pour les anciennes entrées uniquement.
- `src/app.rs` `Screen` : nouvelle énumération `Trier | Plan | Regles |
  Journal | Reglages` avec parsing d'alias (§5) ; `demo.rs` et
  `--screenshot` produisent les nouvelles vues (aliases anciens toujours
  acceptés pour les scripts existants).
- README : mettre à jour captures, raccourcis, `--screen`, et la section
  limitations seulement si le comportement change ; corriger le compteur de
  tests seulement avec une exécution réelle à l'appui.

## 8. Lots d'exécution (dans l'ordre validé)

0. **Baseline** : captures avant (`--screenshot` des 3 écrans actuels +
   aperçu du plan), `cargo test` si linker disponible sinon CI, comptage
   réel des tests. Aucun code produit.
1. **Plan gelé moteur** (§6) + ses tests. Vérification : tests moteur +
   parcours `--demo` inchangé visuellement à ce stade.
2. **Écrans `trier` + `plan`** (§5) : navigation, résumé du plan, sélection
   par groupe, exécution comptée, progression annulable, bloc résultat +
   annulation directe. Captures après.
3. **Écran `règles`** : aides permanentes, avertissements, avancé
   repliable, test à blanc.
4. **Écrans `journal` + `réglages`** : détail des lignes, retours
   d'annulation, exports annoncés, conséquences des toggles.
5. **Finitions anti-slop** : harmonisation des rayons/bordures, hints
   visibles, captures finales régénérées, README aligné, relecture Mira.

Chaque lot se termine par : captures avant/après comparées, parcours
`--demo` rejoué, et — quand l'environnement le permet — `cargo test`.
Un lot ne démarre pas si le précédent n'est pas vérifié.

## 9. Contraintes et points laissés au builder

- Rust/egui uniquement, CRT statique et build Windows inchangés
  (`.cargo/config.toml`, workflow existant). L'installation éventuelle des
  Build Tools Visual Studio est une décision de l'utilisateur, jamais faite
  silencieusement.
- Les fichiers de données restent dans `%APPDATA%\ColdSort\` ; `config.toml`
  et `history.db` gardent leur format.
- Invariants d'implémentation à préserver pendant la refonte (constats
  Jonas, zones fragiles non couvertes par des tests) : toute nouvelle
  action passe les gardes du mode démo existantes (`app.rs:604,613,634…`) —
  en démo, rien de réel ne doit pouvoir partir d'un nouveau bouton ; tout
  widget éditable remonte bien son `changed` (sauvegarde débouncée 650 ms,
  `launch.rs:13-19`) ; toute modale restante entre dans `any_modal_open`
  (`modals.rs:8-39`) ; le picker conserve son aller-retour
  `take`/restauration (`modals.rs:601-605,731-735`). La vue `plan` doit
  tenir dans la fenêtre minimale 1120×700 (l'aperçu actuel est figé à
  1120 px de large, `modals.rs:41-308`).
- Le mode `--screenshot plan` doit produire la vue du plan via le jeu de
  démo (`src/demo.rs`) : les captures automatiques actuelles ne couvrent
  ni modales ni aperçus, et la refonte doit pouvoir être comparée en image.
- Le builder tranche, dans le plan d'implémentation : nom technique exact
  des nouveaux modules, modélisation d'état « réel ponctuel vs durable »
  (§6.4) tant que le principe « pas d'effet de bord caché » est respecté,
  et l'affichage de l'onglet `plan` quand aucun plan n'existe.
- Hors périmètre explicite : renommage du produit, logo au-delà du « > »
  actuel, toute fonctionnalité réseau/cloud, suppression de fichiers.

## 10. Critères de succès

- Un utilisateur qui découvre l'app peut, sans aide externe : lancer une
  analyse, dire pour chaque fichier où il partira et pourquoi, décocher,
  exécuter exactement ce qu'il a vu, et annuler le lot depuis l'écran de
  résultat.
- Aucune destination réelle différente de la destination affichée dans le
  plan approuvé (test moteur §6 à l'appui).
- Les captures finales montrent les 5 vues (trier, plan, règles, journal,
  réglages) dans la même identité monochrome que les captures actuelles.
- `cargo test` vert sur un environnement qui lie réellement le binaire
  (ou CI verte), sans jamais prétendre un vert non exécuté.
- L'accent ambre n'apparaît qu'aux endroits de la whitelist §1.5, via le
  seul token `SIGNAL` ; le bouton primaire reste blanc inversé et retirer
  l'accent ne coûte qu'une ligne.
