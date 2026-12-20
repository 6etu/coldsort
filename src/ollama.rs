//! Client Ollama local. Toute adresse non locale est refusée : aucune donnée ne part sur internet.

use crate::config::AiSettings;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

pub const SUGGESTED_MODELS: &[&str] = &["qwen2.5:1.5b", "llama3.2:1b", "gemma3:1b", "phi3:mini"];

#[derive(Clone, Debug, PartialEq)]
pub struct AiProbe {
    pub models: Vec<String>,
    pub selected_available: bool,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct AiClassifyRequest {
    pub filename: String,
    pub extension: String,
    pub real_kind: String,
    pub mime: String,
    pub text_excerpt: String,
    /// Couples (nom du dossier cible, type de dossier).
    pub categories: Vec<(String, String)>,
    pub image_png_base64: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AiDecision {
    pub category: String,
    pub confidence: f32,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct OllamaClient {
    base_url: String,
    model: String,
    timeout: Duration,
}

impl OllamaClient {
    pub fn new(settings: &AiSettings) -> Result<Self, String> {
        let base_url = validate_local_endpoint(&settings.endpoint)?;
        let model = settings.model.trim().to_string();
        if model.is_empty() {
            return Err("aucun modèle Ollama sélectionné".to_string());
        }
        Ok(Self {
            base_url,
            model,
            timeout: Duration::from_secs(settings.timeout_secs.clamp(3, 300)),
        })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Liste les modèles installés via `GET /api/tags`.
    pub fn list_models(&self) -> Result<Vec<String>, String> {
        let url = format!("{}/api/tags", self.base_url);
        let response = ureq::get(&url)
            .timeout(self.timeout)
            .call()
            .map_err(|e| describe_ureq_error(&url, e))?;
        let tags: TagsResponse = response
            .into_json()
            .map_err(|e| format!("réponse Ollama illisible : {e}"))?;
        let mut models: Vec<String> = tags
            .models
            .into_iter()
            .map(|m| m.name)
            .filter(|n| !n.is_empty())
            .collect();
        models.sort();
        models.dedup();
        Ok(models)
    }

    /// Teste la connexion et vérifie si le modèle choisi est installé.
    pub fn probe(&self) -> Result<AiProbe, String> {
        let models = self.list_models()?;
        let selected_available = models.iter().any(|m| m == &self.model);
        let message = if selected_available {
            format!("ollama joignable · modèle « {} » prêt", self.model)
        } else if models.is_empty() {
            format!(
                "ollama joignable · aucun modèle installé (ollama pull {})",
                self.model
            )
        } else {
            format!(
                "ollama joignable · modèle « {} » absent (ollama pull {})",
                self.model, self.model
            )
        };
        Ok(AiProbe {
            models,
            selected_available,
            message,
        })
    }

    /// Demande une catégorie au modèle local, avec sortie JSON stricte.
    pub fn classify(&self, req: &AiClassifyRequest) -> Result<AiDecision, String> {
        let system = "Tu es un moteur de classement de fichiers, local et privé. \
Tu dois choisir exactement une catégorie parmi la liste fournie par l'utilisateur. \
Réponds uniquement par un objet JSON valide, sans texte autour, de la forme : \
{\"category\": \"nom exact de la catégorie\", \"confidence\": 0.0, \"reason\": \"explication courte en français\"}. \
N'invente aucune catégorie. Si aucune ne convient, choisis la catégorie de repli indiquée.";

        let mut user = String::new();
        user.push_str("Fichier à classer :\n");
        user.push_str(&format!("- nom : {}\n", req.filename));
        user.push_str(&format!("- extension : .{}\n", req.extension));
        user.push_str(&format!("- type réel détecté : {}\n", req.real_kind));
        user.push_str(&format!("- type MIME : {}\n", req.mime));
        if !req.text_excerpt.trim().is_empty() {
            user.push_str("\nExtrait de texte :\n\"\"\"\n");
            user.push_str(&req.text_excerpt.chars().take(1400).collect::<String>());
            user.push_str("\n\"\"\"\n");
        }
        if req.image_png_base64.is_some() {
            user.push_str("\nUne miniature PNG de l'image est jointe à ce message.\n");
        }
        user.push_str("\nCatégories autorisées (nom exact — type de contenu accepté) :\n");
        for (name, kind) in &req.categories {
            user.push_str(&format!("- \"{name}\" — {kind}\n"));
        }
        user.push_str("\nChoisis la catégorie la plus probable pour ce fichier.");

        let message = ChatMessage {
            role: "user",
            content: user,
            images: req.image_png_base64.as_ref().map(|img| vec![img.clone()]),
        };
        let body = ChatRequest {
            model: &self.model,
            stream: false,
            format: "json",
            messages: vec![
                ChatMessage {
                    role: "system",
                    content: system.to_string(),
                    images: None,
                },
                message,
            ],
            options: ChatOptions { temperature: 0.0 },
        };

        let url = format!("{}/api/chat", self.base_url);
        let response = ureq::post(&url)
            .timeout(self.timeout)
            .send_json(&body)
            .map_err(|e| describe_ureq_error(&url, e))?;
        let chat: ChatResponse = response
            .into_json()
            .map_err(|e| format!("réponse de chat Ollama illisible : {e}"))?;
        parse_chat_decision(&chat.message.content)
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    stream: bool,
    format: &'static str,
    messages: Vec<ChatMessage>,
    options: ChatOptions,
}

#[derive(Serialize)]
struct ChatOptions {
    temperature: f32,
}

#[derive(Serialize)]
struct ChatMessage {
    role: &'static str,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    images: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct ChatResponse {
    message: ChatResponseMessage,
}

#[derive(Deserialize)]
struct ChatResponseMessage {
    #[serde(default)]
    content: String,
}

#[derive(Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<TagModel>,
}

#[derive(Deserialize)]
struct TagModel {
    #[serde(default, alias = "model")]
    name: String,
}

#[derive(Deserialize)]
struct RawDecision {
    #[serde(default)]
    category: String,
    #[serde(default)]
    confidence: Option<f64>,
    #[serde(default)]
    reason: Option<String>,
}

/// Extrait et valide la décision JSON renvoyée par le modèle.
pub fn parse_chat_decision(content: &str) -> Result<AiDecision, String> {
    let trimmed = content.trim();
    let cleaned = trimmed
        .trim_start_matches("```json")
        .trim_start_matches("```JSON")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let json_slice = match (cleaned.find('{'), cleaned.rfind('}')) {
        (Some(a), Some(b)) if b >= a => &cleaned[a..=b],
        _ => cleaned,
    };
    let raw: RawDecision = serde_json::from_str(json_slice)
        .map_err(|e| format!("réponse IA non conforme (JSON attendu) : {e}"))?;
    let category = raw.category.trim().to_string();
    if category.is_empty() {
        return Err("réponse IA sans catégorie".to_string());
    }
    let confidence = raw.confidence.unwrap_or(0.5).clamp(0.0, 1.0) as f32;
    let reason = raw
        .reason
        .unwrap_or_default()
        .trim()
        .chars()
        .take(240)
        .collect::<String>();
    Ok(AiDecision {
        category,
        confidence,
        reason,
    })
}

/// N'accepte que les adresses locales en HTTP simple : localhost, 127.0.0.1 ou [::1].
pub fn validate_local_endpoint(endpoint: &str) -> Result<String, String> {
    let trimmed = endpoint.trim().trim_end_matches('/');
    let err = || {
        "adresse locale uniquement : http://localhost:11434, http://127.0.0.1:11434 ou http://[::1]:11434".to_string()
    };
    let rest = trimmed.strip_prefix("http://").ok_or_else(err)?;
    if rest.is_empty() || rest.contains('@') || rest.contains('?') || rest.contains('#') {
        return Err(err());
    }
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    if !path.is_empty() && path != "/" {
        return Err(err());
    }
    if authority.is_empty() {
        return Err(err());
    }
    let host = if let Some(after_bracket) = authority.strip_prefix('[') {
        match after_bracket.find(']') {
            Some(i) => &after_bracket[..i],
            None => return Err(err()),
        }
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let host_lower = host.to_ascii_lowercase();
    if matches!(host_lower.as_str(), "localhost" | "127.0.0.1" | "::1") {
        Ok(trimmed.to_string())
    } else {
        Err(err())
    }
}

fn describe_ureq_error(url: &str, err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, _) => format!("Ollama a répondu HTTP {code} sur {url}"),
        ureq::Error::Transport(t) => format!("Ollama injoignable sur {url} ({t})"),
    }
}

/// Crée une miniature PNG (224 px max) encodée en base64 pour l'envoi à un modèle de vision.
pub fn make_thumbnail_base64(path: &Path) -> Option<String> {
    let img = image::open(path).ok()?;
    let thumb = img.thumbnail(224, 224);
    let mut cursor = Cursor::new(Vec::new());
    thumb.write_to(&mut cursor, image::ImageFormat::Png).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(cursor.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_locales_acceptees() {
        assert_eq!(
            validate_local_endpoint("http://localhost:11434/").unwrap(),
            "http://localhost:11434"
        );
        assert_eq!(
            validate_local_endpoint(" http://127.0.0.1:11434 ").unwrap(),
            "http://127.0.0.1:11434"
        );
        assert_eq!(
            validate_local_endpoint("http://[::1]:11434").unwrap(),
            "http://[::1]:11434"
        );
    }

    #[test]
    fn adresses_distantes_refusees() {
        for bad in [
            "http://example.com:11434",
            "https://localhost:11434",
            "http://localhost.evil.com:11434",
            "http://localhost@evil.com:11434",
            "http://192.168.1.20:11434",
            "http://localhost:11434/api/chat",
            "localhost:11434",
            "",
        ] {
            assert!(
                validate_local_endpoint(bad).is_err(),
                "devrait refuser {bad}"
            );
        }
    }

    #[test]
    fn lecture_reponse_json_ia() {
        let d = parse_chat_decision("```json\n{\"category\":\"Documents\",\"confidence\":0.82,\"reason\":\"scan de document\"}\n```").unwrap();
        assert_eq!(d.category, "Documents");
        assert!((d.confidence - 0.82).abs() < 0.001);
        assert_eq!(d.reason, "scan de document");
        assert!(parse_chat_decision("pas du json").is_err());
        assert!(parse_chat_decision("{\"category\":\"\"}").is_err());
    }

    #[test]
    fn miniature_png_encodee() {
        let dir = std::env::temp_dir().join(format!("coldsort-thumb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("image.png");
        let img = image::RgbImage::from_fn(320, 200, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, 120])
        });
        img.save(&path).unwrap();
        let b64 = make_thumbnail_base64(&path).expect("miniature");
        assert!(b64.len() > 50);
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        let thumb = image::load_from_memory(&decoded).unwrap();
        assert!(thumb.width() <= 224 && thumb.height() <= 224);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
