//! Détection de la vraie nature d'un fichier à partir de ses octets.
//! L'extension n'est jamais utilisée pour décider : elle sert uniquement à signaler
//! un décalage entre le nom et le contenu réel.

use crate::engine::api_path;
use crate::model::FileKind;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use zip::ZipArchive;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedFile {
    pub kind: FileKind,
    pub mime: String,
    /// Identifiant court du format réel : pdf, jpeg, png, docx, zip, pe…
    pub format: String,
    /// Explication lisible de la signature trouvée.
    pub detail: String,
    pub extension: String,
    pub extension_mismatch: Option<String>,
}

impl DetectedFile {
    pub fn type_label(&self) -> String {
        self.type_label_lang(crate::i18n::Lang::Fr)
    }

    pub fn type_label_lang(&self, lang: crate::i18n::Lang) -> String {
        format!("{} ({})", self.kind.label(lang), format_label(&self.format))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipClassification {
    pub kind: FileKind,
    pub mime: String,
    pub format: String,
    pub detail: String,
}

/// Lit les premiers octets du fichier et inspecte les archives ZIP (DOCX, ODT, APK…).
pub fn detect_path(path: &Path) -> Result<DetectedFile, String> {
    let ext = extension_of(path);
    let mut file = File::open(api_path(path)).map_err(|e| format!("ouverture du fichier : {e}"))?;
    let mut head = vec![0u8; 64 * 1024];
    let n = file
        .read(&mut head)
        .map_err(|e| format!("lecture des premiers octets : {e}"))?;
    head.truncate(n);

    if is_zip_magic(&head) {
        let mut zip_file =
            File::open(api_path(path)).map_err(|e| format!("ouverture de l'archive : {e}"))?;
        if let Ok(mut archive) = ZipArchive::new(&mut zip_file) {
            let mut names = Vec::new();
            for i in 0..archive.len() {
                if let Ok(entry) = archive.by_index(i) {
                    names.push(entry.name().to_string());
                }
            }
            let mimetype = read_zip_mimetype(&mut archive);
            let class = classify_zip(names, mimetype.as_deref());
            return Ok(finalize(
                ext,
                class.kind,
                class.mime,
                class.format,
                class.detail,
            ));
        }
        // Signature ZIP présente mais archive illisible : on la classe quand même en archive.
        return Ok(finalize(
            ext,
            FileKind::Archive,
            "application/zip".to_string(),
            "zip".to_string(),
            "signature d'archive ZIP (en-tête PK)".to_string(),
        ));
    }

    let mut detected = detect_bytes(&head, &ext);
    detected.extension = ext.clone();
    detected.extension_mismatch = mismatch_for(&ext, detected.kind, &detected.format);
    Ok(detected)
}

/// Détection à partir d'octets déjà en mémoire (hors inspection interne des ZIP).
pub fn detect_bytes(bytes: &[u8], ext_hint: &str) -> DetectedFile {
    let ext = ext_hint.trim_start_matches('.').to_ascii_lowercase();
    let starts = |sig: &[u8]| bytes.len() >= sig.len() && &bytes[..sig.len()] == sig;

    // --- Images ---
    if starts(&[0xFF, 0xD8, 0xFF]) {
        return build(
            &ext,
            FileKind::Image,
            "image/jpeg",
            "jpeg",
            "signature JPEG (FF D8 FF)",
        );
    }
    if starts(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return build(
            &ext,
            FileKind::Image,
            "image/png",
            "png",
            "signature PNG (89 50 4E 47)",
        );
    }
    if starts(b"GIF87a") || starts(b"GIF89a") {
        return build(
            &ext,
            FileKind::Image,
            "image/gif",
            "gif",
            "signature GIF (GIF8)",
        );
    }
    if starts(b"BM") && bytes.len() >= 14 {
        return build(
            &ext,
            FileKind::Image,
            "image/bmp",
            "bmp",
            "signature bitmap BMP (BM)",
        );
    }
    if starts(&[0x49, 0x49, 0x2A, 0x00]) || starts(&[0x4D, 0x4D, 0x00, 0x2A]) {
        return build(
            &ext,
            FileKind::Image,
            "image/tiff",
            "tiff",
            "signature TIFF (II* / MM*)",
        );
    }

    // --- Conteneurs RIFF : WebP, WAV, AVI ---
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" {
        match &bytes[8..12] {
            b"WEBP" => {
                return build(
                    &ext,
                    FileKind::Image,
                    "image/webp",
                    "webp",
                    "conteneur RIFF WebP",
                )
            }
            b"WAVE" => {
                return build(
                    &ext,
                    FileKind::Audio,
                    "audio/wav",
                    "wav",
                    "conteneur RIFF WAVE",
                )
            }
            b"AVI " => {
                return build(
                    &ext,
                    FileKind::Video,
                    "video/x-msvideo",
                    "avi",
                    "conteneur RIFF AVI",
                )
            }
            _ => {
                return build(
                    &ext,
                    FileKind::Other,
                    "application/octet-stream",
                    "riff",
                    "conteneur RIFF non répertorié",
                )
            }
        }
    }

    // --- Conteneurs ISO BMFF (MP4, MOV, M4A, HEIC, AVIF) ---
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let mut brands: Vec<String> = Vec::new();
        if bytes.len() >= 12 {
            brands.push(String::from_utf8_lossy(&bytes[8..12]).to_ascii_lowercase());
        }
        if bytes.len() >= 16 {
            let box_len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
            let mut off = 16usize;
            let end = box_len.min(bytes.len()).min(256);
            while off + 4 <= end {
                brands.push(String::from_utf8_lossy(&bytes[off..off + 4]).to_ascii_lowercase());
                off += 4;
            }
        }
        let brand = brands.first().cloned().unwrap_or_default();
        let has = |list: &[&str]| brands.iter().any(|b| list.contains(&b.as_str()));
        if has(&["heic", "heix", "hevc", "hevx", "mif1", "msf1"]) {
            return build(
                &ext,
                FileKind::Image,
                "image/heic",
                "heic",
                "conteneur HEIF/HEIC (ftyp heic)",
            );
        }
        if has(&["avif", "avis"]) {
            return build(
                &ext,
                FileKind::Image,
                "image/avif",
                "avif",
                "conteneur AVIF (ftyp avif)",
            );
        }
        if has(&["m4a", "m4b", "m4p"]) || brand.starts_with("m4a") {
            return build(
                &ext,
                FileKind::Audio,
                "audio/mp4",
                "m4a",
                "conteneur audio MP4 (ftyp M4A)",
            );
        }
        if has(&["qt  "]) {
            return build(
                &ext,
                FileKind::Video,
                "video/quicktime",
                "mov",
                "conteneur QuickTime (ftyp qt)",
            );
        }
        if has(&[
            "isom", "iso2", "mp41", "mp42", "avc1", "m4v", "3gp4", "3gp5", "3g2a",
        ]) {
            return build(
                &ext,
                FileKind::Video,
                "video/mp4",
                "mp4",
                "conteneur vidéo ISO BMFF (ftyp MP4)",
            );
        }
        if matches!(ext.as_str(), "heic" | "heif") {
            return build(
                &ext,
                FileKind::Image,
                "image/heic",
                "heic",
                "conteneur HEIF (ftyp)",
            );
        }
        if ext == "avif" {
            return build(
                &ext,
                FileKind::Image,
                "image/avif",
                "avif",
                "conteneur AVIF (ftyp)",
            );
        }
        if ext == "m4a" {
            return build(
                &ext,
                FileKind::Audio,
                "audio/mp4",
                "m4a",
                "conteneur audio MP4 (ftyp)",
            );
        }
        return build(
            &ext,
            FileKind::Video,
            "video/mp4",
            "mp4",
            &format!("conteneur ISO BMFF (ftyp {brand})"),
        );
    }

