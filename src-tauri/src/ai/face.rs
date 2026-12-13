//! Face detection and embedding (SCRFD-500M + MobileFaceNet).
//!
//! Detection returns normalised boxes plus 5 landmarks, which are used to
//! align every face with a similarity transform onto the canonical 112×112
//! ArcFace template before the embedder runs. Both models are optional: when
//! the `ai` feature is off or the files are missing, the public methods return
//! a clear error instead of panicking.

use crate::ai::model::ModelManager;
use crate::error::MediaMindError;
use std::path::Path;
use std::sync::Arc;

/// Registry ids for the two face models (see `ai::model`).
pub const DET_MODEL_ID: &str = "face_det_scrfd_500m";
pub const EMBED_MODEL_ID: &str = "face_embed_mbf";
/// Identifier stored on each `media_face` row so model upgrades can invalidate.
pub const MODEL_ID: &str = "insightface_buffalo_s";
/// Embedding dimension of MobileFaceNet.
pub const EMBEDDING_DIM: usize = 512;

/// Detections below this confidence are discarded.
pub const MIN_DET_SCORE: f32 = 0.6;
/// Faces whose shorter side is below this (in source pixels) are still stored
/// but do not take part in clustering — they are too small to embed reliably.
pub const MIN_FACE_PX: f32 = 40.0;

const DET_INPUT_SIZE: usize = 640;
const EMBED_INPUT_SIZE: usize = 112;
/// Downscale huge photos before detection to bound memory on 4K/8K originals.
const MAX_ANALYZE_SIDE: u32 = 2048;

/// Canonical 5-point template used by ArcFace models at 112×112.
const REFERENCE_LANDMARKS: [[f32; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

/// One detected face in normalized image coordinates (0..1, top-left origin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectedFace {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub score: f32,
    /// Left eye, right eye, nose, left mouth corner, right mouth corner.
    pub landmarks: [[f32; 2]; 5],
}

/// A detected face plus its optional embedding (absent for faces too small to
/// embed).
#[derive(Debug, Clone)]
pub struct AnalyzedFace {
    pub face: DetectedFace,
    pub embedding: Option<Vec<f32>>,
    /// The 112×112 aligned crop, reused as the person cover image.
    pub aligned: Option<image::RgbImage>,
}

/// Facade over the detector and the embedder. Cheap to construct; ONNX sessions
/// are cached inside the inference backend.
pub struct FaceAnalyzer {
    #[cfg_attr(not(feature = "ai"), allow(dead_code))]
    model_manager: Arc<ModelManager>,
}

impl FaceAnalyzer {
    pub fn new(model_manager: Arc<ModelManager>) -> Self {
        Self { model_manager }
    }

    /// Whether real face inference is compiled in AND both model files exist.
    pub fn is_available(&self) -> bool {
        cfg!(feature = "ai")
            && self.model_manager.is_available(DET_MODEL_ID)
            && self.model_manager.is_available(EMBED_MODEL_ID)
    }

    /// Detect faces in an already-decoded RGB image.
    pub fn detect(&self, image: &image::RgbImage) -> Result<Vec<DetectedFace>, MediaMindError> {
        if !cfg!(feature = "ai") {
            return Err(MediaMindError::Inference(
                "AI inference not compiled in. Rebuild with `--features ai`.".to_string(),
            ));
        }

        #[cfg(feature = "ai")]
        {
            let model_path = self.model_manager.model_path(DET_MODEL_ID)?;
            imp::detect(&model_path, image)
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = image;
            unreachable!()
        }
    }

    /// Compute a normalized 512-dim embedding for a detected face.
    pub fn embed(
        &self,
        image: &image::RgbImage,
        face: &DetectedFace,
    ) -> Result<Vec<f32>, MediaMindError> {
        if !cfg!(feature = "ai") {
            return Err(MediaMindError::Inference(
                "AI inference not compiled in. Rebuild with `--features ai`.".to_string(),
            ));
        }

        #[cfg(feature = "ai")]
        {
            let model_path = self.model_manager.model_path(EMBED_MODEL_ID)?;
            let aligned = imp::align(image, face)?;
            imp::embed_aligned(&model_path, &aligned)
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = (image, face);
            unreachable!()
        }
    }

    /// Detect and embed every usable face in an image file.
    pub fn analyze(&self, image_path: &Path) -> Result<Vec<AnalyzedFace>, MediaMindError> {
        if !cfg!(feature = "ai") {
            return Err(MediaMindError::Inference(
                "AI inference not compiled in. Rebuild with `--features ai`.".to_string(),
            ));
        }

        #[cfg(feature = "ai")]
        {
            let det_path = self.model_manager.model_path(DET_MODEL_ID)?;
            let embed_path = self.model_manager.model_path(EMBED_MODEL_ID)?;
            let mut image = image::open(image_path)
                .map_err(|e| MediaMindError::Image(format!("Failed to open image: {e}")))?
                .to_rgb8();
            image = limit_long_side(image, MAX_ANALYZE_SIDE);

            let faces = imp::detect(&det_path, &image)?;
            let (img_w, img_h) = image.dimensions();
            let mut out = Vec::with_capacity(faces.len());
            for face in faces {
                let short_side = (face.w * img_w as f32).min(face.h * img_h as f32);
                if short_side >= MIN_FACE_PX {
                    let aligned = imp::align(&image, &face)?;
                    let embedding = imp::embed_aligned(&embed_path, &aligned)?;
                    out.push(AnalyzedFace {
                        face,
                        embedding: Some(embedding),
                        aligned: Some(aligned),
                    });
                } else {
                    out.push(AnalyzedFace {
                        face,
                        embedding: None,
                        aligned: None,
                    });
                }
            }
            Ok(out)
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = image_path;
            unreachable!()
        }
    }
}

#[cfg(feature = "ai")]
fn limit_long_side(image: image::RgbImage, max_side: u32) -> image::RgbImage {
    let (w, h) = image.dimensions();
    let long = w.max(h);
    if long <= max_side {
        return image;
    }
    let scale = max_side as f32 / long as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    image::imageops::resize(&image, nw, nh, image::imageops::FilterType::Triangle)
}

/// L2-normalize a vector (returns a zero vector unchanged).
pub fn normalize(vec: &[f32]) -> Vec<f32> {
    let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        vec.iter().map(|x| x / norm).collect()
    } else {
        vec.to_vec()
    }
}

