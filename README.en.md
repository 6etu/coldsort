# coldsort

[Français](README.md)

ColdSort sorts your Downloads folder for you. It looks at the real content of each file, not just its extension, then proposes a sorting plan for you to review before confirming. Nothing moves without your approval, and every move can be undone.

A Windows application written in Rust: a single executable, no installation, no account, no data sent over the internet.

## The screens

The screenshots come from demo mode (`--demo`). On your machine, you will see your own files.

- **Sort**: the state of sorting, the counters and the button to start an analysis.
- **Plan**: the file by file detail, with the proposed destination and the reason for the choice.
- **Rules**: the destination folders, in the order they are tested.
- **History**: the history of all moves, with undo possible file by file.
- **Settings**: the watched folder and the sorting options.

![Sort screen](docs/screenshots/trier.png)
![Plan screen](docs/screenshots/plan.png)
![Rules screen](docs/screenshots/regles.png)
![History screen](docs/screenshots/journal.png)
![Settings screen](docs/screenshots/reglages.png)

## Download

Latest version on the [GitHub releases page](https://github.com/6etu/coldsort/releases/latest), for 64-bit Windows 10 and 11. There is nothing to install: download `coldsort.exe`, place it where you want and run it.

The release page also offers a `.zip` file (the executable and its SHA-256 fingerprint) and the `.sha256` file alone, if you want to verify the download integrity.

## First launch

1. ColdSort reads your Downloads folder and creates inside it a `ColdSort\` folder with the default destinations: Documents, Images, Videos, Audio, Archives, Programs and Misc.
2. The configuration starts in simulation mode. Watching can analyze and note what it would do, but no file is moved before your confirmation in the plan.
3. Click "Analyze now" to see a first sorting proposal, then review it in the plan.

Does the window close with the cross? ColdSort then stays in the background, in the Windows notification area. A left click on its icon reopens the window. A right click opens a menu with "Open ColdSort" and "Quit". To stop the program completely, use this menu.

## How it works

1. **Analysis**: ColdSort examines the files at the root of the watched folder. It reads the first bytes to know the real nature of the file, and it extracts the text of documents (PDF, Word, spreadsheets, presentations) to spot invoices, contracts, CVs or courses.
2. **Plan**: each file gets a destination, a reason in English and, when useful, evidence. Ambiguous cases are marked "to review" and unchecked by default.
3. **Confirmation**: you check what you accept. You can also choose, for this sort only, between simulation (no move) and real sorting. This one-off choice does not change your durable setting.
4. **Real sorting**: the checked files are moved, one by one. The result is then shown on the Sort screen, with a button to undo the whole sort at once.
5. **History**: each decision is recorded. You can undo a precise move there, months later if needed.

Sorting is done locally, by rules you can modify in the Rules screen. There is no artificial intelligence, no network call.

## Security

- ColdSort moves files, it never deletes them.
- On a name conflict, the file is renamed, for example `invoice (1).pdf`. Nothing is overwritten.
- Each file can be put back in its original place from the history, line by line.
- Files being downloaded or locked are skipped, then retried later.
- If the file must change drive, it is copied then verified before the original is removed. If the copy fails, the original stays in place.
- No data leaves your machine: no account, no telemetry.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+1` to `Ctrl+4` | Go to the Sort, Rules, History, Settings screens |
| `Ctrl+Enter` | Open the plan, or start a simulation analysis that will open it |
| `Ctrl+Shift+Enter` | Start a simulation analysis and open the plan |
| `Esc` | Leave the plan to go back to the Sort screen |

## Command line options

| Option | Effect |
| --- | --- |
| `--demo` | Launch the interface with demonstration data |
| `--screen <screen>` | Starting screen: `trier`, `plan`, `regles`, `journal` or `reglages` (aliases: `sort`, `rules`, `settings`, `history`) |
| `--window-size <WxH>` | Window size at launch (default 1360x850, minimum 1120x700) |
| `--data-dir <folder>` | Data folder (default: `%APPDATA%\ColdSort`) |
| `--screenshot <screen> <png>` | Save a screenshot of the interface in demo mode, then quit |
| `--version` | Show the version |
| `--help` | Show help |

## Configuration

Settings live in `%APPDATA%\ColdSort\config.toml`. The file is created on first launch if needed, and saved automatically whenever you change an option on screen. You can also edit it by hand: it is read again at the next start.

The interface language is chosen in the Settings screen (Language section, Français / English) and stored as `lang = "fr"` or `lang = "en"` in the same file. Older files without the field start in French.

A complete commented example is provided in [`examples/config.toml`](examples/config.toml). In short, the file gives the watched folder, the sorting options (simulation by default, continuous watching, conflict renaming, duplicate detection) and the list of target folders with their extensions, keywords and size bounds.

In the same `%APPDATA%\ColdSort\` folder, you will also find:

| File | Role |
| --- | --- |
| `config.toml` | Your settings, readable and editable by hand |
| `history.db` | The decision history, used by the History screen |
| `decisions.log` | A timestamped text log of each decision |

## Development

Prerequisites: [Rustup](https://rustup.rs) in a stable version, and on Windows the Visual Studio Build Tools with "Desktop development with C++".

```powershell
git clone https://github.com/6etu/coldsort.git
cd coldsort
cargo build --release   # produces target\release\coldsort.exe
cargo test --lib        # runs the tests
```

The code is organized as follows: `src/main.rs` for launching and options, `src/app/` for the five screens, `src/engine/` for the sorting engine (analysis, plan, moves), and the modules `detector`, `extractor`, `classifier`, `history` and `config` for file recognition, text extraction, classification, history and settings. The engine runs without a graphical interface, which makes it testable separately.

## Known limitations

- Only files at the root of the watched folder are sorted. Existing subfolders are not traversed.
- Scanned PDFs (page images) have no extractable text: ColdSort then falls back to the file name and extension.
- Moves made by hand, outside ColdSort, are not tracked. If a file has disappeared, its undo fails and the history explains why.
- Near-identical image detection becomes slower on very large images, and is disabled beyond 40 megapixels.

---

*coldsort 0.1.6: Rust, egui, 100% local.*