    // --- Vidéo ---
    if starts(&[0x1A, 0x45, 0xDF, 0xA3]) {
        if ext == "webm" {
            return build(
                &ext,
                FileKind::Video,
                "video/webm",
                "webm",
                "conteneur Matroska/WebM (EBML)",
            );
        }
        return build(
            &ext,
            FileKind::Video,
            "video/x-matroska",
            "mkv",
            "conteneur Matroska (EBML)",
        );
    }
    if starts(b"FLV\x01") {
        return build(
            &ext,
            FileKind::Video,
            "video/x-flv",
            "flv",
            "signature FLV (FLV 01)",
        );
    }
    if starts(&[0x00, 0x00, 0x01, 0xBA]) || starts(&[0x00, 0x00, 0x01, 0xB3]) {
        return build(
            &ext,
            FileKind::Video,
            "video/mpeg",
            "mpeg",
            "flux vidéo MPEG (00 00 01 BA/B3)",
        );
    }

    // --- Audio ---
    if starts(b"OggS") {
        if ext == "ogv" {
            return build(
                &ext,
                FileKind::Video,
                "video/ogg",
                "ogv",
                "conteneur Ogg vidéo (OggS)",
            );
        }
        return build(
            &ext,
            FileKind::Audio,
            "audio/ogg",
            "ogg",
            "conteneur Ogg (OggS)",
        );
    }
    if starts(b"fLaC") {
        return build(
            &ext,
            FileKind::Audio,
            "audio/flac",
            "flac",
            "signature FLAC (fLaC)",
        );
    }
    if starts(b"ID3")
        || (bytes.len() >= 2
            && bytes[0] == 0xFF
            && (bytes[1] & 0xE0) == 0xE0
            && (bytes[1] & 0x06) != 0)
    {
        return build(
            &ext,
            FileKind::Audio,
            "audio/mpeg",
            "mp3",
            "signature audio MPEG (ID3 / trame MP3)",
        );
    }
    if starts(b"MThd") {
        return build(
            &ext,
            FileKind::Audio,
            "audio/midi",
            "midi",
            "signature MIDI (MThd)",
        );
    }

    // --- Documents ---
    if starts(b"%PDF-") {
        return build(
            &ext,
            FileKind::Document,
            "application/pdf",
            "pdf",
            "signature PDF (%PDF-)",
        );
    }
    if starts(b"%!PS") {
        return build(
            &ext,
            FileKind::Document,
            "application/postscript",
            "ps",
            "signature PostScript (%!PS)",
        );
    }
    if starts(b"{\\rtf") {
        return build(
            &ext,
            FileKind::Document,
            "application/rtf",
            "rtf",
            "signature Rich Text Format ({\\rtf)",
        );
    }
    if starts(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        if ext == "msi" {
            return build(
                &ext,
                FileKind::Executable,
                "application/x-msi",
                "msi",
                "conteneur OLE2 (programme d'installation MSI)",
            );
        }
        if matches!(ext.as_str(), "doc" | "xls" | "ppt") {
            return build(
                &ext,
                FileKind::Document,
                "application/x-ole-storage",
                "legacy_office",
                "conteneur OLE2 (Office hérité)",
            );
        }
        return build(
            &ext,
            FileKind::Other,
            "application/x-ole-storage",
            "ole2",
            "conteneur OLE2",
        );
    }

