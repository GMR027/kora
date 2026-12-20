//! Puntos de control por capítulo de una generación.
//!
//! Cada capítulo sintetizado deja un WAV y un JSON con su huella. Si la
//! generación falla, se cancela o la app se cierra, el reintento reutiliza los
//! capítulos cuya huella coincide y solo narra los que faltan.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::audio;
use super::karaoke::KaraokeLine;
use super::scope::SourceSection;
use crate::error::Result;
use crate::storage::hash::sha256_bytes;

/// Se incrementa cuando cambia la síntesis y el audio guardado deja de valer.
const CHECKPOINT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterCheckpoint {
    pub key: String,
    pub duration_ms: i64,
    pub characters: Vec<String>,
    pub karaoke: Vec<KaraokeLine>,
}

pub fn workspace(root: &Path, audiobook_id: &str) -> PathBuf {
    root.join("tmp").join(format!("audiobook-{audiobook_id}"))
}

/// Huella de un capítulo: texto, posición, voz, narración y reparto.
pub fn key(settings: &str, section: &SourceSection) -> String {
    let source = serde_json::json!([
        CHECKPOINT_VERSION,
        settings,
        section.section,
        section.offset_start,
        section.offset_end,
        section.text,
    ]);
    sha256_bytes(source.to_string().as_bytes())
}

/// Guarda el audio y después su huella, ambos con renombrado atómico: un corte
/// a mitad de escritura nunca deja un capítulo truncado que parezca válido.
pub fn save(wav: &Path, samples: &[i16], checkpoint: &ChapterCheckpoint) -> Result<()> {
    let meta = wav.with_extension("json");
    let _ = std::fs::remove_file(&meta);
    let partial = wav.with_extension("wav.part");
    audio::write_wav(&partial, samples)?;
    std::fs::rename(&partial, wav)?;
    let partial = wav.with_extension("json.part");
    std::fs::write(&partial, serde_json::to_vec(checkpoint)?)?;
    std::fs::rename(&partial, &meta)?;
    Ok(())
}

pub fn load(wav: &Path, key: &str) -> Option<ChapterCheckpoint> {
    let bytes = std::fs::read(wav.with_extension("json")).ok()?;
    let checkpoint: ChapterCheckpoint = serde_json::from_slice(&bytes).ok()?;
    if checkpoint.key != key {
        return None;
    }
    let reader = hound::WavReader::open(wav).ok()?;
    (audio::duration_ms(reader.duration() as usize) == checkpoint.duration_ms).then_some(checkpoint)
}

/// Capítulos ya narrados que conserva una generación interrumpida.
pub fn saved_chapters(workspace: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(workspace) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            let path = entry.path();
            path.extension()
                .is_some_and(|extension| extension == "json")
                && path.with_extension("wav").is_file()
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(text: &str) -> SourceSection {
        SourceSection {
            section: 2,
            title: "Dos".into(),
            text: text.into(),
            offset_start: 0,
            offset_end: text.len(),
        }
    }

    #[test]
    fn reuses_only_matching_and_complete_chapters() {
        let workspace = tempfile::tempdir().expect("tmp");
        let wav = workspace.path().join("chapter-0000.wav");
        let samples = vec![12i16; audio::OUTPUT_RATE as usize];
        let current = key("voz-a", &section("Hola mundo."));
        assert!(load(&wav, &current).is_none());

        let saved = ChapterCheckpoint {
            key: current.clone(),
            duration_ms: audio::duration_ms(samples.len()),
            characters: vec!["Elena".into()],
            karaoke: Vec::new(),
        };
        save(&wav, &samples, &saved).expect("guardar");
        assert_eq!(saved_chapters(workspace.path()), 1);
        let loaded = load(&wav, &current).expect("reutilizar");
        assert_eq!(loaded.characters, vec!["Elena".to_string()]);
        assert_eq!(loaded.duration_ms, 1000);

        // Otra voz u otro texto obligan a narrar de nuevo.
        assert!(load(&wav, &key("voz-b", &section("Hola mundo."))).is_none());
        assert!(load(&wav, &key("voz-a", &section("Adiós mundo."))).is_none());

        // Un WAV que no dura lo anotado no se reutiliza.
        audio::write_wav(&wav, &samples[..100]).expect("truncar");
        assert!(load(&wav, &current).is_none());
    }
}
