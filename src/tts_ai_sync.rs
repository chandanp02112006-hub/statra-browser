use crate::storage::{AiSettings, PersistedData, SyncSettings, TtsSettings};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize)]
pub struct VoiceCatalogEntry {
    pub id: String,
    pub label: String,
    pub locale: String,
    pub gender: String,
    pub size_label: String,
}

pub fn voice_catalog() -> Vec<VoiceCatalogEntry> {
    let list = [
        ("en-US-AvaMultilingualNeural", "Ava Multilingual (Neural — Auto Multi-Lang)", "multi", "Female", "~1.4 MB"),
        ("en-US-AndrewMultilingualNeural", "Andrew Multilingual (Neural — Auto Multi-Lang)", "multi", "Male", "~1.4 MB"),
        ("en-US-EmmaMultilingualNeural", "Emma Multilingual (Neural — Auto Multi-Lang)", "multi", "Female", "~1.4 MB"),
        ("en-US-AriaNeural", "Aria (US Natural)", "en-US", "Female", "~1.2 MB"),
        ("en-US-GuyNeural", "Guy (US Natural)", "en-US", "Male", "~1.2 MB"),
        ("en-US-JennyNeural", "Jenny (US Conversational)", "en-US", "Female", "~1.2 MB"),
        ("en-GB-SoniaNeural", "Sonia (UK British)", "en-GB", "Female", "~1.2 MB"),
        ("en-GB-RyanNeural", "Ryan (UK British)", "en-GB", "Male", "~1.2 MB"),
        ("en-IN-NeerjaNeural", "Neerja (Indian English)", "en-IN", "Female", "~1.2 MB"),
        ("en-IN-PrabhatNeural", "Prabhat (Indian English)", "en-IN", "Male", "~1.2 MB"),
        ("en-AU-NatashaNeural", "Natasha (Australian)", "en-AU", "Female", "~1.2 MB"),
        ("hi-IN-SwaraNeural", "Swara (Hindi)", "hi-IN", "Female", "~1.2 MB"),
        ("kn-IN-SapnaNeural", "Sapna (Kannada)", "kn-IN", "Female", "~1.2 MB"),
        ("ja-JP-NanamiNeural", "Nanami (Japanese)", "ja-JP", "Female", "~1.2 MB"),
        ("de-DE-KatjaNeural", "Katja (German)", "de-DE", "Female", "~1.2 MB"),
        ("fr-FR-DeniseNeural", "Denise (French)", "fr-FR", "Female", "~1.2 MB"),
        ("es-ES-ElviraNeural", "Elvira (Spanish)", "es-ES", "Female", "~1.2 MB"),
    ];
    list.into_iter()
        .map(|(id, label, locale, gender, sz)| VoiceCatalogEntry {
            id: id.into(),
            label: label.into(),
            locale: locale.into(),
            gender: gender.into(),
            size_label: sz.into(),
        })
        .collect()
}

pub fn find_edge_tts_bin(config_root: &Path) -> Option<PathBuf> {
    let managed = if cfg!(windows) {
        config_root.join("tts-runtime").join("Scripts").join("edge-tts.exe")
    } else {
        config_root.join("tts-runtime").join("bin").join("edge-tts")
    };
    if managed.exists() {
        return Some(managed);
    }
    let locator = if cfg!(windows) { "where" } else { "which" };
    if let Ok(out) = Command::new(locator).arg("edge-tts").output() {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
    }
    None
}

