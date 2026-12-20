use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use bevy::prelude::*;
use chess_core::{Color, MoveAnalysis, MoveQuality};
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalyzerKind {
    Auto,
    InternalRust,
    Ollama(String),
    LmStudio(String),
}

impl AnalyzerKind {
    pub fn label(&self) -> String {
        match self {
            AnalyzerKind::Auto => "Automático (Mejor disponible)".to_string(),
            AnalyzerKind::InternalRust => "Motor Interno Rust (Sin IA)".to_string(),
            AnalyzerKind::Ollama(m) => format!("Ollama: {m}"),
            AnalyzerKind::LmStudio(m) => format!("LM Studio: {m}"),
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct LocalAiRegistry {
    pub selected: AnalyzerKind,
    pub ollama_exe: Option<PathBuf>,
    pub ollama_running: bool,
    pub ollama_models: Vec<(String, u64)>,
    pub lmstudio_running: bool,
    pub lmstudio_models: Vec<String>,
    pub scanning: bool,
}

impl Default for LocalAiRegistry {
    fn default() -> Self {
        Self {
            selected: AnalyzerKind::Auto,
            ollama_exe: find_ollama_exe(),
            ollama_running: false,
            ollama_models: Vec::new(),
            lmstudio_running: false,
            lmstudio_models: Vec::new(),
            scanning: false,
        }
    }
}

impl LocalAiRegistry {
    /// Resuelve qué analizador se usará realmente según disponibilidad actual.
    pub fn resolve_active(&self) -> AnalyzerKind {
        match &self.selected {
            AnalyzerKind::InternalRust => AnalyzerKind::InternalRust,
            AnalyzerKind::Ollama(name) => {
                if self.ollama_running && self.ollama_models.iter().any(|(m, _)| m == name) {
                    AnalyzerKind::Ollama(name.clone())
                } else {
                    AnalyzerKind::InternalRust
                }
            }
            AnalyzerKind::LmStudio(name) => {
                if self.lmstudio_running && self.lmstudio_models.iter().any(|m| m == name) {
                    AnalyzerKind::LmStudio(name.clone())
                } else {
                    AnalyzerKind::InternalRust
                }
            }
            AnalyzerKind::Auto => {
                if self.ollama_running {
                    if let Some((best, _)) = self.ollama_models.first() {
                        return AnalyzerKind::Ollama(best.clone());
                    }
                }
                if self.lmstudio_running {
                    if let Some(first) = self.lmstudio_models.first() {
                        return AnalyzerKind::LmStudio(first.clone());
                    }
                }
                AnalyzerKind::InternalRust
            }
        }
    }

    pub fn choices(&self) -> Vec<AnalyzerKind> {
        let mut out = vec![AnalyzerKind::Auto, AnalyzerKind::InternalRust];
        for (m, _) in &self.ollama_models {
            out.push(AnalyzerKind::Ollama(m.clone()));
        }
        for m in &self.lmstudio_models {
            out.push(AnalyzerKind::LmStudio(m.clone()));
        }
        out
    }

    pub fn cycle_choice(&mut self, delta: isize) {
        let opts = self.choices();
        if opts.is_empty() {
            return;
        }
        let cur = opts.iter().position(|k| k == &self.selected).unwrap_or(0);
        let next = (cur as isize + delta).rem_euclid(opts.len() as isize) as usize;
        self.selected = opts[next].clone();
    }

    pub fn status_summary(&self) -> String {
        let active = self.resolve_active();
        if self.ollama_running && !self.ollama_models.is_empty() {
            format!(
                "Ollama activo ({} modelos)  •  En uso: {}",
                self.ollama_models.len(),
                active.label()
            )
        } else if self.lmstudio_running && !self.lmstudio_models.is_empty() {
            format!(
                "LM Studio activo ({} modelos)  •  En uso: {}",
                self.lmstudio_models.len(),
                active.label()
            )
        } else if self.ollama_exe.is_some() {
            format!(
                "Ollama detectado (servicio apagado)  •  En uso: {}",
                active.label()
            )
        } else {
            format!("Sin IA externa activa  •  En uso: {}", active.label())
        }
    }
}

pub fn find_ollama_exe() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from(r"D:\Ollama\ollama.exe")];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join(r"Programs\Ollama\ollama.exe"));
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        candidates.push(PathBuf::from(pf).join(r"Ollama\ollama.exe"));
    }
    for c in candidates {
        if c.exists() {
            return Some(c);
        }
    }
    None
}