    // --- Archives ---
    if is_zip_magic(bytes) {
        return build(
            &ext,
            FileKind::Archive,
            "application/zip",
            "zip",
            "signature d'archive ZIP (en-tête PK)",
        );
    }
    if starts(b"Rar!\x1a\x07") {
        return build(
            &ext,
            FileKind::Archive,
            "application/vnd.rar",
            "rar",
            "signature RAR (Rar!)",
        );
    }
    if starts(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return build(
            &ext,
            FileKind::Archive,
            "application/x-7z-compressed",
            "7z",
            "signature 7-Zip (37 7A BC AF 27 1C)",
        );
    }
    if starts(&[0x1F, 0x8B]) {
        return build(
            &ext,
            FileKind::Archive,
            "application/gzip",
            "gzip",
            "signature GZIP (1F 8B)",
        );
    }
    if bytes.len() >= 4 && &bytes[0..3] == b"BZh" && (b'1'..=b'9').contains(&bytes[3]) {
        return build(
            &ext,
            FileKind::Archive,
            "application/x-bzip2",
            "bzip2",
            "signature BZIP2 (BZh)",
        );
    }
    if starts(&[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00]) {
        return build(
            &ext,
            FileKind::Archive,
            "application/x-xz",
            "xz",
            "signature XZ (FD 37 7A 58 5A 00)",
        );
    }
    if bytes.len() >= 262 && &bytes[257..262] == b"ustar" {
        return build(
            &ext,
            FileKind::Archive,
            "application/x-tar",
            "tar",
            "signature TAR (ustar à l'octet 257)",
        );
    }
    if bytes.len() >= 32774 && &bytes[32769..32774] == b"CD001" {
        return build(
            &ext,
            FileKind::Archive,
            "application/x-iso9660-image",
            "iso",
            "signature ISO 9660 (CD001)",
        );
    }

    // --- Exécutables ---
    if starts(b"MZ") {
        return build(
            &ext,
            FileKind::Executable,
            "application/vnd.microsoft.portable-executable",
            "pe",
            "signature exécutable Windows (MZ / PE)",
        );
    }
    if starts(b"\x7FELF") {
        return build(
            &ext,
            FileKind::Executable,
            "application/x-executable",
            "elf",
            "signature exécutable ELF (7F ELF)",
        );
    }
    if starts(&[0xFE, 0xED, 0xFA, 0xCE])
        || starts(&[0xFE, 0xED, 0xFA, 0xCF])
        || starts(&[0xCE, 0xFA, 0xED, 0xFE])
        || starts(&[0xCF, 0xFA, 0xED, 0xFE])
        || starts(&[0xCA, 0xFE, 0xBA, 0xBE])
    {
        return build(
            &ext,
            FileKind::Executable,
            "application/x-mach-binary",
            "macho",
            "signature binaire Mach-O / Java (CA FE BA BE)",
        );
    }
    if starts(b"\0asm") {
        return build(
            &ext,
            FileKind::Executable,
            "application/wasm",
            "wasm",
            "signature WebAssembly (00 61 73 6D)",
        );
    }

    // --- Données structurées ---
    if starts(b"SQLite format 3\0") {
        return build(
            &ext,
            FileKind::Other,
            "application/vnd.sqlite3",
            "sqlite",
            "signature base SQLite (SQLite format 3)",
        );
    }

    // --- Balises, texte et code source ---
    let trimmed = strip_bom_and_ws(bytes);
    let prefix_lower: String = trimmed
        .iter()
        .take(1024)
        .map(|&b| (b as char).to_ascii_lowercase())
        .collect();

    if prefix_lower.starts_with("<svg")
        || (prefix_lower.starts_with("<?xml") && prefix_lower.contains("<svg"))
    {
        return build(
            &ext,
            FileKind::Image,
            "image/svg+xml",
            "svg",
            "document SVG (balise <svg>)",
        );
    }
    if prefix_lower.starts_with("<!doctype html") || prefix_lower.starts_with("<html") {
        if is_code_ext(&ext) {
            return build(
                &ext,
                FileKind::SourceCode,
                "text/html",
                "html",
                "balisage HTML (code source web)",
            );
        }
        return build(&ext, FileKind::Document, "text/html", "html", "page HTML");
    }