/// Automatically installs the lightweight Edge TTS runtime inside the browser's own config dir
/// and downloads/verifies ONLY the single requested voice (never all voices at once).
pub fn download_single_voice(config_root: &Path, voice_id: &str) -> Result<String, String> {
    let bin = if let Some(b) = find_edge_tts_bin(config_root) {
        b
    } else {
        let venv_dir = config_root.join("tts-runtime");
        let venv_str = venv_dir.to_string_lossy().to_string();
        let candidates: &[(&str, &[&str])] = if cfg!(windows) {
            &[("py", &["-3", "-m", "venv"]), ("python", &["-m", "venv"]), ("python3", &["-m", "venv"])]
        } else {
            &[("python3", &["-m", "venv"]), ("python", &["-m", "venv"])]
        };
        let mut created = false;
        for (exe, base_args) in candidates {
            let mut cmd = Command::new(exe);
            cmd.args(*base_args).arg(&venv_str);
            if matches!(cmd.status(), Ok(st) if st.success()) {
                created = true;
                break;
            }
        }
        if !created {
            return Err("Python 3 was not found to install offline Neural TTS (you can still use Ava Multilingual directly in Read Aloud via Ctrl+Shift+U without downloading).".into());
        }
        let pip = if cfg!(windows) {
            venv_dir.join("Scripts").join("pip.exe")
        } else {
            venv_dir.join("bin").join("pip")
        };
        let pip_st = Command::new(&pip)
            .args(["install", "--quiet", "--no-cache-dir", "edge-tts"])
            .status()
            .map_err(|e| format!("Failed to fetch Statra TTS engine: {e}"))?;
        if !pip_st.success() {
            return Err("Could not download Statra TTS engine (check internet connection).".into());
        }
        if cfg!(windows) {
            venv_dir.join("Scripts").join("edge-tts.exe")
        } else {
            venv_dir.join("bin").join("edge-tts")
        }
    };

    let voices_dir = config_root.join("voices");
    let _ = std::fs::create_dir_all(&voices_dir);
    let sample_mp3 = voices_dir.join(format!("{voice_id}.sample.mp3"));
    let sample_str = sample_mp3.to_string_lossy().to_string();

    let status = Command::new(&bin)
        .args([
            "--voice",
            voice_id,
            "--text",
            "Voice ready.",
            "--write-media",
            &sample_str,
        ])
        .status()
        .map_err(|e| format!("Voice download failed: {e}"))?;

    if !status.success() {
        return Err(format!("Could not verify voice {voice_id}. Check your connection and try again."));
    }

    let meta_path = voices_dir.join(format!("{voice_id}.json"));
    let meta = serde_json::json!({
        "voice": voice_id,
        "installed_at": chrono::Utc::now().to_rfc3339(),
    });
    let _ = std::fs::write(meta_path, meta.to_string());
    Ok(format!("Downloaded voice {voice_id} inside Statra."))
}

pub fn remove_single_voice(config_root: &Path, voice_id: &str) {
    let voices_dir = config_root.join("voices");
    let _ = std::fs::remove_file(voices_dir.join(format!("{voice_id}.sample.mp3")));
    let _ = std::fs::remove_file(voices_dir.join(format!("{voice_id}.json")));
}

pub fn split_sentences(text: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        current.push(ch);
        let is_end = matches!(ch, '.' | '!' | '?' | '\n');
        if (is_end && current.trim().len() >= 25) || current.len() >= 220 {
            let trimmed = current.trim().to_string();
            if !trimmed.is_empty() {
                chunks.push(trimmed);
            }
            current.clear();
        }
    }
    let tail = current.trim().to_string();
    if !tail.is_empty() {
        chunks.push(tail);
    }
    if chunks.is_empty() && !text.trim().is_empty() {
        chunks.push(text.trim().to_string());
    }
    chunks.truncate(120);
    chunks
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsProgress {
    pub active: bool,
    pub paused: bool,
    pub index: usize,
    pub total: usize,
    pub text: String,
    pub voice: String,
    pub using_fallback: bool,
}

#[derive(Clone)]
pub struct TtsController {
    pub generation: Arc<AtomicU64>,
    pub paused: Arc<AtomicBool>,
    pub active_child: Arc<Mutex<Option<Child>>>,
    pub chunks: Arc<Mutex<Vec<String>>>,
    pub index: Arc<Mutex<usize>>,
}

impl TtsController {
    pub fn new() -> Self {
        Self {
            generation: Arc::new(AtomicU64::new(0)),
            paused: Arc::new(AtomicBool::new(false)),
            active_child: Arc::new(Mutex::new(None)),
            chunks: Arc::new(Mutex::new(Vec::new())),
            index: Arc::new(Mutex::new(0)),
        }
    }

    pub fn kill_current_child(&self) {
        if let Ok(mut guard) = self.active_child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        self.kill_current_child();
    }

    pub fn toggle_pause(&self) -> bool {
        let now_paused = !self.paused.load(Ordering::SeqCst);
        self.paused.store(now_paused, Ordering::SeqCst);
        if let Ok(guard) = self.active_child.lock() {
            if let Some(child) = guard.as_ref() {
                let pid = child.id().to_string();
                let sig = if now_paused { "-STOP" } else { "-CONT" };
                let _ = Command::new("kill").args([sig, &pid]).status();
            }
        }
        now_paused
    }

