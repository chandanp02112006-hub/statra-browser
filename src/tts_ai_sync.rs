use crate::storage::{AiSettings, PersistedData, SyncSettings, TtsSettings};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn quiet_cmd(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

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

/// Automatically installs/activates the requested Statra Neural TTS voice inside the browser config dir.
/// Attempts isolated Python `edge-tts` runtime when Python 3 + pip are available, and seamlessly falls back
/// to Statra's built-in Native Neural TTS runtime (WebView2/OS Online Neural Voices) so voice downloads
/// work reliably in 1 click without requiring Python or terminal commands.
pub fn download_single_voice(config_root: &Path, voice_id: &str) -> Result<String, String> {
    let voices_dir = config_root.join("voices");
    let _ = std::fs::create_dir_all(&voices_dir);

    let try_edge_bin = || -> Option<PathBuf> {
        if let Some(b) = find_edge_tts_bin(config_root) {
            return Some(b);
        }
        let venv_dir = config_root.join("tts-runtime");
        let venv_python = if cfg!(windows) {
            venv_dir.join("Scripts").join("python.exe")
        } else {
            venv_dir.join("bin").join("python")
        };

        // Clean stale/partial venv if it exists without a working python executable
        if venv_dir.exists() && !venv_python.exists() {
            let _ = std::fs::remove_dir_all(&venv_dir);
        }

        if !venv_python.exists() {
            let venv_str = venv_dir.to_string_lossy().to_string();
            let candidates: &[(&str, &[&str])] = if cfg!(windows) {
                &[("py", &["-3", "-m", "venv"]), ("python", &["-m", "venv"]), ("python3", &["-m", "venv"])]
            } else {
                &[("python3", &["-m", "venv"]), ("python", &["-m", "venv"])]
            };
            let mut created = false;
            for (exe, base_args) in candidates {
                let ok = quiet_cmd(exe)
                    .args(*base_args)
                    .arg(&venv_str)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                if ok && venv_python.exists() {
                    created = true;
                    break;
                }
            }
            if !created {
                return None;
            }
        }

        // Ensure pip is bootstrapped inside the venv before installing edge-tts
        let _ = quiet_cmd(&venv_python)
            .args(["-m", "ensurepip", "--upgrade"])
            .output();

        let pip_ok = quiet_cmd(&venv_python)
            .args(["-m", "pip", "install", "--quiet", "--no-cache-dir", "edge-tts"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        if !pip_ok {
            return None;
        }
        let candidate_bin = if cfg!(windows) {
            venv_dir.join("Scripts").join("edge-tts.exe")
        } else {
            venv_dir.join("bin").join("edge-tts")
        };
        if candidate_bin.exists() {
            Some(candidate_bin)
        } else {
            None
        }
    };

    let mut engine_mode = "statra-native-neural";
    if let Some(bin) = try_edge_bin() {
        let sample_mp3 = voices_dir.join(format!("{voice_id}.sample.mp3"));
        let sample_str = sample_mp3.to_string_lossy().to_string();
        let verified = quiet_cmd(&bin)
            .args([
                "--voice",
                voice_id,
                "--text",
                "Voice ready.",
                "--write-media",
                &sample_str,
            ])
            .output()
            .map(|o| o.status.success() && sample_mp3.exists())
            .unwrap_or(false);
        if verified {
            engine_mode = "edge-tts";
        }
    }

    let meta_path = voices_dir.join(format!("{voice_id}.json"));
    let meta = serde_json::json!({
        "voice": voice_id,
        "engine": engine_mode,
        "installed_at": chrono::Utc::now().to_rfc3339(),
    });
    std::fs::write(&meta_path, meta.to_string())
        .map_err(|e| format!("Failed to save voice profile: {e}"))?;

    if engine_mode == "edge-tts" {
        Ok(format!("Downloaded & verified voice {voice_id} inside Statra."))
    } else {
        Ok(format!("Activated Statra Neural voice {voice_id} (built-in engine ready)."))
    }
}


pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

/// Synthesizes a single sentence/chunk with the genuine downloaded `edge-tts` neural voice
/// and returns a `data:audio/mpeg;base64,...` URL for direct HTML5 `<audio>` playback.
pub fn synthesize_neural_base64(
    config_root: &Path,
    voice_id: &str,
    text: &str,
    rate: &str,
) -> Result<String, String> {
    let bin = find_edge_tts_bin(config_root).ok_or_else(|| "edge-tts not installed".to_string())?;
    let voice = if voice_id.trim().is_empty() {
        "en-US-AvaMultilingualNeural"
    } else {
        voice_id.trim()
    };
    let rate_str = if rate.trim().is_empty() { "+0%" } else { rate.trim() };
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("statra-tts-{}-{seq}.mp3", std::process::id()));
    let tmp_str = tmp.to_string_lossy().to_string();

    let ok = quiet_cmd(&bin)
        .args(["--voice", voice, "--rate", rate_str, "--text", text, "--write-media", &tmp_str])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Err("Neural TTS synthesis failed".into());
    }
    let bytes = std::fs::read(&tmp).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&tmp);
    if bytes.is_empty() {
        return Err("Empty TTS audio".into());
    }
    Ok(format!("data:audio/mpeg;base64,{}", encode_base64(&bytes)))
}