    // Un fichier vide (0 octet) n'est pas du texte : classement Other
    // « fichier vide », avant tout autre essai de classification.
    if bytes.is_empty() {
        return build(
            &ext,
            FileKind::Other,
            "application/octet-stream",
            "empty",
            "fichier vide",
        );
    }
    let is_text = looks_like_text(bytes);
    if is_text {
        let sample = String::from_utf8_lossy(bytes);
        let s = sample.trim_start_matches('\u{feff}').trim_start();
        if ext == "json"
            || ((ext.is_empty() || ext == "json")
                && (s.starts_with('{') || s.starts_with('['))
                && serde_json::from_str::<serde_json::Value>(s).is_ok())
        {
            return build(
                &ext,
                FileKind::SourceCode,
                "application/json",
                "json",
                "données JSON valides",
            );
        }
        if ext == "xml" || s.starts_with("<?xml") {
            if is_code_ext(&ext) || ext == "xml" {
                return build(
                    &ext,
                    FileKind::SourceCode,
                    "application/xml",
                    "xml",
                    "document XML (code source / données)",
                );
            }
            return build(
                &ext,
                FileKind::Document,
                "application/xml",
                "xml",
                "document XML",
            );
        }
        if s.starts_with("#!") && ext.is_empty() {
            return build(
                &ext,
                FileKind::SourceCode,
                "text/x-script",
                "script",
                "script avec shebang (#!)",
            );
        }
        if is_code_ext(&ext) {
            return build(
                &ext,
                FileKind::SourceCode,
                code_mime(&ext),
                "code",
                &format!("texte source .{ext} (UTF-8 / texte)"),
            );
        }
        if matches!(ext.as_str(), "csv" | "tsv") {
            return build(
                &ext,
                FileKind::Document,
                "text/csv",
                "csv",
                "tableau texte CSV",
            );
        }
        if matches!(ext.as_str(), "md" | "markdown") {
            return build(
                &ext,
                FileKind::Document,
                "text/markdown",
                "markdown",
                "texte Markdown",
            );
        }
        if matches!(ext.as_str(), "txt" | "log" | "text" | "") || is_document_ext(&ext) {
            return build(
                &ext,
                FileKind::Document,
                "text/plain",
                "text",
                "texte brut sans signature binaire",
            );
        }
        // Texte sans extension connue : c'est un document texte.
        return build(
            &ext,
            FileKind::Document,
            "text/plain",
            "text",
            "texte brut sans signature binaire",
        );
    }

    build(
        &ext,
        FileKind::Other,
        "application/octet-stream",
        "binary",
        "signature inconnue (données binaires)",
    )
}

fn build(ext: &str, kind: FileKind, mime: &str, format: &str, detail: &str) -> DetectedFile {
    DetectedFile {
        kind,
        mime: mime.to_string(),
        format: format.to_string(),
        detail: detail.to_string(),
        extension: ext.to_string(),
        extension_mismatch: mismatch_for(ext, kind, format),
    }
}

fn finalize(
    ext: String,
    kind: FileKind,
    mime: String,
    format: String,
    detail: String,
) -> DetectedFile {
    let mismatch = mismatch_for(&ext, kind, &format);
    DetectedFile {
        kind,
        mime,
        format,
        detail,
        extension: ext,
        extension_mismatch: mismatch,
    }
}

fn is_zip_magic(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && (&bytes[0..4] == b"PK\x03\x04"
            || &bytes[0..4] == b"PK\x05\x06"
            || &bytes[0..4] == b"PK\x07\x08")
}

fn read_zip_mimetype(archive: &mut ZipArchive<&mut File>) -> Option<String> {
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).ok()?;
        if entry.name().eq_ignore_ascii_case("mimetype") {
            let mut s = String::new();
            let _ = entry.by_ref().take(200).read_to_string(&mut s);
            return Some(s.trim().to_string());
        }
    }
    None
}

/// Classe une archive ZIP d'après ses entrées (et son fichier `mimetype` éventuel).
pub fn classify_zip(names: Vec<String>, mimetype: Option<&str>) -> ZipClassification {
    let lower: Vec<String> = names
        .iter()
        .map(|n| n.replace('\\', "/").to_ascii_lowercase())
        .collect();
    let mt = mimetype.unwrap_or("").trim().to_ascii_lowercase();

    let class = |kind: FileKind, mime: &str, format: &str, detail: &str| ZipClassification {
        kind,
        mime: mime.to_string(),
        format: format.to_string(),
        detail: detail.to_string(),
    };

    if mt == "application/vnd.oasis.opendocument.text" {
        return class(
            FileKind::Document,
            "application/vnd.oasis.opendocument.text",
            "odt",
            "archive ODF de traitement de texte (mimetype ODT)",
        );
    }
    if mt == "application/vnd.oasis.opendocument.spreadsheet" {
        return class(
            FileKind::Document,
            "application/vnd.oasis.opendocument.spreadsheet",
            "ods",
            "archive ODF de tableur (mimetype ODS)",
        );
    }
    if mt == "application/vnd.oasis.opendocument.presentation" {
        return class(
            FileKind::Document,
            "application/vnd.oasis.opendocument.presentation",
            "odp",
            "archive ODF de présentation (mimetype ODP)",
        );
    }
    if mt == "application/epub+zip" {
        return class(
            FileKind::Document,
            "application/epub+zip",
            "epub",
            "archive EPUB (mimetype application/epub+zip)",
        );
    }
    if lower.iter().any(|n| n == "word/document.xml") {
        return class(
            FileKind::Document,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "docx",
            "archive OOXML avec word/document.xml (DOCX)",
        );
    }
    if lower.iter().any(|n| n == "xl/workbook.xml") {
        return class(
            FileKind::Document,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "xlsx",
            "archive OOXML avec xl/workbook.xml (XLSX)",
        );
    }
    if lower.iter().any(|n| n == "ppt/presentation.xml") {
        return class(
            FileKind::Document,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "pptx",
            "archive OOXML avec ppt/presentation.xml (PPTX)",
        );
    }
    if lower.iter().any(|n| n == "androidmanifest.xml")
        && lower
            .iter()
            .any(|n| n == "classes.dex" || n == "resources.arsc")
    {
        return class(
            FileKind::Executable,
            "application/vnd.android.package-archive",
            "apk",
            "archive Android avec AndroidManifest.xml et classes.dex (APK)",
        );
    }
    if lower.iter().any(|n| n == "meta-inf/container.xml")
        && lower.iter().any(|n| n.ends_with(".opf"))
    {
        return class(
            FileKind::Document,
            "application/epub+zip",
            "epub",
            "archive EPUB avec META-INF/container.xml et package .opf",
        );
    }
    if lower.iter().any(|n| n == "meta-inf/manifest.mf")
        && lower.iter().any(|n| n.ends_with(".class"))
    {
        return class(
            FileKind::Archive,
            "application/java-archive",
            "jar",
            "archive Java (META-INF/MANIFEST.MF et classes)",
        );
    }
    class(
        FileKind::Archive,
        "application/zip",
        "zip",
        "archive ZIP (en-tête PK)",
    )
}

