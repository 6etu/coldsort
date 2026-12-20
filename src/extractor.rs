//! Extraction de texte des documents : PDF, DOCX, ODT, PPTX, XLSX/XLS/ODS, EPUB, RTF, HTML, texte.

use crate::detector::DetectedFile;
use crate::model::FileKind;
use calamine::{open_workbook_auto, Reader};
use quick_xml::events::Event;
use quick_xml::Reader as XmlReader;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use zip::ZipArchive;

pub const DEFAULT_MAX_CHARS: usize = 8000;

/// Extrait un texte exploitable (borné à `max_chars`) selon le format réel détecté.
/// Retourne `None` si le format n'a pas de texte extractible ou en cas d'échec.
pub fn extract_text(path: &Path, detected: &DetectedFile, max_chars: usize) -> Option<String> {
    if !matches!(detected.kind, FileKind::Document | FileKind::SourceCode) {
        return None;
    }
    let raw = match detected.format.as_str() {
        "pdf" => extract_pdf(path),
        "docx" => extract_ooxml(path, "word/document.xml"),
        "pptx" => extract_pptx(path),
        "odt" | "odp" => extract_ooxml(path, "content.xml"),
        "xlsx" | "xls" | "ods" => extract_spreadsheet(path),
        "legacy_office" if detected.extension == "xls" => extract_spreadsheet(path),
        "epub" => extract_epub(path),
        "rtf" => extract_rtf(path),
        "html" => read_text_file(path).map(|s| strip_markup(&s)),
        "text" | "markdown" | "csv" | "code" | "json" | "xml" | "script" => read_text_file(path),
        _ => None,
    }?;
    let cleaned = clean_text(&raw);
    if cleaned.is_empty() {
        None
    } else {
        Some(truncate_chars(&cleaned, max_chars))
    }
}

fn extract_pdf(path: &Path) -> Option<String> {
    let result = std::panic::catch_unwind(|| pdf_extract::extract_text(path));
    match result {
        Ok(Ok(text)) => Some(text),
        _ => None,
    }
}

fn extract_ooxml(path: &Path, entry: &str) -> Option<String> {
    let bytes = read_zip_entry(path, entry)?;
    let xml = String::from_utf8_lossy(&bytes);
    Some(xml_to_text(&xml))
}

fn extract_pptx(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut slides: Vec<(u32, String)> = archive
        .file_names()
        .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
        .map(|n| {
            let num = n
                .trim_start_matches("ppt/slides/slide")
                .trim_end_matches(".xml")
                .parse::<u32>()
                .unwrap_or(0);
            (num, n.to_string())
        })
        .collect();
    slides.sort_by_key(|(n, _)| *n);
    let mut out = String::new();
    for (_, name) in slides {
        if let Ok(mut entry) = archive.by_name(&name) {
            let mut xml = String::new();
            if entry.read_to_string(&mut xml).is_ok() {
                out.push_str(&xml_to_text(&xml));
                out.push('\n');
            }
        }
    }
    Some(out)
}

fn extract_epub(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let names: Vec<String> = archive
        .file_names()
        .filter(|n| {
            let l = n.to_ascii_lowercase();
            l.ends_with(".xhtml") || l.ends_with(".html") || l.ends_with(".htm")
        })
        .map(|n| n.to_string())
        .collect();
    let mut out = String::new();
    for name in names {
        if let Ok(mut entry) = archive.by_name(&name) {
            let mut html = String::new();
            if entry.read_to_string(&mut html).is_ok() {
                out.push_str(&strip_markup(&html));
                out.push('\n');
            }
        }
    }
    Some(out)
}