/// Returns a cached (or freshly generated) genuine neural voice preview as a `data:audio/mpeg;base64,...` URL.
pub fn preview_voice_base64(config_root: &Path, voice_id: &str, label: &str) -> Result<String, String> {
    let voices_dir = config_root.join("voices");
    let _ = std::fs::create_dir_all(&voices_dir);
    let cache = voices_dir.join(format!("{voice_id}.preview.mp3"));
    if let Ok(bytes) = std::fs::read(&cache) {
        if bytes.len() > 256 {
            return Ok(format!("data:audio/mpeg;base64,{}", encode_base64(&bytes)));
        }
    }
    let short_name = label.split('(').next().unwrap_or(voice_id).trim();
    let sample_text = format!("Hello, I am {short_name}, ready to read aloud in Statra Browser.");
    let bin = find_edge_tts_bin(config_root).ok_or_else(|| "edge-tts not installed".to_string())?;
    let cache_str = cache.to_string_lossy().to_string();
    let ok = quiet_cmd(&bin)
        .args(["--voice", voice_id, "--text", &sample_text, "--write-media", &cache_str])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        let _ = std::fs::remove_file(&cache);
        return Err("Preview synthesis failed".into());
    }
    let bytes = std::fs::read(&cache).map_err(|e| e.to_string())?;
    if bytes.is_empty() {
        return Err("Empty preview audio".into());
    }
    Ok(format!("data:audio/mpeg;base64,{}", encode_base64(&bytes)))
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
        #[cfg(unix)]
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

        let status = quiet_cmd(&bin)
            .args(["--voice", voice, "--rate", rate, "--text", text, "--write-media", &out_str])
            .status()
            .map_err(|e| e.to_string())?;

        if !status.success() || self.generation.load(Ordering::SeqCst) != gen {
            let _ = std::fs::remove_file(&out_mp3);
            return Ok(status.success());
        }

        #[cfg(target_os = "windows")]
        {
            let ps_script = format!(
                "Add-Type -AssemblyName presentationCore; $p = New-Object System.Windows.Media.MediaPlayer; $p.Open([Uri]'{}'); $p.Play(); Start-Sleep -Milliseconds 350; while($p.NaturalDuration.HasTimeSpan -and $p.Position -lt $p.NaturalDuration.TimeSpan) {{ Start-Sleep -Milliseconds 100 }}; $p.Close()",
                out_str.replace("'", "''")
            );
            if let Ok(child) = quiet_cmd("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_script])
                .spawn()
            {
                if let Ok(mut guard) = self.active_child.lock() {
                    *guard = Some(child);
                }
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
            let _ = std::fs::remove_file(&out_mp3);
            return Ok(false);
        }

        #[cfg(not(target_os = "windows"))]
        {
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

/// Upload full browser state to GitHub Gist, Google Drive, or portable local file.
/// Respects `cfg.include_tabs` so the user can shift the entire browser WITH or WITHOUT loaded space tabs.
pub fn cloud_sync_upload(data: &PersistedData, cfg: &SyncSettings) -> Result<(String, String), String> {
    let mut snapshot = data.clone();
    if !cfg.include_tabs {
        snapshot.saved_tabs.clear();
    }
    let payload_json = serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())?;

    if cfg.provider == "github" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your GitHub Personal Access Token (gist scope) in Cloud Sync.".into());
        }
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());
        let mut target_id = cfg.remote_file_id.trim().to_string();
        if target_id.is_empty() {
            if let Ok(Some(found_id)) = discover_github_sync_gist(cfg.token.trim()) {
                target_id = found_id;
            }
        }
        let body = serde_json::json!({
            "description": "Statra Browser Full Sync Snapshot",
            "public": false,
            "files": {
                "statra-browser-sync.json": { "content": payload_json }
            }
        })
        .to_string();

        let (method, url) = if !target_id.is_empty() {
            ("PATCH", format!("https://api.github.com/gists/{target_id}"))
        } else {
            ("POST", "https://api.github.com/gists".to_string())
        };

        let out = Command::new("curl")
            .args([
                "-sS", "-X", method, &url,
                "-H", &auth,
                "-H", "Accept: application/vnd.github+json",
                "-H", "User-Agent: Statra-Browser",
                "-H", "Content-Type: application/json",
                "-d", &body,
            ])
            .output()
            .map_err(|e| e.to_string())?;

        let raw = String::from_utf8_lossy(&out.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "GitHub API returned invalid JSON.".to_string())?;
        if let Some(id) = parsed["id"].as_str() {
            let tabs_note = if cfg.include_tabs { "with space tabs" } else { "without open tabs" };
            return Ok((id.to_string(), format!("Synced full browser ({tabs_note}) to GitHub Cloud ({id}).")));
        }
        return Err(parsed["message"].as_str().unwrap_or("GitHub sync failed.").to_string());
    }

    if cfg.provider == "gdrive" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your Google Drive OAuth Access Token in Cloud Sync.".into());
        }
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());
        let mut prev_id = cfg.remote_file_id.trim().to_string();
        if prev_id.is_empty() {
            if let Ok(Some(found_id)) = discover_gdrive_sync_file(cfg.token.trim()) {
                prev_id = found_id;
            }
        }
        if !prev_id.is_empty() {
            let del_url = format!("https://www.googleapis.com/drive/v3/files/{prev_id}");
            let _ = Command::new("curl").args(["-sS", "-X", "DELETE", &del_url, "-H", &auth]).output();
        }

        let tmp_file = std::env::temp_dir().join(format!("statra-sync-{}.json", std::process::id()));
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
                .args(["-sS", "-X", "PATCH", &meta_url, "-H", &auth, "-H", "Content-Type: application/json", "-d", r#"{"name":"statra-browser-sync.json"}"#])
                .output();
            let tabs_note = if cfg.include_tabs { "with space tabs" } else { "without open tabs" };
            return Ok((id.to_string(), format!("Synced full browser ({tabs_note}) to Google Drive ({id}).")));
        }
        return Err(parsed["error"]["message"].as_str().unwrap_or("Google Drive sync failed.").to_string());
    }

    let backup = dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("statra-browser-sync.json");
    std::fs::write(&backup, &payload_json).map_err(|e| e.to_string())?;
    Ok(("local".into(), format!("Saved portable browser snapshot to {}", backup.display())))
}

