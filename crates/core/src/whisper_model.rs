use std::path::PathBuf;

use crate::paths::Paths;

/// A file Muesli downloads once: where it comes from, how big it should be, where it is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    pub title: &'static str,
    pub summary: &'static str,
    pub file_name: &'static str,
    pub url: &'static str,
    /// Size of the published file.
    pub approximate_bytes: u64,
    /// SHA-256 of the published file, from Hugging Face's own record of it (the LFS object id). A
    /// download that does not match is refused (review S4).
    pub sha256: &'static str,
}

/// The Hugging Face commits the models are downloaded from, pinned so the files never change
/// under Muesli (review S4). A new model means a new commit here, with its new hash.
pub const WHISPER_CPP_COMMIT: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";
pub const WHISPER_VAD_COMMIT: &str = "9ffd54a1e1ee413ddf265af9913beaf518d1639b";

/// The speech model every install uses: Whisper large-v3-turbo, quantised to 5 bits (574 MB).
/// Another model is only possible through `Preferences::custom_model_path`.
pub const DEFAULT_MODEL: ModelSpec = ModelSpec {
    title: "Large v3 Turbo",
    summary: "Accurate and fast, runs on your computer",
    file_name: "ggml-large-v3-turbo-q5_0.bin",
    url: concat!(
        "https://huggingface.co/ggerganov/whisper.cpp/resolve/",
        "5359861c739e955e79d9a303bcbc70fb988958b1",
        "/ggml-large-v3-turbo-q5_0.bin"
    ),
    approximate_bytes: 574_041_195,
    sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
};

/// The Silero voice activity model. Whisper invents text for silence and noise; this tells it
/// where people actually speak. Downloaded together with the speech model.
pub const VAD_MODEL: ModelSpec = ModelSpec {
    title: "Voice activity model",
    summary: "Finds the parts of the audio that contain speech",
    file_name: "ggml-silero-v5.1.2.bin",
    url: concat!(
        "https://huggingface.co/ggml-org/whisper-vad/resolve/",
        "9ffd54a1e1ee413ddf265af9913beaf518d1639b",
        "/ggml-silero-v5.1.2.bin"
    ),
    approximate_bytes: 885_098,
    sha256: "29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf",
};

/// macOS: the speech model's encoder for Core ML (Apple's Neural Engine), a zipped folder that
/// whisper.cpp loads from next to the speech model ([`COREML_DIR`]). It makes transcribing about
/// three times faster (docs/AUDIO-SPIKE.md). Downloaded after the two required models; without it
/// whisper.cpp uses Metal, so it never blocks transcribing.
pub const COREML_ENCODER: ModelSpec = ModelSpec {
    title: "Core ML encoder",
    summary: "Runs the speech model on the Neural Engine",
    file_name: "ggml-large-v3-turbo-encoder.mlmodelc.zip",
    url: concat!(
        "https://huggingface.co/ggerganov/whisper.cpp/resolve/",
        "5359861c739e955e79d9a303bcbc70fb988958b1",
        "/ggml-large-v3-turbo-encoder.mlmodelc.zip"
    ),
    approximate_bytes: 1_173_393_014,
    sha256: "84bedfe895bd7b5de6e8e89a0803dfc5addf8c0c5bc4c937451716bf7cf7988a",
};

/// The folder [`COREML_ENCODER`] unpacks to: the speech model's name without `-q5_0`, which is
/// where whisper.cpp looks.
pub const COREML_DIR: &str = "ggml-large-v3-turbo-encoder.mlmodelc";

/// Whether this platform uses the Core ML encoder.
pub const USES_COREML: bool = cfg!(target_os = "macos");

/// The unpacked Core ML encoder is in place.
pub fn coreml_installed(paths: &Paths) -> bool {
    let dir = paths.models.join(COREML_DIR);
    file_is_at_least(&dir.join("coremldata.bin"), 1) && file_is_at_least(&dir.join("weights").join("weight.bin"), 1)
}

/// Models earlier versions let the user pick. Nothing uses them any more.
pub const LEGACY_FILES: [&str; 3] = ["ggml-small.bin", "ggml-medium.bin", "ggml-large-v3.bin"];

impl ModelSpec {
    /// Downloads smaller than 90% of the published size are rejected.
    pub fn minimum_valid_bytes(&self) -> u64 {
        self.approximate_bytes / 10 * 9
    }

    pub fn path(&self, paths: &Paths) -> PathBuf {
        paths.models.join(self.file_name)
    }

    /// On disk and large enough to be the whole file.
    pub fn is_installed(&self, paths: &Paths) -> bool {
        file_is_at_least(&self.path(paths), self.minimum_valid_bytes())
    }
}

/// Old model files still on disk, and the space removing them frees.
pub fn legacy_models(paths: &Paths) -> (Vec<PathBuf>, u64) {
    let files: Vec<PathBuf> = LEGACY_FILES.iter().map(|f| paths.models.join(f)).filter(|p| p.is_file()).collect();
    let bytes = files.iter().map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
    (files, bytes)
}

/// Deletes the old model files. Returns how many were removed.
pub fn remove_legacy_models(paths: &Paths) -> usize {
    legacy_models(paths).0.iter().filter(|p| std::fs::remove_file(p).is_ok()).count()
}

/// Whether `path` exists and holds at least `minimum` bytes (and at least one).
pub fn file_is_at_least(path: &std::path::Path, minimum: u64) -> bool {
    std::fs::metadata(path).map(|m| m.len() >= minimum.max(1)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_comes_from_its_pinned_commit_with_a_hash() {
        for (spec, commit) in [(DEFAULT_MODEL, WHISPER_CPP_COMMIT), (COREML_ENCODER, WHISPER_CPP_COMMIT), (VAD_MODEL, WHISPER_VAD_COMMIT)] {
            assert!(spec.url.contains(&format!("/resolve/{commit}/")), "{}", spec.url);
            assert!(spec.url.ends_with(spec.file_name), "{}", spec.url);
            assert_eq!(spec.sha256.len(), 64, "{}", spec.title);
            assert!(spec.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
        }
    }
}
