#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use coldsort::app::{parse_window_size, AppOptions, ColdSortApp, Screen, WINDOW_MIN_SIZE};
use eframe::egui;
use std::path::PathBuf;

fn print_help() {
    println!(
        "coldsort — tri intelligent et local du dossier Téléchargements\n\n\
Usage : coldsort [options]\n\n\
Options :\n  \
  --demo                       lance l'interface avec des données de démonstration (aucune action réelle)\n  \
  --screen <écran>             écran initial : trier, plan, regles, journal ou reglages (alias : dashboard, accueil, configuration, historique)\n  \
  --window-size <LxH>          taille de la fenêtre au lancement (défaut : 1360x850, minimum : 1120x700)\n  \
  --data-dir <dossier>         répertoire de données (par défaut : %APPDATA%\\ColdSort)\n  \
  --screenshot <écran> <png>   capture réelle de l'interface en mode démo puis quitte\n  \
  --version                    affiche la version\n  \
  --help                       affiche cette aide"
    );
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = AppOptions::default();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--demo" => {
                opts.demo = true;
                i += 1;
            }
            "--screen" => {
                if i + 1 >= args.len() {
                    eprintln!("coldsort: --screen attend un nom d'écran (trier, plan, regles, journal, reglages)");
                    std::process::exit(2);
                }
                match Screen::parse(&args[i + 1]) {
                    Some(s) => opts.initial_screen = s,
                    None => {
                        eprintln!("coldsort: écran inconnu « {} »", args[i + 1]);
                        std::process::exit(2);
                    }
                }
                i += 2;
            }
            "--data-dir" => {
                if i + 1 >= args.len() {
                    eprintln!("coldsort: --data-dir attend un chemin");
                    std::process::exit(2);
                }
                opts.data_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--window-size" => {
                if i + 1 >= args.len() {
                    eprintln!(
                        "coldsort: --window-size attend une taille LxH (ex. 1280x800, minimum 1120x700)"
                    );
                    std::process::exit(2);
                }
                match parse_window_size(&args[i + 1]) {
                    Ok(size) => opts.window_size = size,
                    Err(e) => {
                        eprintln!("coldsort: --window-size {e}");
                        std::process::exit(2);
                    }
                }
                i += 2;
            }
            "--screenshot" => {
                if i + 2 >= args.len() {
                    eprintln!("coldsort: --screenshot attend un écran et un fichier PNG");
                    std::process::exit(2);
                }
                let screen = match Screen::parse(&args[i + 1]) {
                    Some(s) => s,
                    None => {
                        eprintln!("coldsort: écran inconnu « {} »", args[i + 1]);
                        std::process::exit(2);
                    }
                };
                opts.demo = true;
                opts.initial_screen = screen;
                opts.screenshot = Some((screen, PathBuf::from(&args[i + 2])));
                i += 3;
            }
            "--version" | "-V" => {
                println!("coldsort {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            other => {
                eprintln!("coldsort: option inconnue « {other} » (voir --help)");
                std::process::exit(2);
            }
        }
    }

    let viewport = egui::ViewportBuilder::default()
        .with_inner_size(egui::vec2(opts.window_size.0, opts.window_size.1))
        .with_min_inner_size(egui::vec2(WINDOW_MIN_SIZE.0, WINDOW_MIN_SIZE.1))
        .with_title("coldsort")
        .with_app_id("coldsort");
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "coldsort",
        native_options,
        Box::new(move |cc| Ok(Box::new(ColdSortApp::new(cc, opts)))),
    )
}