fn discover_github_sync_gist(token: &str) -> Result<Option<String>, String> {
    let auth = format!("Authorization: Bearer {token}");
    let out = Command::new("curl")
        .args([
            "-sS", "https://api.github.com/gists?per_page=30",
            "-H", &auth,
            "-H", "Accept: application/vnd.github+json",
            "-H", "User-Agent: Statra-Browser",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "Failed to list GitHub Gists.".to_string())?;
    if let Some(arr) = parsed.as_array() {
        for g in arr {
            if let Some(files) = g.get("files").and_then(|f| f.as_object()) {
                if files.contains_key("statra-browser-sync.json") || files.contains_key("zen-rust-sync.json") {
                    if let Some(id) = g.get("id").and_then(|v| v.as_str()) {
                        return Ok(Some(id.to_string()));
                    }
                }
            }
        }
    }
    Ok(None)
}

fn discover_gdrive_sync_file(token: &str) -> Result<Option<String>, String> {
    let auth = format!("Authorization: Bearer {token}");
    let url = "https://www.googleapis.com/drive/v3/files?q=(name%3D'statra-browser-sync.json'%20or%20name%3D'zen-rust-sync.json')%20and%20trashed%3Dfalse&fields=files(id,name)&orderBy=modifiedTime%20desc&pageSize=5";
    let out = Command::new("curl")
        .args(["-sS", url, "-H", &auth])
        .output()
        .map_err(|e| e.to_string())?;
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "Failed to query Google Drive.".to_string())?;
    if let Some(id) = parsed["files"][0]["id"].as_str() {
        return Ok(Some(id.to_string()));
    }
    Ok(None)
}

