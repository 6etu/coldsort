//! ColdSort — tri intelligent, local et réversible du dossier Téléchargements.
//!
//! Le cœur (`detector`, `extractor`, `classifier`, `ollama`, `engine`, `history`, `config`)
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
pub mod model;
pub mod ollama;
mod tray;
pub mod ui;
