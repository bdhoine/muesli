//! The text on a screenshot (REQUIREMENTS SC11): `Windows.Media.Ocr`, on this PC. It reads the
//! languages whose OCR packs Windows installed with the user's display languages; when none is
//! there the text stays empty. Runs on the engine's background worker.

use muesli_core::ports::{Frame, TextRecognizer};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

/// The `TextRecognizer` adapter.
pub struct WindowsOcr;

impl TextRecognizer for WindowsOcr {
    /// Windows.Media.Ocr gives no confidence.
    fn checks_confidence(&self) -> bool {
        false
    }

    fn recognize(&self, frame: &Frame, _languages: &[String], _words: &[String]) -> Result<String, String> {
        if frame.width < 2 || frame.height < 2 {
            return Ok(String::new());
        }
        com_on_this_thread();
        let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else {
            return Ok(String::new()); // no OCR language installed for the user's languages
        };
        let max = OcrEngine::MaxImageDimension().unwrap_or(2600).max(1);
        let frame = for_ocr(frame, max);
        let bgra: Vec<u8> = frame.rgba.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, _]| [b, g, r, 255]).collect();
        let result = (|| -> windows::core::Result<String> {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&bgra)?;
            let buffer = writer.DetachBuffer()?;
            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, frame.width as i32, frame.height as i32)?;
            let ocr = engine.RecognizeAsync(&bitmap)?.join()?;
            let lines = ocr.Lines()?;
            let mut text = Vec::new();
            for i in 0..lines.Size()? {
                let line = lines.GetAt(i)?.Text()?.to_string();
                if !line.trim().is_empty() {
                    text.push(line.trim().to_string());
                }
            }
            Ok(text.join("\n"))
        })();
        result.map_err(|e| e.message().to_string())
    }
}

/// WinRT on the calling (background) thread: initialised once per thread, released when the
/// thread ends (review N8: it was initialised for every picture and never released).
fn com_on_this_thread() {
    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances the successful CoInitializeEx of this thread.
                unsafe { CoUninitialize() };
            }
        }
    }
    thread_local! {
        // SAFETY: no pointers; already initialised in another mode only means it is not ours to
        // release.
        static COM: Com = Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok());
    }
    COM.with(|_| {});
}

/// Below this long side a picture is enlarged twice for reading: Windows' OCR misses small text
/// (a window's captions, a slide's footnotes) that it reads well at double size.
const SMALL: u32 = 1600;

/// The frame as Windows' OCR reads it best: enlarged twice when small, scaled down when larger
/// than it accepts (`max`), smoothly either way.
fn for_ocr(frame: &Frame, max: u32) -> Frame {
    use image::{imageops, ImageBuffer, Rgba};
    let long = frame.width.max(frame.height);
    let target = if long < SMALL { (long * 2).min(max) } else { long.min(max) };
    let Some(picture) = ImageBuffer::<Rgba<u8>, &[u8]>::from_raw(frame.width, frame.height, &frame.rgba[..]).filter(|_| target != long)
    else {
        return frame.clone();
    };
    let scale = target as f64 / long as f64;
    let (w, h) = (((frame.width as f64 * scale).round() as u32).max(1), ((frame.height as f64 * scale).round() as u32).max(1));
    let filter = if scale > 1.0 { imageops::FilterType::CatmullRom } else { imageops::FilterType::Triangle };
    Frame { width: w, height: h, rgba: imageops::resize(&picture, w, h, filter).into_raw() }
}