    pub fn play_chunk_edge(
        &self,
        gen: u64,
        config_root: &Path,
        text: &str,
        cfg: &TtsSettings,
    ) -> Result<bool, String> {
        if self.generation.load(Ordering::SeqCst) != gen {
            return Ok(true);
        }
        let Some(bin) = find_edge_tts_bin(config_root) else {
            return Ok(false);
        };
        let voice = if cfg.edge_voice.is_empty() {
            "en-US-AriaNeural"
        } else {
            &cfg.edge_voice
        };
        let rate = if cfg.rate.is_empty() { "+0%" } else { &cfg.rate };
        let out_mp3 = std::env::temp_dir().join(format!("zen-tts-{}-{gen}.mp3", std::process::id()));
        let out_str = out_mp3.to_string_lossy().to_string();

        let status = Command::new(&bin)
            .args(["--voice", voice, "--rate", rate, "--text", text, "--write-media", &out_str])
            .status()
            .map_err(|e| e.to_string())?;

        if !status.success() || self.generation.load(Ordering::SeqCst) != gen {
            let _ = std::fs::remove_file(&out_mp3);
            return Ok(status.success());
        }

        let players: &[(&str, &[&str])] = &[
            ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "quiet"]),
            ("mpv", &["--no-video", "--really-quiet"]),
            ("pw-play", &[]),
            ("mpg123", &["-q"]),
        ];

        for (pbin, args) in players {
            if matches!(Command::new("which").arg(pbin).output(), Ok(o) if o.status.success()) {
                if let Ok(child) = Command::new(pbin).args(*args).arg(&out_str).spawn() {
                    if let Ok(mut guard) = self.active_child.lock() {
                        *guard = Some(child);
                    }
                    // Wait until child exits or is killed
                    loop {
                        if self.generation.load(Ordering::SeqCst) != gen {
                            self.kill_current_child();
                            break;
                        }
                        let done = if let Ok(mut guard) = self.active_child.lock() {
                            if let Some(ch) = guard.as_mut() {
                                matches!(ch.try_wait(), Ok(Some(_)))
                            } else {
                                true
                            }
                        } else {
                            true
                        };
                        if done {
                            if let Ok(mut guard) = self.active_child.lock() {
                                *guard = None;
                            }
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(60));
                    }
                    let _ = std::fs::remove_file(&out_mp3);
                    return Ok(true);
                }
            }
        }

        let _ = std::fs::remove_file(&out_mp3);
        Ok(false)
    }
}