fn strip_bom_and_ws(bytes: &[u8]) -> &[u8] {
    let mut i = 0;
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        i = 3;
    } else if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        i = 2;
    }
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    &bytes[i..]
}

/// Heuristique de détection de texte : pas d'octet nul, peu de caractères de contrôle.
pub fn looks_like_text(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return true; // texte UTF-16 avec BOM
    }
    let sample = &bytes[..bytes.len().min(16 * 1024)];
    if sample.iter().any(|&b| b == 0) {
        return false;
    }
    match std::str::from_utf8(sample) {
        Ok(s) => {
            let total = s.chars().count().max(1);
            let controls = s
                .chars()
                .filter(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{0c}'))
                .count();
            controls * 100 / total <= 2
        }
        Err(_) => {
            // Texte encodé en Windows-1252 / Latin-1 : imprimable mais pas UTF-8.
            let printable = sample
                .iter()
                .filter(|&&b| b >= 0x20 || matches!(b, b'\n' | b'\r' | b'\t' | 0x85 | 0xA0))
                .count();
            printable * 100 / sample.len().max(1) >= 92
        }
    }
}

pub fn format_label(format: &str) -> &'static str {
    match format {
        "jpeg" => "JPEG",
        "png" => "PNG",
        "gif" => "GIF",
        "bmp" => "BMP",
        "tiff" => "TIFF",
        "webp" => "WebP",
        "svg" => "SVG",
        "heic" => "HEIC",
        "avif" => "AVIF",
        "pdf" => "PDF",
        "docx" => "DOCX",
        "doc" => "DOC",
        "xlsx" => "XLSX",
        "xls" => "XLS",
        "pptx" => "PPTX",
        "ppt" => "PPT",
        "odt" => "ODT",
        "ods" => "ODS",
        "odp" => "ODP",
        "rtf" => "RTF",
        "epub" => "EPUB",
        "legacy_office" => "Office hérité (OLE2)",
        "ole2" => "OLE2",
        "msi" => "MSI",
        "zip" => "ZIP",
        "rar" => "RAR",
        "7z" => "7-Zip",
        "gzip" => "GZIP",
        "bzip2" => "BZIP2",
        "xz" => "XZ",
        "tar" => "TAR",
        "iso" => "ISO",
        "jar" => "JAR",
        "apk" => "APK",
        "pe" => "exécutable PE",
        "elf" => "exécutable ELF",
        "macho" => "Mach-O",
        "wasm" => "WebAssembly",
        "mp3" => "MP3",
        "wav" => "WAV",
        "flac" => "FLAC",
        "ogg" => "OGG",
        "m4a" => "M4A",
        "midi" => "MIDI",
        "mp4" => "MP4",
        "mov" => "MOV",
        "mkv" => "MKV",
        "webm" => "WebM",
        "avi" => "AVI",
        "flv" => "FLV",
        "mpeg" => "MPEG",
        "ogv" => "OGV",
        "text" => "texte",
        "markdown" => "Markdown",
        "csv" => "CSV",
        "html" => "HTML",
        "json" => "JSON",
        "xml" => "XML",
        "code" => "code source",
        "script" => "script",
        "sqlite" => "SQLite",
        "riff" => "RIFF",
        "empty" => "vide",
        "binary" => "binaire",
        _ => "format inconnu",
    }
}

fn is_document_ext(ext: &str) -> bool {
    matches!(
        ext,
        "pdf"
            | "doc"
            | "docx"
            | "odt"
            | "rtf"
            | "txt"
            | "md"
            | "markdown"
            | "xls"
            | "xlsx"
            | "ods"
            | "ppt"
            | "pptx"
            | "odp"
            | "csv"
            | "epub"
            | "ps"
    )
}

