//! Image and text embedding generation (OpenCLIP ViT-B/32).
//!
//! Real ONNX inference lives behind the `ai` cargo feature so the default build
//! has no native ONNX runtime dependency and stays buildable on every platform.
//! Build with `cargo build --features ai` (or `npm run tauri:build -- --features ai`)
//! after placing the model files in the model directory.
//!
//! Image and text vectors MUST come from the compatible encoders of the same
//! CLIP checkpoint and use the same preprocessing version; otherwise their
//! cosine similarity is meaningless.

use crate::ai::model::ModelManager;
use crate::error::MediaMindError;
use std::path::Path;
use std::sync::Arc;

/// Registry id shared by the image and text encoders.
pub const MODEL_ID: &str = "clip_vit_b32";
/// Bump when preprocessing changes so old vectors can be invalidated.
pub const PREPROCESSING_VERSION: &str = "clip-224-v1";
/// CLIP ViT-B/32 embedding dimension.
pub const EMBEDDING_DIM: usize = 512;

const IMAGE_MODEL_ID: &str = "clip_vit_b32_image";
const TEXT_MODEL_ID: &str = "clip_vit_b32_text";

/// Embedding generator facade. Cheap to construct; model sessions are cached
/// internally by the inference backend.
pub struct EmbeddingGenerator {
    #[cfg_attr(not(feature = "ai"), allow(dead_code))]
    model_manager: Arc<ModelManager>,
    vector_dim: usize,
}

impl EmbeddingGenerator {
    pub fn new(model_manager: Arc<ModelManager>) -> Self {
        Self {
            model_manager,
            vector_dim: EMBEDDING_DIM,
        }
    }

    pub fn model_id(&self) -> &'static str {
        MODEL_ID
    }

    pub fn preprocessing_version(&self) -> &'static str {
        PREPROCESSING_VERSION
    }

    pub fn vector_dim(&self) -> usize {
        self.vector_dim
    }

    /// Whether real image inference is compiled in AND the model file exists.
    pub fn can_generate_image_embeddings(&self) -> bool {
        cfg!(feature = "ai") && self.model_manager.is_available(IMAGE_MODEL_ID)
    }

    /// Whether real text inference is compiled in AND the model file exists.
    pub fn can_generate_text_embeddings(&self) -> bool {
        cfg!(feature = "ai") && self.model_manager.is_available(TEXT_MODEL_ID)
    }

    /// Generate a normalized image embedding.
    pub fn generate_image_embedding(&self, image_path: &Path) -> Result<Vec<f32>, MediaMindError> {
        if !cfg!(feature = "ai") {
            return Err(MediaMindError::Inference(
                "AI inference not compiled in. Rebuild with `--features ai`.".to_string(),
            ));
        }

        #[cfg(feature = "ai")]
        {
            let model_path = self.model_manager.model_path(IMAGE_MODEL_ID)?;
            imp::image_embedding(&model_path, image_path)
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = image_path;
            unreachable!()
        }
    }

    /// Generate a normalized text embedding for a natural-language query.
    pub fn generate_text_embedding(&self, text: &str) -> Result<Vec<f32>, MediaMindError> {
        if !cfg!(feature = "ai") {
            return Err(MediaMindError::Inference(
                "AI inference not compiled in. Rebuild with `--features ai`.".to_string(),
            ));
        }

        #[cfg(feature = "ai")]
        {
            let model_path = self.model_manager.model_path(TEXT_MODEL_ID)?;
            let tokenizer_path = self.model_manager.model_dir().join("tokenizer.json");
            if !tokenizer_path.exists() {
                return Err(MediaMindError::Inference(format!(
                    "Tokenizer not found: {}",
                    tokenizer_path.display()
                )));
            }
            imp::text_embedding(&model_path, &tokenizer_path, text)
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = text;
            unreachable!()
        }
    }
}

/// L2-normalize a vector (returns a zero vector unchanged).
pub fn normalize_vector(vec: &[f32]) -> Vec<f32> {
    let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        vec.iter().map(|x| x / norm).collect()
    } else {
        vec.to_vec()
    }
}

/// Cosine similarity for already-normalized vectors.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

#[cfg(feature = "ai")]
mod imp {
    use super::*;
    use crate::ai::ort_env;
    use ndarray::{Array4, ArrayViewD};
    use once_cell::sync::Lazy;
    use ort::session::Session;
    use parking_lot::Mutex;
    use std::path::{Path, PathBuf};
    use tokenizers::Tokenizer;

    const IMAGE_SIZE: usize = 224;
    const TEXT_MAX_LEN: usize = 77;
    const CLIP_MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
    const CLIP_STD: [f32; 3] = [0.268_629_54, 0.261_302_58, 0.275_777_11];

