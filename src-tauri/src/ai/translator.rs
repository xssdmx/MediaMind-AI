#![cfg(feature = "ai")]

//! Offline Chinese → English query translation using a quantized Opus-MT
//! (Marian) ONNX model.
//!
//! The bundled CLIP text tower is English-only, so Chinese queries have to be
//! translated before encoding. This runs entirely on-device: ~113 MB of model
//! files downloaded once from the model manifest.

use crate::error::MediaMindError;
use ndarray::{Array2, ArrayD};
use once_cell::sync::Lazy;
use ort::session::Session;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};

pub const ENCODER_FILE: &str = "opus_mt_zh_en_encoder.onnx";
pub const DECODER_FILE: &str = "opus_mt_zh_en_decoder.onnx";
pub const TOKENIZER_FILE: &str = "opus_mt_zh_en_tokenizer.json";
pub const CONFIG_FILE: &str = "opus_mt_zh_en_config.json";

static ENCODER: Lazy<Mutex<Option<(PathBuf, Session)>>> = Lazy::new(|| Mutex::new(None));
static DECODER: Lazy<Mutex<Option<(PathBuf, Session)>>> = Lazy::new(|| Mutex::new(None));

const MAX_NEW_TOKENS: usize = 24;

pub struct Translator {
    dir: PathBuf,
}

#[derive(serde::Deserialize, Default)]
struct MarianConfig {
    decoder_start_token_id: Option<i64>,
    eos_token_id: Option<i64>,
}

impl Translator {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn is_available(&self) -> bool {
        self.dir.join(ENCODER_FILE).is_file()
            && self.dir.join(DECODER_FILE).is_file()
            && self.dir.join(TOKENIZER_FILE).is_file()
    }

    /// Translate `text` to English. Returns an empty string when the model
    /// produced nothing usable.
    pub fn translate(&self, text: &str) -> Result<String, MediaMindError> {
        let tokenizer = load_tokenizer(&self.dir)?;
        let encoding = tokenizer
            .encode(text, true)
            .map_err(|e| MediaMindError::Inference(format!("Translate tokenize error: {e}")))?;
        let ids: Vec<i64> = encoding.get_ids().iter().map(|&v| v as i64).collect();
        if ids.is_empty() {
            return Ok(String::new());
        }
        let mask = vec![1i64; ids.len()];
        let seq = ids.len();

        let config = load_config(&self.dir);

        // Encoder: input_ids + attention_mask -> last_hidden_state [1, seq, d]
        let encoder_path = self.dir.join(ENCODER_FILE);
        load_session(&ENCODER, &encoder_path)?;
        let hidden: ArrayD<f32> = {
            let mut guard = ENCODER.lock();
            let (_, session) = guard
                .as_mut()
                .ok_or_else(|| MediaMindError::Inference("Translate encoder not loaded".into()))?;
            let ids_tensor = ort::value::Tensor::from_array(
                Array2::from_shape_vec((1usize, seq), ids.clone())
                    .map_err(|e| MediaMindError::Inference(format!("ids shape: {e}")))?,
            )
            .map_err(|e| MediaMindError::Inference(format!("ids tensor: {e}")))?;
            let mask_tensor = ort::value::Tensor::from_array(
                Array2::from_shape_vec((1usize, seq), mask.clone())
                    .map_err(|e| MediaMindError::Inference(format!("mask shape: {e}")))?,
            )
            .map_err(|e| MediaMindError::Inference(format!("mask tensor: {e}")))?;
            let outputs = session
                .run(ort::inputs!["input_ids" => ids_tensor, "attention_mask" => mask_tensor])
                .map_err(|e| MediaMindError::Inference(format!("Translate encode failed: {e}")))?;
            outputs
                .get("last_hidden_state")
                .ok_or_else(|| {
                    MediaMindError::Inference("Encoder has no last_hidden_state".into())
                })?
                .try_extract_array::<f32>()
                .map_err(|e| MediaMindError::Inference(format!("Encoder output: {e}")))?
                .to_owned()
        };

        let decoder_path = self.dir.join(DECODER_FILE);
        load_session(&DECODER, &decoder_path)?;
        let eos = config.eos_token_id.unwrap_or(0);
        let bad = config.decoder_start_token_id.unwrap_or(65000);
        let mut tokens = vec![bad];

        let mut guard = DECODER.lock();
        let (_, decoder) = guard
            .as_mut()
            .ok_or_else(|| MediaMindError::Inference("Translate decoder not loaded".into()))?;

        for _ in 0..MAX_NEW_TOKENS {
            let len = tokens.len();
            let ids_tensor = ort::value::Tensor::from_array(
                Array2::from_shape_vec((1usize, len), tokens.clone())
                    .map_err(|e| MediaMindError::Inference(format!("decoder ids shape: {e}")))?,
            )
            .map_err(|e| MediaMindError::Inference(format!("decoder ids tensor: {e}")))?;
            let mask_tensor = ort::value::Tensor::from_array(
                Array2::from_shape_vec((1usize, seq), mask.clone())
                    .map_err(|e| MediaMindError::Inference(format!("decoder mask shape: {e}")))?,
            )
            .map_err(|e| MediaMindError::Inference(format!("decoder mask tensor: {e}")))?;
            let hidden_tensor = ort::value::Tensor::from_array(hidden.clone())
                .map_err(|e| MediaMindError::Inference(format!("decoder hidden tensor: {e}")))?;

            let outputs = decoder
                .run(ort::inputs![
                    "input_ids" => ids_tensor,
                    "encoder_attention_mask" => mask_tensor,
                    "encoder_hidden_states" => hidden_tensor
                ])
                .map_err(|e| MediaMindError::Inference(format!("Translate decode failed: {e}")))?;

            let logits = outputs
                .get("logits")
                .ok_or_else(|| MediaMindError::Inference("Decoder has no logits".into()))?
                .try_extract_array::<f32>()
                .map_err(|e| MediaMindError::Inference(format!("Decoder output: {e}")))?;

            let shape = logits.shape();
            if shape.len() != 3 {
                return Err(MediaMindError::Inference(
                    "Unexpected decoder logits shape".into(),
                ));
            }
            let (last_pos, vocab) = (shape[1] - 1, shape[2]);
            let mut best_id = eos;
            let mut best_score = f32::NEG_INFINITY;
            for token in 0..vocab {
                if token as i64 == bad {
                    continue;
                }
                let score = logits[[0, last_pos, token]];
                if score > best_score {
                    best_score = score;
                    best_id = token as i64;
                }
            }
            if best_id == eos {
                break;
            }
            tokens.push(best_id);
        }

        let generated: Vec<u32> = tokens
            .into_iter()
            .skip(1)
            .filter(|t| *t >= 0)
            .map(|t| t as u32)
            .collect();
        Ok(tokenizer
            .decode(&generated, true)
            .map_err(|e| MediaMindError::Inference(format!("Translate decode text: {e}")))?
            .trim()
            .to_string())
    }
}