fn is_code_ext(ext: &str) -> bool {
    matches!(
        ext,
        "rs" | "py"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "jsx"
            | "c"
            | "h"
            | "cpp"
            | "cc"
            | "cxx"
            | "hpp"
            | "java"
            | "go"
            | "cs"
            | "php"
            | "rb"
            | "swift"
            | "kt"
            | "kts"
            | "scala"
            | "lua"
            | "r"
            | "sh"
            | "bash"
            | "zsh"
            | "ps1"
            | "bat"
            | "cmd"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "json"
            | "yaml"
            | "yml"
            | "toml"
            | "xml"
            | "sql"
            | "ini"
            | "cfg"
            | "vue"
            | "svelte"
    )
}

fn code_mime(ext: &str) -> &'static str {
    match ext {
        "rs" => "text/x-rust",
        "py" => "text/x-python",
        "js" | "mjs" | "cjs" => "text/javascript",
        "ts" | "tsx" => "text/x-typescript",
        "c" | "h" => "text/x-c",
        "cpp" | "cc" | "cxx" | "hpp" => "text/x-c++",
        "java" => "text/x-java",
        "go" => "text/x-go",
        "cs" => "text/x-csharp",
        "php" => "text/x-php",
        "rb" => "text/x-ruby",
        "html" | "htm" => "text/html",
        "css" | "scss" => "text/css",
        "json" => "application/json",
        "xml" => "application/xml",
        "yaml" | "yml" => "application/yaml",
        "toml" => "application/toml",
        "sql" => "application/sql",
        "sh" | "bash" | "zsh" => "text/x-shellscript",
        "ps1" => "text/x-powershell",
        "bat" | "cmd" => "text/x-batch",
        _ => "text/plain",
    }
}

/// Nature attendue d'après l'extension, uniquement pour signaler un décalage.
fn expected_family(ext: &str) -> Option<u8> {
    match ext {
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "markdown" | "xls" | "xlsx"
        | "ods" | "ppt" | "pptx" | "odp" | "csv" | "epub" | "ps" => Some(0),
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp" | "svg" | "heic"
        | "heif" | "avif" => Some(1),
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v" | "mpg" | "mpeg" | "3gp"
        | "ogv" => Some(2),
        "mp3" | "wav" | "flac" | "ogg" | "oga" | "m4a" | "aac" | "wma" | "opus" | "mid"
        | "midi" => Some(3),
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "iso" | "jar" | "appx"
        | "msix" => Some(4),
        "exe" | "msi" | "com" | "scr" | "apk" | "bat" | "cmd" | "ps1" | "sh" | "bash" | "rs"
        | "py" | "js" | "ts" | "c" | "cpp" | "cc" | "h" | "hpp" | "java" | "go" | "cs" | "php"
        | "rb" | "html" | "htm" | "css" | "json" | "yaml" | "yml" | "toml" | "xml" | "sql" => {
            Some(5)
        }
        _ => None,
    }
}

fn family_of(kind: FileKind) -> u8 {
    match kind {
        FileKind::Document => 0,
        FileKind::Image => 1,
        FileKind::Video => 2,
        FileKind::Audio => 3,
        FileKind::Archive => 4,
        FileKind::Executable | FileKind::SourceCode => 5,
        FileKind::Other => 6,
    }
}

/// Nature et type MIME attendus d'après la seule extension, sans lire aucun octet.
/// Sert au test de règle « sur le nom seul » : jamais un `DetectedFile` inventé.
/// Dérivé de la même table que `expected_family` / `is_code_ext` / `code_mime`.
pub fn extension_kind_mime(ext: &str) -> Option<(FileKind, &'static str)> {
    let e = ext.trim_start_matches('.').to_ascii_lowercase();
    if e.is_empty() {
        return None;
    }
    // Parité avec detect_bytes / detect_path pour les extensions dont la
    // nature ne suit pas la famille générique.
    match e.as_str() {
        "tsv" => return Some((FileKind::Document, "text/csv")),
        "log" | "text" => return Some((FileKind::Document, "text/plain")),
        // APPX/MSIX sont des archives ZIP ; detect_path les classe Archive (zip).
        "appx" | "msix" => return Some((FileKind::Archive, "application/zip")),
        // deb/rpm ne portent pas de signature reconnue par detect_bytes → Other.
        "deb" | "rpm" => return Some((FileKind::Other, "application/octet-stream")),
        _ => {}
    }
    if is_code_ext(&e) {
        return Some((FileKind::SourceCode, code_mime(&e)));
    }
    let (kind, mime) = match expected_family(&e)? {
        0 => (FileKind::Document, document_mime(&e)),
        1 => (FileKind::Image, image_mime(&e)),
        2 => (FileKind::Video, video_mime(&e)),
        3 => (FileKind::Audio, audio_mime(&e)),
        4 => (FileKind::Archive, archive_mime(&e)),
        5 => (
            FileKind::Executable,
            match e.as_str() {
                "apk" => "application/vnd.android.package-archive",
                "msi" => "application/x-msi",
                "exe" | "com" | "scr" => "application/vnd.microsoft.portable-executable",
                _ => "application/octet-stream",
            },
        ),
        _ => return None,
    };
    Some((kind, mime))
}

fn document_mime(ext: &str) -> &'static str {
    match ext {
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "odt" => "application/vnd.oasis.opendocument.text",
        "rtf" => "application/rtf",
        "txt" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "csv" => "text/csv",
        "epub" => "application/epub+zip",
        "ps" => "application/postscript",
        _ => "application/octet-stream",
    }
}