    /// Session cache keyed by model path. Sessions are reused across calls
    /// because loading a ~300MB model per image is prohibitively slow.
    static IMAGE_SESSION: Lazy<Mutex<Option<(PathBuf, Session)>>> = Lazy::new(|| Mutex::new(None));
    static TEXT_SESSION: Lazy<Mutex<Option<(PathBuf, Session)>>> = Lazy::new(|| Mutex::new(None));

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
            let session = Session::builder(ort_env()?)
                .map_err(|e| MediaMindError::Inference(format!("ONNX builder error: {e}")))?
                .commit_from_file(path)
                .map_err(|e| {
                    let message = format!("Failed to load model {}: {e}", path.display());
                    super::super::runtime::record_error(message.clone());
                    MediaMindError::Inference(message)
                })?;
            tracing::info!(
                "Loaded {} — outputs: {:?}",
                path.display(),
                session
                    .outputs()
                    .iter()
                    .map(|o| o.name().to_string())
                    .collect::<Vec<_>>()
            );
            *guard = Some((path.to_path_buf(), session));
        }
        Ok(())
    }

    /// Decode + center-crop + normalize an image into an NCHW tensor.
    fn preprocess_image(image_path: &Path) -> Result<Array4<f32>, MediaMindError> {
        let img = image::open(image_path)
            .map_err(|e| MediaMindError::Image(format!("Failed to open image: {e}")))?
            .to_rgb8();

        let (w, h) = img.dimensions();
        let scale = IMAGE_SIZE as f32 / w.min(h).max(1) as f32;
        let new_w = ((w as f32 * scale).round() as u32).max(IMAGE_SIZE as u32);
        let new_h = ((h as f32 * scale).round() as u32).max(IMAGE_SIZE as u32);
        let resized =
            image::imageops::resize(&img, new_w, new_h, image::imageops::FilterType::Lanczos3);

        let left = (new_w - IMAGE_SIZE as u32) / 2;
        let top = (new_h - IMAGE_SIZE as u32) / 2;
        let cropped =
            image::imageops::crop_imm(&resized, left, top, IMAGE_SIZE as u32, IMAGE_SIZE as u32)
                .to_image();

        let plane = IMAGE_SIZE * IMAGE_SIZE;
        let mut data = vec![0f32; 3 * plane];
        for (x, y, px) in cropped.enumerate_pixels() {
            for c in 0..3 {
                let v = px[c] as f32 / 255.0;
                data[c * plane + y as usize * IMAGE_SIZE + x as usize] =
                    (v - CLIP_MEAN[c]) / CLIP_STD[c];
            }
        }

        Array4::from_shape_vec((1, 3, IMAGE_SIZE, IMAGE_SIZE), data)
            .map_err(|e| MediaMindError::Image(format!("Tensor shape error: {e}")))
    }

    /// Pick the projected embedding tensor by name.
    ///
    /// CLIP exports normally expose `image_embeds` / `text_embeds` (2-D,
    /// EMBEDDING_DIM wide). `outputs[0]` is frequently the un-pooled
    /// `last_hidden_state`, and using it (then truncating to 512) produced
    /// vectors that lived in a different space than the other tower — visual
    /// and text embeddings could never match.
    fn select_output<'a>(
        outputs: &'a ort::session::SessionOutputs<'_>,
        preferred: &str,
        fallbacks: &[&str],
    ) -> Result<ArrayViewD<'a, f32>, MediaMindError> {
        for name in std::iter::once(preferred).chain(fallbacks.iter().copied()) {
            if let Some(value) = outputs.get(name) {
                if let Ok(arr) = value.try_extract_array::<f32>() {
                    return Ok(arr);
                }
            }
        }
        outputs[0]
            .try_extract_array::<f32>()
            .map_err(|e| MediaMindError::Inference(format!("Output extract error: {e}")))
    }

    fn finalize_vector(arr: ArrayViewD<f32>, token: Option<usize>) -> Vec<f32> {
        // Combined exports are 2-D [1, dim]. A 3-D [1, seq, dim] output means
        // the projection layer was not exported: pool a specific token (EOS for
        // text, CLS for vision) rather than the last position, which is padding
        // for short text.
        let mut vec: Vec<f32> = if arr.ndim() == 3 {
            let shape = arr.shape();
            let seq = shape[1];
            let dim = shape[2];
            let pos = token.unwrap_or(seq - 1).min(seq - 1);
            (0..dim).map(|d| arr[[0, pos, d]]).collect()
        } else {
            arr.iter().copied().collect()
        };
        vec.truncate(EMBEDDING_DIM);
        normalize_vector(&vec)
    }

    pub fn image_embedding(
        model_path: &Path,
        image_path: &Path,
    ) -> Result<Vec<f32>, MediaMindError> {
        let input = preprocess_image(image_path)?;
        load_session(&IMAGE_SESSION, model_path)?;

        let mut guard = IMAGE_SESSION.lock();
        let (_, session) = guard
            .as_mut()
            .ok_or_else(|| MediaMindError::Inference("Image session not loaded".to_string()))?;

        let input = ort::value::Tensor::from_array(input)
            .map_err(|e| MediaMindError::Inference(format!("Input error: {e}")))?;

        let outputs = session
            .run(ort::inputs!["pixel_values" => input])
            .map_err(|e| MediaMindError::Inference(format!("Inference failed: {e}")))?;

        let arr = select_output(
            &outputs,
            "image_embeds",
            &["pooler_output", "last_hidden_state"],
        )?;
        Ok(finalize_vector(arr, Some(0)))
    }

    fn tokenize(tokenizer_path: &Path, text: &str) -> Result<(Vec<i64>, Vec<i64>), MediaMindError> {
        let tokenizer = Tokenizer::from_file(tokenizer_path)
            .map_err(|e| MediaMindError::Inference(format!("Tokenizer load error: {e}")))?;
        let encoding = tokenizer
            .encode(text, true)
            .map_err(|e| MediaMindError::Inference(format!("Tokenize error: {e}")))?;

        let mut ids: Vec<i64> = encoding
            .get_ids()
            .iter()
            .take(TEXT_MAX_LEN)
            .map(|&v| v as i64)
            .collect();
        let mut mask: Vec<i64> = vec![1; ids.len()];
        // CLIP pads with the EOS token (49407), not 0. Exports without an
        // attention_mask input would otherwise attend over zero-token padding
        // and produce a badly skewed text embedding.
        let pad_id = tokenizer
            .token_to_id("<|endoftext|>")
            .map(|id| id as i64)
            .unwrap_or(49407);
        if pad_id != 49407 {
            tracing::warn!(
                "tokenizer.json does not look like CLIP (EOS id {}, expected 49407); \
                 text embeddings will not align with the image tower",
                pad_id
            );
        }
        while ids.len() < TEXT_MAX_LEN {
            ids.push(pad_id);
            mask.push(0);
        }
        Ok((ids, mask))
    }

    pub fn text_embedding(
        model_path: &Path,
        tokenizer_path: &Path,
        text: &str,
    ) -> Result<Vec<f32>, MediaMindError> {
        let (ids, mask) = tokenize(tokenizer_path, text)?;
        load_session(&TEXT_SESSION, model_path)?;

        let eos_pos = ids.iter().position(|&id| id == 49407);
        let ids_tensor = ndarray::Array2::from_shape_vec((1, TEXT_MAX_LEN), ids)
            .map_err(|e| MediaMindError::Inference(format!("ids shape error: {e}")))?;
        let mask_tensor = ndarray::Array2::from_shape_vec((1, TEXT_MAX_LEN), mask)
            .map_err(|e| MediaMindError::Inference(format!("mask shape error: {e}")))?;

        let mut guard = TEXT_SESSION.lock();
        let (_, session) = guard
            .as_mut()
            .ok_or_else(|| MediaMindError::Inference("Text session not loaded".to_string()))?;

        let ids_tensor = ort::value::Tensor::from_array(ids_tensor)
            .map_err(|e| MediaMindError::Inference(format!("Input error: {e}")))?;
        let mask_tensor = ort::value::Tensor::from_array(mask_tensor)
            .map_err(|e| MediaMindError::Inference(format!("Input error: {e}")))?;

        // CLIP text encoders exported by Transformers.js only accept
        // `input_ids`; other exports also require `attention_mask`. Feed the
        // mask only when the graph declares it, otherwise ONNX Runtime rejects
        // the extra input.
        let wants_mask = session
            .inputs()
            .iter()
            .any(|i| i.name() == "attention_mask");
        let outputs = if wants_mask {
            session.run(ort::inputs![
                "input_ids" => ids_tensor,
                "attention_mask" => mask_tensor,
            ])
        } else {
            session.run(ort::inputs!["input_ids" => ids_tensor])
        }
        .map_err(|e| MediaMindError::Inference(format!("Inference failed: {e}")))?;

        let arr = select_output(
            &outputs,
            "text_embeds",
            &["pooler_output", "last_hidden_state"],
        )?;
        Ok(finalize_vector(arr, eos_pos))
    }
}