fn load_config(dir: &Path) -> MarianConfig {
    std::fs::read_to_string(dir.join(CONFIG_FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn load_session(
    cache: &Mutex<Option<(PathBuf, Session)>>,
    path: &Path,
) -> Result<(), MediaMindError> {
    let mut guard = cache.lock();
    let needs_load = match guard.as_ref() {
        Some((cached, _)) => cached != path,
        None => true,
    };
    if needs_load {
        let session = Session::builder(super::ort_env()?)
            .map_err(|e| MediaMindError::Inference(format!("ONNX builder error: {e}")))?
            .commit_from_file(path)
            .map_err(|e| {
                let message = format!("Failed to load translator model {}: {e}", path.display());
                super::runtime::record_error(message.clone());
                MediaMindError::Inference(message)
            })?;
        *guard = Some((path.to_path_buf(), session));
    }
    Ok(())
}

/// Marian's `tokenizer.json` carries a `Precompiled` normalizer with a null
/// charsmap, which newer `tokenizers` releases reject. Strip it once and load
/// the cleaned copy.
fn load_tokenizer(dir: &Path) -> Result<tokenizers::Tokenizer, MediaMindError> {
    let source = dir.join(TOKENIZER_FILE);
    let clean = dir.join("opus_mt_zh_en_tokenizer.clean.json");
    if !clean.is_file() {
        let raw = std::fs::read_to_string(&source)?;
        let mut json: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|e| MediaMindError::Inference(format!("Tokenizer JSON: {e}")))?;
        let strip = json
            .get("normalizer")
            .and_then(|n| n.get("type"))
            .and_then(|t| t.as_str())
            == Some("Precompiled");
        if strip {
            if let Some(object) = json.as_object_mut() {
                object.remove("normalizer");
            }
        }
        std::fs::write(
            &clean,
            serde_json::to_string(&json)
                .map_err(|e| MediaMindError::Inference(format!("Tokenizer JSON: {e}")))?,
        )?;
    }
    tokenizers::Tokenizer::from_file(&clean)
        .map_err(|e| MediaMindError::Inference(format!("Tokenizer load error: {e}")))
}