fn image_mime(ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "heic" | "heif" => "image/heic",
        "avif" => "image/avif",
        _ => "application/octet-stream",
    }
}

fn video_mime(ext: &str) -> &'static str {
    match ext {
        "mp4" | "m4v" => "video/mp4",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "wmv" => "video/x-ms-wmv",
        "flv" => "video/x-flv",
        "mpg" | "mpeg" => "video/mpeg",
        "3gp" => "video/3gpp",
        "ogv" => "video/ogg",
        _ => "application/octet-stream",
    }
}

fn audio_mime(ext: &str) -> &'static str {
    match ext {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" | "oga" => "audio/ogg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "wma" => "audio/x-ms-wma",
        "opus" => "audio/opus",
        "mid" | "midi" => "audio/midi",
        _ => "application/octet-stream",
    }
}

fn archive_mime(ext: &str) -> &'static str {
    match ext {
        "zip" => "application/zip",
        "rar" => "application/vnd.rar",
        "7z" => "application/x-7z-compressed",
        "tar" => "application/x-tar",
        "gz" | "tgz" => "application/gzip",
        "bz2" => "application/x-bzip2",
        "xz" => "application/x-xz",
        "iso" => "application/x-iso9660-image",
        "jar" => "application/java-archive",
        _ => "application/octet-stream",
    }
}

fn mismatch_for(ext: &str, kind: FileKind, format: &str) -> Option<String> {
    if ext.is_empty() {
        return None;
    }
    let expected = expected_family(ext)?;
    if expected != family_of(kind) {
        return Some(format!(
            "extension .{ext} mais contenu réel {} ({})",
            kind.label_fr(),
            format_label(format)
        ));
    }
    // Cas d'un programme texte classé code source : .exe texte reste un décalage.
    if expected == 5
        && kind == FileKind::SourceCode
        && matches!(ext, "exe" | "com" | "scr" | "msi" | "appx" | "msix")
    {
        return Some(format!(
            "extension .{ext} mais contenu réel texte ({format})"
        ));
    }
    None
}

pub fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .trim_start_matches('.')
        .to_ascii_lowercase()
}