/// Ask AI (Gemini, OpenAI, Anthropic Claude, Groq, DeepSeek, OpenRouter, or Local Ollama) using system curl.
pub fn run_ai_prompt(prompt: &str, cfg: &AiSettings) -> Result<String, String> {
    let prov = cfg.provider.trim().to_ascii_lowercase();
    let chosen_model = if !cfg.model.trim().is_empty() {
        cfg.model.trim().to_string()
    } else if prov == "ollama" && !cfg.ollama_model.trim().is_empty() {
        cfg.ollama_model.trim().to_string()
    } else {
        match prov.as_str() {
            "openai" => "gpt-4o-mini".into(),
            "anthropic" => "claude-3-5-sonnet-latest".into(),
            "groq" => "llama-3.3-70b-versatile".into(),
            "deepseek" => "deepseek-chat".into(),
            "openrouter" => "openai/gpt-4o-mini".into(),
            "ollama" => "llama3.2".into(),
            _ => "gemini-2.5-flash".into(),
        }
    };

    if prov == "ollama" {
        let model = if !cfg.ollama_model.trim().is_empty() {
            cfg.ollama_model.trim()
        } else {
            chosen_model.as_str()
        };
        let body = serde_json::json!({
            "model": model,
            "prompt": prompt,
            "stream": false
        })
        .to_string();

        let out = Command::new("curl")
            .args(["-sS", "-X", "POST", "http://localhost:11434/api/generate", "-H", "Content-Type: application/json", "-d", &body])
            .output()
            .map_err(|e| format!("Failed to reach Ollama: {e}"))?;

        let raw = String::from_utf8_lossy(&out.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|_| "Ollama is not running on localhost:11434. Start Ollama or pick a cloud AI provider in Settings → Extensions & AI.".to_string())?;
        return Ok(parsed["response"].as_str().unwrap_or("No response from Ollama.").to_string());
    }

    let key = cfg.api_key.trim();
    if key.is_empty() {
        return Err(format!("Add your API key for '{}' (or switch to local Ollama) in Statra Settings → Extensions & AI.", cfg.provider));
    }

    if prov == "anthropic" {
        let body = serde_json::json!({
            "model": chosen_model,
            "max_tokens": 1024,
            "messages": [{ "role": "user", "content": prompt }]
        })
        .to_string();
        let key_hdr = format!("x-api-key: {key}");
        let out = Command::new("curl")
            .args([
                "-sS", "-X", "POST", "https://api.anthropic.com/v1/messages",
                "-H", "Content-Type: application/json",
                "-H", "anthropic-version: 2023-06-01",
                "-H", &key_hdr,
                "-d", &body,
            ])
            .output()
            .map_err(|e| format!("Network error: {e}"))?;
        let raw = String::from_utf8_lossy(&out.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|_| "Invalid response from Anthropic API.".to_string())?;
        if let Some(txt) = parsed["content"][0]["text"].as_str() {
            return Ok(txt.to_string());
        }
        if let Some(err) = parsed["error"]["message"].as_str() {
            return Err(format!("Anthropic API error: {err}"));
        }
        return Err("No response returned by Anthropic API.".to_string());
    }

    if matches!(prov.as_str(), "openai" | "groq" | "deepseek" | "openrouter") {
        let endpoint = match prov.as_str() {
            "groq" => "https://api.groq.com/openai/v1/chat/completions",
            "deepseek" => "https://api.deepseek.com/chat/completions",
            "openrouter" => "https://openrouter.ai/api/v1/chat/completions",
            _ => "https://api.openai.com/v1/chat/completions",
        };
        let body = serde_json::json!({
            "model": chosen_model,
            "messages": [{ "role": "user", "content": prompt }]
        })
        .to_string();
        let auth_hdr = format!("Authorization: Bearer {key}");
        let mut cmd = Command::new("curl");
        cmd.args([
            "-sS", "-X", "POST", endpoint,
            "-H", "Content-Type: application/json",
            "-H", &auth_hdr,
        ]);
        if prov == "openrouter" {
            cmd.args(["-H", "HTTP-Referer: https://statra.browser", "-H", "X-Title: Statra Browser"]);
        }
        let out = cmd.args(["-d", &body]).output().map_err(|e| format!("Network error: {e}"))?;
        let raw = String::from_utf8_lossy(&out.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|_| format!("Invalid response from {} API.", cfg.provider))?;
        if let Some(txt) = parsed["choices"][0]["message"]["content"].as_str() {
            return Ok(txt.to_string());
        }
        if let Some(err) = parsed["error"]["message"].as_str() {
            return Err(format!("{} API error: {err}", cfg.provider));
        }
        return Err(format!("No response returned by {} API.", cfg.provider));
    }

    // Default: Google Gemini API
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{chosen_model}:generateContent?key={key}"
    );
    let body = serde_json::json!({
        "contents": [{ "parts": [{ "text": prompt }] }]
    })
    .to_string();

    let out = Command::new("curl")
        .args(["-sS", "-X", "POST", &url, "-H", "Content-Type: application/json", "-d", &body])
        .output()
        .map_err(|e| format!("Network error: {e}"))?;

    let raw = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|_| "Invalid response from Gemini API.".to_string())?;

    if let Some(txt) = parsed["candidates"][0]["content"]["parts"][0]["text"].as_str() {
        Ok(txt.to_string())
    } else if let Some(err) = parsed["error"]["message"].as_str() {
        Err(format!("Gemini API error: {err}"))
    } else {
        Err("No response returned by Gemini API.".to_string())
    }
}

