use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode, Uri};
use relay_protocol::voice::{SetVoice, VoiceService};
use serde_json::{Value, json};
use tokio::sync::Mutex;

use super::*;

type Seen = Arc<Mutex<Vec<(String, HeaderMap, Bytes)>>>;

/// Faux service : répond sur `path`, 404 ailleurs, et garde ce qu'il a reçu.
async fn service(path: &'static str, status: StatusCode, answer: Value) -> (String, Seen) {
    let seen = Seen::default();
    let log = Arc::clone(&seen);
    let router = Router::new().fallback(async move |uri: Uri, headers: HeaderMap, body: Bytes| {
        log.lock().await.push((uri.path().to_owned(), headers, body));
        if uri.path() == path {
            (status, axum::Json(answer))
        } else {
            (StatusCode::NOT_FOUND, axum::Json(json!({})))
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (url, seen)
}

fn own(url: &str) -> SetVoice {
    SetVoice {
        service: VoiceService::Own,
        url: Some(url.to_owned()),
        key: None,
        model: None,
        language: Some("fr".to_owned()),
    }
}

fn speech() -> Vec<u8> {
    let tone =
        (0..16_000_u32).flat_map(|at| if at % 40 < 20 { 6000_i16 } else { -6000 }.to_le_bytes());
    wav(&tone.collect::<Vec<u8>>())
}

#[tokio::test]
async fn a_personal_server_is_tried_then_transcribes() {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::at(home.path());
    let voice = Dictation::load(&paths).unwrap();
    assert_eq!(voice.transcribe(&speech()).await.unwrap_err().code, "voice_not_set");

    // whisper.cpp ne connaît que son propre chemin.
    let (url, seen) = service("/inference", StatusCode::OK, json!({ "text": " Bonjour.\n" })).await;
    let status = voice.set(own(&url)).await.unwrap();
    assert_eq!(status.voice.unwrap().url, format!("{url}/inference"));
    assert_eq!(voice.transcribe(&speech()).await.unwrap().text, "Bonjour.");
    let (_, headers, body) = seen.lock().await.last().cloned().unwrap();
    assert!(headers["content-type"].to_str().unwrap().starts_with("multipart/form-data"));
    assert!(!headers.contains_key("authorization"));
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("name=\"language\"\r\n\r\nfr\r\n") && text.contains("worktree"));
    assert!(text.contains("filename=\"voice.wav\"") && text.contains("WAVEfmt "));

    // Un silence ne part pas : le service inventerait une phrase.
    let calls = seen.lock().await.len();
    assert_eq!(voice.transcribe(&wav(&[0; 32_000])).await.unwrap().text, "");
    assert_eq!(seen.lock().await.len(), calls);
    assert_eq!(voice.transcribe(b"RIFF").await.unwrap_err().code, "invalid_audio");

    // Le réglage survit au redémarrage, et s'oublie.
    assert!(Dictation::load(&paths).unwrap().status().voice.is_some());
    voice.clear().unwrap();
    assert!(Dictation::load(&paths).unwrap().status().voice.is_none());
}

#[tokio::test]
async fn a_key_stays_with_its_address_and_is_never_shown() {
    let home = tempfile::tempdir().unwrap();
    let voice = Dictation::load(&Paths::at(home.path())).unwrap();
    let path = "/v1/audio/transcriptions";
    let (first, seen) = service(path, StatusCode::OK, json!({ "text": "" })).await;
    let (other, elsewhere) = service(path, StatusCode::OK, json!({ "text": "" })).await;
    let status = voice.set(SetVoice { key: Some("cle-d-essai".into()), ..own(&first) }).await;
    let status = status.unwrap();
    assert!(status.voice.as_ref().unwrap().has_key);
    assert!(!serde_json::to_string(&status).unwrap().contains("cle-d-essai"));

    // Changer la langue garde la clé ; changer d'adresse, non.
    voice.set(SetVoice { language: None, ..own(&first) }).await.unwrap();
    assert_eq!(seen.lock().await.last().unwrap().1["authorization"], "Bearer cle-d-essai");
    assert!(!voice.set(own(&other)).await.unwrap().voice.unwrap().has_key);
    assert!(!elsewhere.lock().await.last().unwrap().1.contains_key("authorization"));
}

#[tokio::test]
async fn a_refusal_saves_nothing_and_says_why() {
    let home = tempfile::tempdir().unwrap();
    let voice = Dictation::load(&Paths::at(home.path())).unwrap();
    let path = "/v1/audio/transcriptions";
    for (status, code) in [
        (StatusCode::UNAUTHORIZED, "voice_key_refused"),
        (StatusCode::TOO_MANY_REQUESTS, "voice_limited"),
        (StatusCode::INTERNAL_SERVER_ERROR, "voice_failed"),
    ] {
        let (url, _) = service(path, status, json!({ "error": { "message": "non" } })).await;
        assert_eq!(voice.set(own(&url)).await.unwrap_err().code, code);
    }
    let (url, _) = service("/ailleurs", StatusCode::OK, json!({})).await;
    assert_eq!(voice.set(own(&url)).await.unwrap_err().code, "voice_not_found");
    let (url, _) = service(path, StatusCode::OK, json!({ "texte": "" })).await;
    assert_eq!(voice.set(own(&url)).await.unwrap_err().code, "voice_unreadable");
    let closed = voice.set(own("http://127.0.0.1:9")).await.unwrap_err();
    assert_eq!(closed.code, "voice_unreachable");
    let public = voice.set(own("http://whisper.example.com")).await.unwrap_err();
    assert_eq!(public.code, "voice_not_encrypted");
    let bare = SetVoice { service: VoiceService::Groq, ..own("") };
    assert_eq!(voice.set(bare).await.unwrap_err().code, "voice_key_missing");
    assert!(voice.status().voice.is_none());
}

#[tokio::test]
async fn each_service_is_spoken_to_in_its_own_way() {
    let (url, seen) = service("/api", StatusCode::OK, json!({ "text": "ok" })).await;
    let saved = Saved {
        service: VoiceService::Wispr,
        url: format!("{url}/api"),
        key: Some("fl-essai".into()),
        model: None,
        language: Some("fr".into()),
    };
    assert_eq!(ask(&saved, &[1; 640], LIMIT).await.unwrap(), "ok");
    let sent: Value = serde_json::from_slice(&seen.lock().await.last().unwrap().2).unwrap();
    assert_eq!(sent["language"], json!(["fr"]));
    let audio = STANDARD.decode(sent["audio"].as_str().unwrap()).unwrap();
    assert_eq!(samples(&audio).unwrap().len(), 640);

    let names = |service| {
        let saved = Saved { service, model: None, ..saved.clone() };
        fields(&saved).into_iter().map(|(name, _)| name).collect::<Vec<_>>()
    };
    assert!(names(VoiceService::Openai).contains(&"languages[]"));
    assert!(!names(VoiceService::Openai).contains(&"language"));
    assert!(names(VoiceService::Groq).contains(&"language"));
}

#[test]
fn a_recording_is_read_whatever_its_extra_blocks() {
    let plain = wav(&[1, 2, 3, 4]);
    assert_eq!(samples(&plain), Some(&[1, 2, 3, 4][..]));
    // L'iPhone ajoute un bloc de remplissage avant les données.
    let mut filled = plain[..36].to_vec();
    filled.extend_from_slice(b"FLLR\x03\0\0\0abc\0");
    filled.extend_from_slice(&plain[36..]);
    assert_eq!(samples(&filled), Some(&[1, 2, 3, 4][..]));
    let mut stereo = plain.clone();
    stereo[22] = 2;
    assert_eq!(samples(&stereo), None);
    assert_eq!(samples(&plain[..30]), None);
}