/// Lit jusqu'à `len` octets au début d'un chemin (pratique pour les tests et l'IA).
pub fn read_head(path: &Path, len: usize) -> std::io::Result<Vec<u8>> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; len];
    let n = f.read(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

/// Positionne un fichier au début (utilité publique pour les inspections).
pub fn rewind(file: &mut File) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(0)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docx_qui_est_en_realite_un_jpeg() {
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00,
        ];
        let d = detect_bytes(&jpeg, "docx");
        assert_eq!(d.kind, FileKind::Image);
        assert_eq!(d.format, "jpeg");
        assert_eq!(d.mime, "image/jpeg");
        assert!(d
            .extension_mismatch
            .as_deref()
            .unwrap_or("")
            .contains(".docx"));
        assert!(d
            .extension_mismatch
            .as_deref()
            .unwrap_or("")
            .contains("JPEG"));
    }

    #[test]
    fn fichier_vide_classe_autre_et_non_document() {
        let d = detect_bytes(&[], "pdf");
        assert_eq!(d.kind, FileKind::Other);
        assert_eq!(d.mime, "application/octet-stream");
        assert_eq!(d.format, "empty");
        assert_eq!(d.detail, "fichier vide");
    }

    #[test]
    fn extension_seule_donne_nature_et_mime() {
        assert_eq!(
            extension_kind_mime("PDF"),
            Some((FileKind::Document, "application/pdf"))
        );
        assert_eq!(
            extension_kind_mime(".jpg"),
            Some((FileKind::Image, "image/jpeg"))
        );
        assert_eq!(
            extension_kind_mime("rs"),
            Some((FileKind::SourceCode, "text/x-rust"))
        );
        assert_eq!(
            extension_kind_mime("exe"),
            Some((
                FileKind::Executable,
                "application/vnd.microsoft.portable-executable"
            ))
        );
        // Parité avec le détecteur réel.
        assert_eq!(
            extension_kind_mime("tsv"),
            Some((FileKind::Document, "text/csv"))
        );
        assert_eq!(
            extension_kind_mime("log"),
            Some((FileKind::Document, "text/plain"))
        );
        assert_eq!(
            extension_kind_mime("text"),
            Some((FileKind::Document, "text/plain"))
        );
        assert_eq!(
            extension_kind_mime("appx"),
            Some((FileKind::Archive, "application/zip"))
        );
        assert_eq!(
            extension_kind_mime("msix"),
            Some((FileKind::Archive, "application/zip"))
        );
        assert_eq!(
            extension_kind_mime("deb"),
            Some((FileKind::Other, "application/octet-stream"))
        );
        assert_eq!(
            extension_kind_mime("rpm"),
            Some((FileKind::Other, "application/octet-stream"))
        );
        assert_eq!(extension_kind_mime("inconnu"), None);
        assert_eq!(extension_kind_mime(""), None);
    }

    #[test]
    fn pdf_avec_extension_jpg_reste_un_document() {
        let pdf = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n";
        let d = detect_bytes(pdf, "jpg");
        assert_eq!(d.kind, FileKind::Document);
        assert_eq!(d.format, "pdf");
        assert!(d.extension_mismatch.is_some());
    }

    #[test]
    fn signatures_images_principales() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        assert_eq!(detect_bytes(&png, "txt").format, "png");
        assert_eq!(detect_bytes(b"GIF89a......", "gif").mime, "image/gif");
        assert_eq!(
            detect_bytes(b"RIFF\x10\x00\x00\x00WEBPVP8 ", "bin").format,
            "webp"
        );
        assert!(detect_bytes(&png, "txt").extension_mismatch.is_some());
    }

    #[test]
    fn signatures_video_et_audio() {
        let mp4 = [
            0, 0, 0, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm', 0, 0, 0, 0,
        ];
        let d = detect_bytes(&mp4, "mp4");
        assert_eq!(d.kind, FileKind::Video);
        assert_eq!(d.format, "mp4");
        assert_eq!(
            detect_bytes(b"ID3\x04\x00\x00\x00\x00\x00\x00", "mp3").kind,
            FileKind::Audio
        );
        assert_eq!(detect_bytes(b"fLaC\x00\x00\x00\x22", "flac").format, "flac");
        assert_eq!(
            detect_bytes(b"RIFF\x24\x00\x00\x00WAVEfmt ", "bin").mime,
            "audio/wav"
        );
        assert_eq!(
            detect_bytes(b"\x1A\x45\xDF\xA3\x01\x00", "webm").format,
            "webm"
        );
    }

    #[test]
    fn archives_et_executables() {
        assert_eq!(
            detect_bytes(b"PK\x03\x04reste", "bin").kind,
            FileKind::Archive
        );
        assert_eq!(detect_bytes(b"Rar!\x1a\x07\x00", "rar").format, "rar");
        assert_eq!(
            detect_bytes(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0], "x").format,
            "7z"
        );
        assert_eq!(
            detect_bytes(b"MZ\x90\x00\x03\x00\x00\x00", "bin").kind,
            FileKind::Executable
        );
        assert_eq!(
            detect_bytes(b"\x7FELF\x02\x01\x01\x00", "bin").format,
            "elf"
        );
        assert_eq!(
            detect_bytes(&[0xFE, 0xED, 0xFA, 0xCE, 0, 0, 0, 0], "bin").kind,
            FileKind::Executable
        );
    }

    #[test]
    fn archives_zip_documentaires() {
        let docx = classify_zip(
            vec!["[Content_Types].xml".into(), "word/document.xml".into()],
            None,
        );
        assert_eq!(docx.kind, FileKind::Document);
        assert_eq!(docx.format, "docx");
        let xlsx = classify_zip(vec!["xl/workbook.xml".into()], None);
        assert_eq!(xlsx.format, "xlsx");
        let pptx = classify_zip(vec!["ppt/presentation.xml".into()], None);
        assert_eq!(pptx.format, "pptx");
        let odt = classify_zip(
            vec!["content.xml".into(), "mimetype".into()],
            Some("application/vnd.oasis.opendocument.text"),
        );
        assert_eq!(odt.format, "odt");
        let epub = classify_zip(
            vec![
                "mimetype".into(),
                "META-INF/container.xml".into(),
                "OEBPS/content.opf".into(),
            ],
            Some("application/epub+zip"),
        );
        assert_eq!(epub.format, "epub");
        let apk = classify_zip(
            vec![
                "AndroidManifest.xml".into(),
                "classes.dex".into(),
                "resources.arsc".into(),
            ],
            None,
        );
        assert_eq!(apk.kind, FileKind::Executable);
        assert_eq!(apk.format, "apk");
        let zip = classify_zip(vec!["photo.jpg".into(), "notes.txt".into()], None);
        assert_eq!(zip.kind, FileKind::Archive);
        assert_eq!(zip.format, "zip");
    }

    #[test]
    fn texte_code_et_balises() {
        let code = b"fn main() {\n    println!(\"bonjour\");\n}\n";
        let d = detect_bytes(code, "rs");
        assert_eq!(d.kind, FileKind::SourceCode);
        assert_eq!(d.format, "code");
        let exe_texte = detect_bytes(b"ceci est un texte, pas un programme", "exe");
        assert_eq!(exe_texte.kind, FileKind::Document);
        assert!(exe_texte.extension_mismatch.is_some());
        let html = b"<!DOCTYPE html><html><body>bonjour</body></html>";
        assert_eq!(detect_bytes(html, "html").kind, FileKind::SourceCode);
        let svg = b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
        let d = detect_bytes(svg, "svg");
        assert_eq!(d.kind, FileKind::Image);
        assert_eq!(d.mime, "image/svg+xml");
    }

    #[test]
    fn binaire_inconnu_et_texte() {
        let bin = [0u8, 1, 2, 3, 4, 5, 0, 9, 10, 0, 255, 254, 0, 42];
        assert_eq!(detect_bytes(&bin, "bin").kind, FileKind::Other);
        let txt = "Facture EDF du mois de janvier — montant 128,40 €\n".as_bytes();
        let d = detect_bytes(txt, "txt");
        assert_eq!(d.kind, FileKind::Document);
        assert_eq!(d.format, "text");
        let faux_pdf = "Ceci est un simple fichier texte renommé en pdf".as_bytes();
        let d = detect_bytes(faux_pdf, "pdf");
        assert_eq!(d.kind, FileKind::Document);
        assert_eq!(d.format, "text");
    }
}
