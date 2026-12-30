//! ColdSort — tri intelligent, local et réversible du dossier Téléchargements.
//!
//! Le cœur (`detector`, `extractor`, `classifier`, `engine`, `history`, `config`)
//! est indépendant de l'interface et couvert par des tests unitaires.

pub mod app;
pub mod autostart;
pub mod classifier;
pub mod config;
pub mod demo;
pub mod detector;
pub mod engine;
pub mod extractor;
pub mod history;
pub mod i18n;
pub mod model;
mod tray;
pub mod ui;