fn extract_spreadsheet(path: &Path) -> Option<String> {
    let result = std::panic::catch_unwind(|| -> Option<String> {
        let mut workbook = open_workbook_auto(path).ok()?;
        let names = workbook.sheet_names();
        let mut out = String::new();
        for name in names {
            if let Ok(range) = workbook.worksheet_range(&name) {
                out.push_str(&name);
                out.push('\n');
                for row in range.rows().take(300) {
                    let cells: Vec<String> = row
                        .iter()
                        .take(40)
                        .map(|c| c.to_string().trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !cells.is_empty() {
                        out.push_str(&cells.join(" | "));
                        out.push('\n');
                    }
                    if out.len() > 200_000 {
                        break;
                    }
                }
            }
        }
        Some(out)
    });
    match result {
        Ok(v) => v,
        Err(_) => None,
    }
}

fn extract_rtf(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let raw = String::from_utf8_lossy(&bytes);
    Some(strip_rtf(&raw))
}

fn read_zip_entry(path: &Path, entry: &str) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut file = archive.by_name(entry).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn read_text_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(512 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    let s = String::from_utf8_lossy(&bytes)
        .trim_start_matches('\u{feff}')
        .to_string();
    Some(s)
}

/// Convertit un XML (OOXML, ODF, slides) en texte lisible.
pub fn xml_to_text(xml: &str) -> String {
    let mut reader = XmlReader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut out = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Text(e)) => {
                if let Ok(t) = e.unescape() {
                    out.push_str(&t);
                }
            }
            Ok(Event::CData(e)) => {
                out.push_str(&String::from_utf8_lossy(e.as_ref()));
            }
            Ok(Event::End(e)) => {
                let local = e.local_name();
                let name = local.as_ref();
                if is_block_tag(name) {
                    out.push('\n');
                } else if name == b"tab" {
                    out.push('\t');
                }
            }
            Ok(Event::Empty(e)) => {
                let local = e.local_name();
                let name = local.as_ref();
                if name == b"br" || name == b"cr" {
                    out.push('\n');
                } else if name == b"tab" {
                    out.push('\t');
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn is_block_tag(name: &[u8]) -> bool {
    matches!(
        name,
        b"p" | b"h"
            | b"h1"
            | b"h2"
            | b"h3"
            | b"h4"
            | b"h5"
            | b"h6"
            | b"tr"
            | b"li"
            | b"div"
            | b"table"
            | b"section"
            | b"title"
    )
}

/// Retire les balises HTML/XML et décode les entités courantes.
pub fn strip_markup(input: &str) -> String {
    let mut out = String::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                // Les balises de bloc créent une séparation.
                let mut tag = String::new();
                while let Some(&next) = chars.peek() {
                    if next == '>' {
                        chars.next();
                        break;
                    }
                    tag.push(next);
                    chars.next();
                }
                let tag_l = tag.trim_start_matches('/').trim().to_ascii_lowercase();
                let tag_name = tag_l.split_whitespace().next().unwrap_or("");
                if matches!(
                    tag_name,
                    "p" | "div"
                        | "br"
                        | "li"
                        | "tr"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "title"
                        | "section"
                ) {
                    out.push('\n');
                } else if tag_name == "script" || tag_name == "style" {
                    // Ignorer le contenu de script/style.
                    let close = format!("</{tag_name}");
                    let rest: String = chars.clone().collect();
                    if let Some(pos) = rest.to_ascii_lowercase().find(&close) {
                        let skip = rest[..pos].chars().count() + close.len() + 1;
                        for _ in 0..skip {
                            chars.next();
                        }
                    }
                }
            }
            '>' => {}
            '&' => {
                let mut entity = String::new();
                while let Some(&next) = chars.peek() {
                    if next == ';' || entity.len() > 10 {
                        if next == ';' {
                            chars.next();
                        }
                        break;
                    }
                    entity.push(next);
                    chars.next();
                }
                let decoded = match entity.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" | "#39" => Some('\''),
                    "nbsp" => Some(' '),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                    }
                    _ if entity.starts_with('#') => {
                        entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                    }
                    _ => None,
                };
                if let Some(c) = decoded {
                    out.push(c);
                } else {
                    out.push('&');
                    out.push_str(&entity);
                    out.push(';');
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Retire les mots de contrôle RTF et conserve le texte.
pub fn strip_rtf(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    let mut skip_group_depth: Option<usize> = None;
    let mut depth = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'{' => {
                depth += 1;
                i += 1;
                // Groupes de destinations ignorés : {\*\...}, {\fonttbl...}, {\colortbl...}, {\stylesheet...}, {\info...}
                let rest = &input[i..];
                let lower = rest.to_ascii_lowercase();
                if skip_group_depth.is_none()
                    && (rest.starts_with("\\*")
                        || lower.starts_with("\\fonttbl")
                        || lower.starts_with("\\colortbl")
                        || lower.starts_with("\\stylesheet")
                        || lower.starts_with("\\info")
                        || lower.starts_with("\\pict"))
                {
                    skip_group_depth = Some(depth);
                }
            }
            b'}' => {
                if let Some(d) = skip_group_depth {
                    if depth == d {
                        skip_group_depth = None;
                    }
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'\\' if skip_group_depth.is_none() => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                let c = bytes[i];
                if c == b'\'' && i + 2 < bytes.len() {
                    if let Ok(v) = u8::from_str_radix(&input[i + 1..i + 3], 16) {
                        out.push(v as char);
                    }
                    i += 3;
                } else if c == b'\\' || c == b'{' || c == b'}' {
                    out.push(c as char);
                    i += 1;
                } else if c == b'~' {
                    out.push(' ');
                    i += 1;
                } else if c.is_ascii_alphabetic() {
                    let start = i;
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = &input[start..i];
                    while i < bytes.len() && (bytes[i] == b'-' || bytes[i].is_ascii_digit()) {
                        i += 1;
                    }
                    if i < bytes.len() && bytes[i] == b' ' {
                        i += 1;
                    }
                    match word {
                        "par" | "line" => out.push('\n'),
                        "tab" => out.push('\t'),
                        _ => {}
                    }
                } else {
                    i += 1;
                }
            }
            _ => {
                if skip_group_depth.is_none() {
                    if b == b'\r' || b == b'\n' {
                        // Les retours à la ligne du source RTF ne sont pas du texte.
                    } else {
                        // Copie le caractère UTF-8 complet.
                        let ch = input[i..].chars().next().unwrap_or(' ');
                        out.push(ch);
                        i += ch.len_utf8();
                        continue;
                    }
                }
                i += 1;
            }
        }
    }
    out
}

/// Nettoie un texte : espaces insécables, lignes vides, espaces multiples.
pub fn clean_text(input: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for raw_line in input
        .replace('\u{a0}', " ")
        .replace('\u{202f}', " ")
        .lines()
    {
        let mut line = String::new();
        let mut last_space = false;
        for ch in raw_line.chars() {
            if ch == ' ' || ch == '\t' {
                if !last_space && !line.is_empty() {
                    line.push(' ');
                }
                last_space = true;
            } else if ch.is_control() && ch != '\t' {
                continue;
            } else {
                line.push(ch);
                last_space = false;
            }
        }
        let trimmed = line.trim().to_string();
        if !trimmed.is_empty() {
            lines.push(trimmed);
        }
    }
    lines.join("\n")
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

/// Construit une archive ZIP en mémoire (utilisé par les tests et les fixtures).
pub fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            if writer.start_file(*name, options).is_ok() {
                let _ = writer.write_all(data);
            }
        }
        let _ = writer.finish();
    }
    cursor.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detector::{detect_bytes, detect_path};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "coldsort-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    fn minimal_pdf(text: &str) -> Vec<u8> {
        let escaped = text
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)");
        let content = format!("BT /F1 18 Tf 72 720 Td ({escaped}) Tj ET");
        let objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
            format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, obj) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, obj).as_bytes());
        }
        let xref = pdf.len();
        pdf.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for off in offsets {
            pdf.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
                objects.len() + 1,
                xref
            )
            .as_bytes(),
        );
        pdf
    }

    #[test]
    fn extraction_pdf_facture() {
        let path = temp_file(
            "facture_edf.pdf",
            &minimal_pdf("Facture EDF electricite janvier 2026 montant 128,40 EUR"),
        );
        let detected = detect_path(&path).unwrap();
        assert_eq!(detected.format, "pdf");
        let text = extract_text(&path, &detected, 2000).expect("texte PDF");
        assert!(
            text.to_lowercase().contains("facture"),
            "texte extrait : {text}"
        );
        assert!(text.to_lowercase().contains("edf"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn extraction_docx() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:body>
<w:p><w:r><w:t>Contrat de location</w:t></w:r></w:p>
<w:p><w:r><w:t>Entre les soussignés, bail du logement.</w:t></w:r></w:p>
</w:body></w:document>"#;
        let bytes = build_zip(&[
            ("[Content_Types].xml", b"<Types/>"),
            ("word/document.xml", xml.as_bytes()),
        ]);
        let path = temp_file("contrat.docx", &bytes);
        let detected = detect_path(&path).unwrap();
        assert_eq!(detected.format, "docx");
        let text = extract_text(&path, &detected, 2000).unwrap();
        assert!(text.contains("Contrat de location"));
        assert!(text.contains("bail du logement"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn extraction_odt() {
        let content = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
<office:body><office:text><text:p>Reçu de paiement</text:p><text:p>Montant réglé : 42,00 EUR</text:p></office:text></office:body>
</office:document-content>"#;
        let bytes = build_zip(&[
            ("mimetype", b"application/vnd.oasis.opendocument.text"),
            ("content.xml", content.as_bytes()),
        ]);
        let path = temp_file("recu.odt", &bytes);
        let detected = detect_path(&path).unwrap();
        assert_eq!(detected.format, "odt");
        let text = extract_text(&path, &detected, 2000).unwrap();
        assert!(text.contains("Reçu de paiement"));
        assert!(text.contains("42,00 EUR"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn extraction_texte_rtf_et_html() {
        let txt = temp_file(
            "notes.txt",
            "Notes de cours : algorithmique et complexité".as_bytes(),
        );
        let d = detect_path(&txt).unwrap();
        let text = extract_text(&txt, &d, 2000).unwrap();
        assert!(text.contains("algorithmique"));

        let rtf = temp_file(
            "lettre.rtf",
            br"{\rtf1\ansi{\fonttbl\f0 Arial;}\f0\fs24 Madame, Monsieur,\par Cordialement.}",
        );
        let d = detect_path(&rtf).unwrap();
        assert_eq!(d.format, "rtf");
        let text = extract_text(&rtf, &d, 2000).unwrap();
        assert!(text.contains("Madame, Monsieur"));
        assert!(text.contains("Cordialement"));
        assert!(!text.contains("fonttbl"));

        let html = temp_file("page.html", b"<html><head><style>p{color:red}</style></head><body><h1>Attestation</h1><p>Assurance &amp; mutuelle</p></body></html>");
        let d = detect_path(&html).unwrap();
        let text = extract_text(&html, &d, 2000).unwrap();
        assert!(text.contains("Attestation"));
        assert!(text.contains("Assurance & mutuelle"));
        assert!(!text.contains("color:red"));

        let _ = fs::remove_dir_all(txt.parent().unwrap());
        let _ = fs::remove_dir_all(rtf.parent().unwrap());
        let _ = fs::remove_dir_all(html.parent().unwrap());
    }

    #[test]
    fn extraction_ppt_et_xlsx_sans_panique() {
        let slide = r#"<p:sld xmlns:p="urn:p" xmlns:a="urn:a"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Cours de physique quantique</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
        let bytes = build_zip(&[
            ("ppt/presentation.xml", b"<p/>"),
            ("ppt/slides/slide1.xml", slide.as_bytes()),
        ]);
        let path = temp_file("cours.pptx", &bytes);
        let d = detect_path(&path).unwrap();
        assert_eq!(d.format, "pptx");
        let text = extract_text(&path, &d, 2000).unwrap();
        assert!(text.contains("Cours de physique quantique"));
        let _ = fs::remove_dir_all(path.parent().unwrap());

        // Un fichier xlsx corrompu ne doit jamais faire planter l'extraction.
        let bad = temp_file(
            "corrompu.xlsx",
            &build_zip(&[("xl/workbook.xml", b"<not-valid")]),
        );
        let d = detect_bytes(b"PK\x03\x04", "xlsx");
        assert_eq!(d.kind, FileKind::Archive);
        let _ = extract_text(
            &bad,
            &DetectedFile {
                kind: FileKind::Document,
                format: "xlsx".into(),
                ..d
            },
            100,
        );
        let _ = fs::remove_dir_all(bad.parent().unwrap());
    }
}