#[cfg(feature = "ai")]
mod imp {
    use super::*;
    use crate::ai::ort_env;
    use image::{imageops::FilterType, RgbImage};
    use ndarray::Array4;
    use once_cell::sync::Lazy;
    use ort::session::Session;
    use parking_lot::Mutex;
    use std::path::{Path, PathBuf};

    const NMS_THRESHOLD: f32 = 0.45;

    static DET_SESSION: Lazy<Mutex<Option<(PathBuf, Session)>>> = Lazy::new(|| Mutex::new(None));
    static EMBED_SESSION: Lazy<Mutex<Option<(PathBuf, Session)>>> = Lazy::new(|| Mutex::new(None));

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
                    crate::ai::runtime::record_error(message.clone());
                    MediaMindError::Inference(message)
                })?;
            tracing::info!(
                "Loaded {} — inputs: {:?}, outputs: {}",
                path.display(),
                session
                    .inputs()
                    .iter()
                    .map(|i| i.name().to_string())
                    .collect::<Vec<_>>(),
                session.outputs().len()
            );
            *guard = Some((path.to_path_buf(), session));
        }
        Ok(())
    }

    /// Resize to fit inside 640×640 preserving aspect (top-left aligned),
    /// returning the CHW tensor and the scale applied to the source.
    fn letterbox(image: &RgbImage) -> (Array4<f32>, f32) {
        let (w, h) = image.dimensions();
        let scale = DET_INPUT_SIZE as f32 / w.max(h).max(1) as f32;
        let nw = ((w as f32 * scale).round() as u32).clamp(1, DET_INPUT_SIZE as u32);
        let nh = ((h as f32 * scale).round() as u32).clamp(1, DET_INPUT_SIZE as u32);
        let resized = image::imageops::resize(image, nw, nh, FilterType::Triangle);

        let n = DET_INPUT_SIZE;
        let plane = n * n;
        let mut data = vec![0f32; 3 * plane];
        for (x, y, px) in resized.enumerate_pixels() {
            let offset = y as usize * n + x as usize;
            for c in 0..3 {
                data[c * plane + offset] = (px[c] as f32 - 127.5) / 128.0;
            }
        }

        (
            Array4::from_shape_vec((1, 3, n, n), data).expect("SCRFD tensor shape"),
            scale,
        )
    }

    /// One output tensor flattened row-major.
    struct RawLevel {
        count: usize,
        cols: usize,
        data: Vec<f32>,
    }

    /// Collect the outputs whose last dimension equals `cols`. Shapes vary by
    /// export naming, so matching on shape is more reliable than on names.
    fn levels_with_cols(
        outputs: &ort::session::SessionOutputs<'_>,
        cols: usize,
    ) -> Vec<RawLevel> {
        let mut levels = Vec::new();
        for i in 0..outputs.len() {
            let Ok(arr) = outputs[i].try_extract_array::<f32>() else {
                continue;
            };
            let shape = arr.shape();
            let count = match shape {
                [n, c] if *c == cols => *n,
                [1, n, c] if *c == cols => *n,
                _ => continue,
            };
            levels.push(RawLevel {
                count,
                cols,
                data: arr.iter().copied().collect(),
            });
        }
        levels.sort_by(|a, b| b.count.cmp(&a.count));
        levels
    }

    fn decode_levels(
        scores: &[RawLevel],
        bboxes: &[RawLevel],
        kps: &[RawLevel],
        scale: f32,
    ) -> Vec<(DetectedFace, [f32; 4])> {
        let mut faces = Vec::new();
        // Anchors per grid position used by the SCRFD exports.
        const ANCHORS: usize = 2;

        for (scores_l, bboxes_l, kps_l) in
            zip3(&scores, &bboxes, &kps)
        {
            if scores_l.count != bboxes_l.count || scores_l.count != kps_l.count {
                tracing::warn!(
                    "SCRFD level shape mismatch: scores {}, boxes {}, kps {}",
                    scores_l.count,
                    bboxes_l.count,
                    kps_l.count
                );
                continue;
            }

            let positions = scores_l.count / ANCHORS;
            let side = (positions as f64).sqrt().round() as usize;
            if side == 0 || side * side != positions {
                continue;
            }
            let stride = DET_INPUT_SIZE / side;
            let stride_f = stride as f32;

            for pos in 0..positions {
                let cx = ((pos % side) * stride) as f32;
                let cy = ((pos / side) * stride) as f32;
                for a in 0..ANCHORS {
                    let idx = pos * ANCHORS + a;
                    let score = scores_l.data[idx];
                    if score < MIN_DET_SCORE {
                        continue;
                    }

                    let b = &bboxes_l.data[idx * bboxes_l.cols..idx * bboxes_l.cols + 4];
                    let (x1, y1, x2, y2) = (
                        cx - b[0] * stride_f,
                        cy - b[1] * stride_f,
                        cx + b[2] * stride_f,
                        cy + b[3] * stride_f,
                    );

                    let mut landmarks = [[0f32; 2]; 5];
                    for (p, point) in landmarks.iter_mut().enumerate() {
                        point[0] = cx + kps_l.data[idx * kps_l.cols + p * 2] * stride_f;
                        point[1] = cy + kps_l.data[idx * kps_l.cols + p * 2 + 1] * stride_f;
                    }

                    // Back to source pixels, then normalise.
                    let face = DetectedFace {
                        x: x1 / scale,
                        y: y1 / scale,
                        w: (x2 - x1) / scale,
                        h: (y2 - y1) / scale,
                        score,
                        landmarks: landmarks.map(|p| [p[0] / scale, p[1] / scale]),
                    };
                    faces.push((face, [x1, y1, x2, y2]));
                }
            }
        }

        faces
    }

    fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
        let x1 = a[0].max(b[0]);
        let y1 = a[1].max(b[1]);
        let x2 = a[2].min(b[2]);
        let y2 = a[3].min(b[3]);
        let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
        let area_a = (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0);
        let area_b = (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0);
        let union = area_a + area_b - inter;
        if union <= 0.0 {
            0.0
        } else {
            inter / union
        }
    }

    fn nms(mut faces: Vec<(DetectedFace, [f32; 4])>) -> Vec<DetectedFace> {
        faces.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
        let mut kept: Vec<(DetectedFace, [f32; 4])> = Vec::new();
        for candidate in faces {
            if kept
                .iter()
                .any(|(_, boxed)| iou(&candidate.1, boxed) > NMS_THRESHOLD)
            {
                continue;
            }
            kept.push(candidate);
        }
        kept.into_iter().map(|(face, _)| face).collect()
    }

    pub fn detect(model_path: &Path, image: &RgbImage) -> Result<Vec<DetectedFace>, MediaMindError> {
        let (input, scale) = letterbox(image);
        load_session(&DET_SESSION, model_path)?;

        let mut guard = DET_SESSION.lock();
        let (_, session) = guard
            .as_mut()
            .ok_or_else(|| MediaMindError::Inference("Detector session not loaded".to_string()))?;

        let input_name = session
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .ok_or_else(|| MediaMindError::Inference("Detector has no inputs".to_string()))?;
        let tensor = ort::value::Tensor::from_array(input)
            .map_err(|e| MediaMindError::Inference(format!("Input error: {e}")))?;
        let outputs = session
            .run(ort::inputs![input_name => tensor])
            .map_err(|e| MediaMindError::Inference(format!("Inference failed: {e}")))?;

        let scores = levels_with_cols(&outputs, 1);
        let bboxes = levels_with_cols(&outputs, 4);
        let kps = levels_with_cols(&outputs, 10);
        if scores.is_empty() || bboxes.is_empty() || kps.is_empty() {
            return Err(MediaMindError::Inference(
                "SCRFD model produced unexpected output shapes".to_string(),
            ));
        }

        let decoded = decode_levels(&scores, &bboxes, &kps, scale);
        let mut faces = nms(decoded);

        // Clip to the image bounds and normalise. The detector works on the
        // padded canvas, so boxes may stick out slightly.
        let (img_w, img_h) = image.dimensions();
        for face in &mut faces {
            let x1 = (face.x / img_w as f32).clamp(0.0, 1.0);
            let y1 = (face.y / img_h as f32).clamp(0.0, 1.0);
            let x2 = ((face.x + face.w) / img_w as f32).clamp(0.0, 1.0);
            let y2 = ((face.y + face.h) / img_h as f32).clamp(0.0, 1.0);
            face.x = x1;
            face.y = y1;
            face.w = (x2 - x1).max(0.0);
            face.h = (y2 - y1).max(0.0);
            for point in &mut face.landmarks {
                point[0] = (point[0] / img_w as f32).clamp(0.0, 1.0);
                point[1] = (point[1] / img_h as f32).clamp(0.0, 1.0);
            }
        }
        faces.retain(|f| f.w > 0.0 && f.h > 0.0);

        Ok(faces)
    }

    /// Solve a 4×4 linear system with partial pivoting.
    fn solve4(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> Option<[f64; 4]> {
        for col in 0..4 {
            let mut pivot = col;
            for row in col + 1..4 {
                if a[row][col].abs() > a[pivot][col].abs() {
                    pivot = row;
                }
            }
            if a[pivot][col].abs() < 1e-9 {
                return None;
            }
            a.swap(col, pivot);
            b.swap(col, pivot);
            for row in col + 1..4 {
                let factor = a[row][col] / a[col][col];
                for k in col..4 {
                    a[row][k] -= factor * a[col][k];
                }
                b[row] -= factor * b[col];
            }
        }
        let mut x = [0f64; 4];
        for i in (0..4).rev() {
            let mut sum = b[i];
            for j in i + 1..4 {
                sum -= a[i][j] * x[j];
            }
            x[i] = sum / a[i][i];
        }
        Some(x)
    }

    /// Least-squares similarity transform (uniform scale + rotation) mapping
    /// `src` onto `dst`, returned as `[a, b, tx, ty]` where
    /// `dst = [[a, -b], [b, a]] · src + [tx, ty]`.
    fn similarity_transform(src: &[[f32; 2]; 5], dst: &[[f32; 2]; 5]) -> Option<[f32; 4]> {
        let mut ata = [[0f64; 4]; 4];
        let mut atb = [0f64; 4];
        for i in 0..5 {
            let sx = src[i][0] as f64;
            let sy = src[i][1] as f64;
            let dx = dst[i][0] as f64;
            let dy = dst[i][1] as f64;
            let rows = [
                ([sx, -sy, 1.0, 0.0], dx),
                ([sy, sx, 0.0, 1.0], dy),
            ];
            for (row, target) in rows {
                for r in 0..4 {
                    for c in 0..4 {
                        ata[r][c] += row[r] * row[c];
                    }
                    atb[r] += row[r] * target;
                }
            }
        }
        solve4(ata, atb).map(|x| [x[0] as f32, x[1] as f32, x[2] as f32, x[3] as f32])
    }

    fn bilinear(image: &RgbImage, x: f32, y: f32) -> [f32; 3] {
        let (w, h) = image.dimensions();
        let x = x.clamp(0.0, (w.saturating_sub(1)) as f32);
        let y = y.clamp(0.0, (h.saturating_sub(1)) as f32);
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(w.saturating_sub(1));
        let y1 = (y0 + 1).min(h.saturating_sub(1));
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;

        let p00 = image.get_pixel(x0, y0);
        let p10 = image.get_pixel(x1, y0);
        let p01 = image.get_pixel(x0, y1);
        let p11 = image.get_pixel(x1, y1);

        let mut out = [0f32; 3];
        for c in 0..3 {
            out[c] = p00[c] as f32 * (1.0 - fx) * (1.0 - fy)
                + p10[c] as f32 * fx * (1.0 - fy)
                + p01[c] as f32 * (1.0 - fx) * fy
                + p11[c] as f32 * fx * fy;
        }
        out
    }

    /// Warp the face onto the canonical 112×112 template.
    pub fn align(image: &RgbImage, face: &DetectedFace) -> Result<RgbImage, MediaMindError> {
        let (w, h) = image.dimensions();
        let mut src = [[0f32; 2]; 5];
        for (i, point) in face.landmarks.iter().enumerate() {
            src[i] = [point[0] * w as f32, point[1] * h as f32];
        }

        let m = similarity_transform(&src, &REFERENCE_LANDMARKS).ok_or_else(|| {
            MediaMindError::Inference("Degenerate face landmarks; cannot align".to_string())
        })?;
        let (a, b, tx, ty) = (m[0], m[1], m[2], m[3]);
        let det = a * a + b * b;
        if det < 1e-6 {
            return Err(MediaMindError::Inference(
                "Face alignment produced a singular transform".to_string(),
            ));
        }

        let size = EMBED_INPUT_SIZE as u32;
        let mut out = RgbImage::new(size, size);
        for v in 0..size {
            for u in 0..size {
                let dx = u as f32 - tx;
                let dy = v as f32 - ty;
                // Inverse of the similarity transform.
                let sx = (a * dx + b * dy) / det;
                let sy = (-b * dx + a * dy) / det;
                let px = bilinear(image, sx, sy);
                out.put_pixel(
                    u,
                    v,
                    image::Rgb([
                        px[0].round().clamp(0.0, 255.0) as u8,
                        px[1].round().clamp(0.0, 255.0) as u8,
                        px[2].round().clamp(0.0, 255.0) as u8,
                    ]),
                );
            }
        }
        Ok(out)
    }

    pub fn embed_aligned(
        model_path: &Path,
        aligned: &RgbImage,
    ) -> Result<Vec<f32>, MediaMindError> {
        let n = EMBED_INPUT_SIZE;
        let plane = n * n;
        let mut data = vec![0f32; 3 * plane];
        for (x, y, px) in aligned.enumerate_pixels() {
            let offset = y as usize * n + x as usize;
            for c in 0..3 {
                data[c * plane + offset] = (px[c] as f32 - 127.5) / 127.5;
            }
        }
        let input = Array4::from_shape_vec((1, 3, n, n), data)
            .map_err(|e| MediaMindError::Image(format!("Tensor shape error: {e}")))?;

        load_session(&EMBED_SESSION, model_path)?;
        let mut guard = EMBED_SESSION.lock();
        let (_, session) = guard.as_mut().ok_or_else(|| {
            MediaMindError::Inference("Embedder session not loaded".to_string())
        })?;

        let input_name = session
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .ok_or_else(|| MediaMindError::Inference("Embedder has no inputs".to_string()))?;
        let tensor = ort::value::Tensor::from_array(input)
            .map_err(|e| MediaMindError::Inference(format!("Input error: {e}")))?;
        let outputs = session
            .run(ort::inputs![input_name => tensor])
            .map_err(|e| MediaMindError::Inference(format!("Inference failed: {e}")))?;

        let arr = outputs[0]
            .try_extract_array::<f32>()
            .map_err(|e| MediaMindError::Inference(format!("Output extract error: {e}")))?;
        let mut vector: Vec<f32> = arr.iter().copied().collect();
        vector.truncate(EMBEDDING_DIM);
        Ok(normalize(&vector))
    }

    /// Tiny zip3 helper so `decode_levels` can stay flat.
    fn zip3<'a, A, B, C>(a: &'a [A], b: &'a [B], c: &'a [C]) -> Vec<(&'a A, &'a B, &'a C)> {
        a.iter().zip(b.iter()).zip(c.iter()).map(|((x, y), z)| (x, y, z)).collect()
    }
}