pub fn detect_local_ai_snapshot() -> LocalAiRegistry {
    let mut reg = LocalAiRegistry::default();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(650)))
        .build()
        .into();

    // 1. Probar Ollama en localhost:11434
    if let Ok(mut resp) = agent.get("http://127.0.0.1:11434/api/tags").call() {
        if let Ok(body) = resp.body_mut().read_to_string() {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                reg.ollama_running = true;
                if let Some(arr) = val.get("models").and_then(|v| v.as_array()) {
                    for item in arr {
                        let name = item
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        if name.is_empty() || name.to_lowercase().contains("embed") {
                            continue;
                        }
                        let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                        reg.ollama_models.push((name, size));
                    }
                    // Ordenar por tamaño descendente (mejor modelo primero)
                    reg.ollama_models.sort_by(|a, b| b.1.cmp(&a.1));
                }
            }
        }
    }

    // 2. Probar LM Studio en localhost:1234
    if let Ok(mut resp) = agent.get("http://127.0.0.1:1234/v1/models").call() {
        if let Ok(body) = resp.body_mut().read_to_string() {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                reg.lmstudio_running = true;
                if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                            if !id.to_lowercase().contains("embed") {
                                reg.lmstudio_models.push(id.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    reg
}

pub fn spawn_ollama_serve(exe: &PathBuf) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new(exe)
            .arg("serve")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new(exe).arg("serve").spawn().is_ok()
    }
}

/// Pide a la IA local elegida redactar una explicación breve y pedagógica en español
/// basada exclusivamente en los hechos verificados por el motor Rust.
pub fn explain_move_with_local_ai(
    kind: &AnalyzerKind,
    fact: &MoveAnalysis,
) -> Result<(String, String), String> {
    let prompt = build_grounded_prompt(fact);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(22)))
        .build()
        .into();

    match kind {
        AnalyzerKind::Ollama(model) => {
            let payload = json!({
                "model": model,
                "stream": false,
                "options": {
                    "temperature": 0.25,
                    "num_predict": 140
                },
                "messages": [
                    {
                        "role": "system",
                        "content": "Eres un entrenador de ajedrez claro y conciso. Responde siempre en español en 2 o 3 oraciones como máximo. NO inventes jugadas ni variantes que no estén en los hechos entregados."
                    },
                    {
                        "role": "user",
                        "content": prompt
                    }
                ]
            });
            let mut resp = agent
                .post("http://127.0.0.1:11434/api/chat")
                .send_json(&payload)
                .map_err(|e| format!("Error Ollama: {e}"))?;
            let text = resp
                .body_mut()
                .read_to_string()
                .map_err(|e| format!("Lectura Ollama: {e}"))?;
            let val: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| format!("JSON Ollama: {e}"))?;
            let content = val
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Respuesta vacía de Ollama".to_string())?;
            Ok((content, format!("Ollama ({model})")))
        }
        AnalyzerKind::LmStudio(model) => {
            let payload = json!({
                "model": model,
                "temperature": 0.25,
                "max_tokens": 140,
                "messages": [
                    {
                        "role": "system",
                        "content": "Eres un entrenador de ajedrez claro y conciso. Responde siempre en español en 2 o 3 oraciones como máximo. NO inventes jugadas que no estén en los hechos entregados."
                    },
                    {
                        "role": "user",
                        "content": prompt
                    }
                ]
            });
            let mut resp = agent
                .post("http://127.0.0.1:1234/v1/chat/completions")
                .send_json(&payload)
                .map_err(|e| format!("Error LM Studio: {e}"))?;
            let text = resp
                .body_mut()
                .read_to_string()
                .map_err(|e| format!("Lectura LM Studio: {e}"))?;
            let val: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| format!("JSON LM Studio: {e}"))?;
            let content = val
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("message"))
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Respuesta vacía de LM Studio".to_string())?;
            Ok((content, format!("LM Studio ({model})")))
        }
        AnalyzerKind::Auto | AnalyzerKind::InternalRust => {
            Ok((fact.explanation.clone(), "Motor Interno Rust".to_string()))
        }
    }
}

fn build_grounded_prompt(fact: &MoveAnalysis) -> String {
    let side = match fact.mover {
        Color::White => "Blancas",
        Color::Black => "Negras",
    };
    let eval_before = (fact.eval_best_cp as f32) / 100.0;
    let eval_after = (fact.eval_after_cp as f32) / 100.0;
    let facts_joined = fact.facts.join(" ");

    if fact.quality == MoveQuality::Excelente {
        format!(
            "Jugada #{move_num} de {side}: {san}.\n\
             Calidad verificada por el motor: EXCELENTE.\n\
             Valoración: {eval_after:+.2} peones.\n\
             Hechos del tablero: {facts_joined}\n\
             Instrucción: Explica brevemente por qué {san} fue una jugada excelente. NO menciones ni sugieras jugadas alternativas.",
            move_num = fact.move_number,
            san = fact.played_san,
        )
    } else {
        let best = fact.best_move_san.as_deref().unwrap_or("-");
        format!(
            "Jugada #{move_num} de {side}: {san}.\n\
             Calidad verificada por el motor: {quality} (pérdida de {loss:.2} peones; evaluación pasó de {eval_before:+.2} a {eval_after:+.2}).\n\
             Mejor alternativa calculada: {best}.\n\
             Hechos del tablero: {facts_joined}\n\
             Instrucción: Explica brevemente por qué {san} tuvo esa calificación y por qué {best} habría sido mejor.",
            move_num = fact.move_number,
            san = fact.played_san,
            quality = fact.quality.label(),
            loss = (fact.cp_loss as f32) / 100.0,
        )
    }
}