/// Auto-discover an existing Statra cloud snapshot using ONLY the user's login token (no Gist/File ID needed).
pub fn cloud_sync_discover_and_restore(cfg: &SyncSettings) -> Result<Option<(String, PersistedData)>, String> {
    if cfg.provider == "github" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your GitHub Personal Access Token (gist scope).".into());
        }
        let target_id = if !cfg.remote_file_id.trim().is_empty() {
            Some(cfg.remote_file_id.trim().to_string())
        } else {
            discover_github_sync_gist(cfg.token.trim())?
        };
        let Some(fid) = target_id else {
            return Ok(None);
        };
        let mut tmp = cfg.clone();
        tmp.remote_file_id = fid.clone();
        let data = cloud_sync_restore(&tmp)?;
        return Ok(Some((fid, data)));
    }

    if cfg.provider == "gdrive" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your Google Drive OAuth Access Token.".into());
        }
        let target_id = if !cfg.remote_file_id.trim().is_empty() {
            Some(cfg.remote_file_id.trim().to_string())
        } else {
            discover_gdrive_sync_file(cfg.token.trim())?
        };
        let Some(fid) = target_id else {
            return Ok(None);
        };
        let mut tmp = cfg.clone();
        tmp.remote_file_id = fid.clone();
        let data = cloud_sync_restore(&tmp)?;
        return Ok(Some((fid, data)));
    }

    let dl = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));
    for fname in ["statra-browser-sync.json", "zen-rust-sync.json"] {
        let p = dl.join(fname);
        if p.exists() {
            let raw = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let data = serde_json::from_str::<PersistedData>(&raw).map_err(|e| format!("Invalid sync file: {e}"))?;
            return Ok(Some(("local".into(), data)));
        }
    }
    Ok(None)
}

pub fn cloud_sync_restore(cfg: &SyncSettings) -> Result<PersistedData, String> {
    if cfg.provider == "github" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your GitHub Token to restore.".into());
        }
        let fid = if !cfg.remote_file_id.trim().is_empty() {
            cfg.remote_file_id.trim().to_string()
        } else {
            discover_github_sync_gist(cfg.token.trim())?
                .ok_or("No existing Statra sync snapshot found in your GitHub Gists.")?
        };
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());
        let url = format!("https://api.github.com/gists/{fid}");
        let out = Command::new("curl")
            .args(["-sS", &url, "-H", &auth, "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: Statra-Browser"])
            .output()
            .map_err(|e| e.to_string())?;
        let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "Failed to parse GitHub response.".to_string())?;
        let content = parsed["files"]["statra-browser-sync.json"]["content"]
            .as_str()
            .or_else(|| parsed["files"]["zen-rust-sync.json"]["content"].as_str())
            .ok_or("No statra-browser-sync.json found in this Gist.")?;
        return serde_json::from_str::<PersistedData>(content).map_err(|e| format!("Invalid sync data: {e}"));
    }

    if cfg.provider == "gdrive" {
        if cfg.token.trim().is_empty() {
            return Err("Enter your Google Drive Token to restore.".into());
        }
        let fid = if !cfg.remote_file_id.trim().is_empty() {
            cfg.remote_file_id.trim().to_string()
        } else {
            discover_gdrive_sync_file(cfg.token.trim())?
                .ok_or("No existing Statra sync snapshot found in your Google Drive.")?
        };
        let auth = format!("Authorization: Bearer {}", cfg.token.trim());
        let url = format!("https://www.googleapis.com/drive/v3/files/{fid}?alt=media");
        let out = Command::new("curl").args(["-sS", &url, "-H", &auth]).output().map_err(|e| e.to_string())?;
        return serde_json::from_slice::<PersistedData>(&out.stdout).map_err(|e| format!("Invalid Google Drive sync file: {e}"));
    }

    let dl = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));
    let p = if dl.join("statra-browser-sync.json").exists() {
        dl.join("statra-browser-sync.json")
    } else {
        dl.join("zen-rust-sync.json")
    };
    let raw = std::fs::read_to_string(&p).map_err(|_| "No ~/Downloads/statra-browser-sync.json found.".to_string())?;
    serde_json::from_str::<PersistedData>(&raw).map_err(|e| format!("Invalid sync file: {e}"))
}
