//! Démarrage automatique au lancement de la session utilisateur.
//!
//! Windows : valeur `ColdSort` dans
//!   `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! Linux   : `~/.config/autostart/coldsort.desktop` (XDG Autostart).
//! macOS   : non géré (le login est géré par LaunchAgent, hors périmètre ici).
//!
//! Aucun droit d'administrateur n'est nécessaire : les écritures portent sur l'utilisateur courant.

#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const RUN_VALUE: &str = "ColdSort";
#[cfg(target_os = "linux")]
const DESKTOP_FILE: &str = "coldsort.desktop";

#[cfg(target_os = "windows")]
fn quoted_exe() -> Result<String, String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("impossible de trouver l'exécutable : {e}"))?;
    Ok(format!("\"{}\"", exe.display()))
}

#[cfg(target_os = "windows")]
fn run_reg(args: &[&str]) -> Result<std::process::Output, String> {
    std::process::Command::new("reg")
        .args(args)
        .output()
        .map_err(|e| format!("exécution de reg.exe impossible : {e}"))
}

#[cfg(target_os = "windows")]
fn reg_error(out: &std::process::Output) -> String {
    let text = String::from_utf8_lossy(&out.stderr);
    let text = text.trim();
    if text.is_empty() {
        "code de sortie non nul".to_string()
    } else {
        text.to_string()
    }
}

#[cfg(target_os = "windows")]
pub fn enable() -> Result<(), String> {
    let value = quoted_exe()?;
    let out = run_reg(&[
        "add",
        RUN_KEY,
        "/v",
        RUN_VALUE,
        "/t",
        "REG_SZ",
        "/d",
        value.as_str(),
        "/f",
    ])?;
    if !out.status.success() {
        return Err(format!(
            "reg.exe a refusé d'écrire dans le registre : {}",
            reg_error(&out)
        ));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn disable() -> Result<(), String> {
    let check = run_reg(&["query", RUN_KEY, "/v", RUN_VALUE])?;
    if !check.status.success() {
        return Ok(());
    }
    let out = run_reg(&["delete", RUN_KEY, "/v", RUN_VALUE, "/f"])?;
    if !out.status.success() {
        return Err(format!(
            "reg.exe a refusé de supprimer l'entrée : {}",
            reg_error(&out)
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn desktop_file() -> Result<PathBuf, String> {
    let dir = dirs::config_dir()
        .map(|d| d.join("autostart"))
        .ok_or_else(|| "répertoire de configuration XDG introuvable".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("création de {} : {e}", dir.display()))?;
    Ok(dir.join(DESKTOP_FILE))
}

#[cfg(target_os = "linux")]
fn desktop_entry(exe: &Path) -> String {
    let raw = exe.to_string_lossy();
    let escaped = raw
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    let quoted = if escaped
        .chars()
        .any(|c| c.is_whitespace() || c == ';' || c == '=')
    {
        format!("\"{escaped}\"")
    } else {
        escaped
    };
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=ColdSort\n\
         Comment=Tri intelligent du dossier Téléchargements\n\
         Exec={quoted}\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

#[cfg(target_os = "linux")]
pub fn enable() -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("impossible de trouver l'exécutable : {e}"))?;
    let path = desktop_file()?;
    fs::write(&path, desktop_entry(&exe))
        .map_err(|e| format!("écriture de {} : {e}", path.display()))
}

#[cfg(target_os = "linux")]
pub fn disable() -> Result<(), String> {
    let path = desktop_file()?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("suppression de {} : {e}", path.display())),
    }
}

#[cfg(target_os = "macos")]
pub fn enable() -> Result<(), String> {
    Err("le démarrage automatique macOS n'est pas géré par ColdSort ; utilisez les éléments de connexion du système".to_string())
}

#[cfg(target_os = "macos")]
pub fn disable() -> Result<(), String> {
    Ok(())
}

/// Réécrit l'entrée de démarrage avec le chemin de l'exécutable courant.
/// Utile après un déplacement ou un remplacement de l'executable.
pub fn update() -> Result<(), String> {
    enable()
}