/// Upload full browser state to GitHub Gist or Google Drive, replacing/removing the previous saved file.
pub fn cloud_sync_upload(data: &PersistedData, cfg: &SyncSettings) -> Result<(String, String), String> {
    let payload_json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;

    if cfg.provider == "github" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your GitHub Personal Access Token (gist scope) in Settings → Cloud Sync.".into());
        }
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());
        let body = serde_json::json!({
            "description": "Statra Browser Sync Snapshot",
            "public": false,
            "files": {
                "zen-rust-sync.json": { "content": payload_json }
            }
        })
        .to_string();

        let (method, url) = if !cfg.remote_file_id.trim().is_empty() {
            ("PATCH", format!("https://api.github.com/gists/{}", cfg.remote_file_id.trim()))
        } else {
            ("POST", "https://api.github.com/gists".to_string())
        };

        let out = Command::new("curl")
            .args([
                "-sS", "-X", method, &url,
                "-H", &auth,
                "-H", "Accept: application/vnd.github+json",
                "-H", "Content-Type: application/json",
                "-d", &body,
            ])
            .output()
            .map_err(|e| e.to_string())?;

        let raw = String::from_utf8_lossy(&out.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "GitHub API returned invalid JSON.".to_string())?;
        if let Some(id) = parsed["id"].as_str() {
            return Ok((id.to_string(), format!("Synced to GitHub Gist ({id}) — previous snapshot replaced.")));
        }
        return Err(parsed["message"].as_str().unwrap_or("GitHub sync failed.").to_string());
    }

    if cfg.provider == "gdrive" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your Google Drive OAuth Access Token in Settings → Cloud Sync.".into());
        }
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());

        if !cfg.remote_file_id.trim().is_empty() {
            let del_url = format!("https://www.googleapis.com/drive/v3/files/{}", cfg.remote_file_id.trim());
            let _ = Command::new("curl").args(["-sS", "-X", "DELETE", &del_url, "-H", &auth]).output();
        }

        let tmp_file = std::env::temp_dir().join(format!("zen-sync-{}.json", std::process::id()));
        std::fs::write(&tmp_file, &payload_json).map_err(|e| e.to_string())?;
        let tmp_str = tmp_file.to_string_lossy().to_string();

        let out = Command::new("curl")
            .args([
                "-sS", "-X", "POST",
                "https://www.googleapis.com/upload/drive/v3/files?uploadType=media",
                "-H", &auth,
                "-H", "Content-Type: application/json",
                "--data-binary", &format!("@{tmp_str}"),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&tmp_file);

        let raw = String::from_utf8_lossy(&out.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "Google Drive API returned invalid JSON.".to_string())?;
        if let Some(id) = parsed["id"].as_str() {
            let meta_url = format!("https://www.googleapis.com/drive/v3/files/{id}");
            let _ = Command::new("curl")
                .args(["-sS", "-X", "PATCH", &meta_url, "-H", &auth, "-H", "Content-Type: application/json", "-d", r#"{"name":"zen-rust-sync.json"}"#])
                .output();
            return Ok((id.to_string(), format!("Synced to Google Drive ({id}) — previous file removed.")));
        }
        return Err(parsed["error"]["message"].as_str().unwrap_or("Google Drive sync failed.").to_string());
    }

    let backup = dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zen-rust-sync.json");
    std::fs::write(&backup, &payload_json).map_err(|e| e.to_string())?;
    Ok(("local".into(), format!("Saved portable sync snapshot to {}", backup.display())))
}

pub fn cloud_sync_restore(cfg: &SyncSettings) -> Result<PersistedData, String> {
    if cfg.provider == "github" {
        if cfg.token.trim().is_empty() || cfg.remote_file_id.trim().is_empty() {
            return Err("Need both GitHub Token and Gist ID to restore.".into());
        }
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());
        let url = format!("https://api.github.com/gists/{}", cfg.remote_file_id.trim());
        let out = Command::new("curl").args(["-sS", &url, "-H", &auth]).output().map_err(|e| e.to_string())?;
        let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "Failed to parse GitHub response.".to_string())?;
        let content = parsed["files"]["zen-rust-sync.json"]["content"]
            .as_str()
            .ok_or("No zen-rust-sync.json found in this Gist.")?;
        return serde_json::from_str::<PersistedData>(content).map_err(|e| format!("Invalid sync data: {e}"));
    }

    if cfg.provider == "gdrive" {
        if cfg.token.trim().is_empty() || cfg.remote_file_id.trim().is_empty() {
            return Err("Need both Google Drive Token and File ID to restore.".into());
        }
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());
        let url = format!("https://www.googleapis.com/drive/v3/files/{}?alt=media", cfg.remote_file_id.trim());
        let out = Command::new("curl").args(["-sS", &url, "-H", &auth]).output().map_err(|e| e.to_string())?;
        return serde_json::from_slice::<PersistedData>(&out.stdout).map_err(|e| format!("Invalid Google Drive sync file: {e}"));
    }

    let backup = dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zen-rust-sync.json");
    let raw = std::fs::read_to_string(&backup).map_err(|_| "No ~/Downloads/zen-rust-sync.json found.".to_string())?;
    serde_json::from_str::<PersistedData>(&raw).map_err(|e| format!("Invalid sync file: {e}"))
}
