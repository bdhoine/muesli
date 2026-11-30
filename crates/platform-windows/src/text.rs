//! The text on a screenshot (REQUIREMENTS SC11): `Windows.Media.Ocr`, on this PC. It reads the
//! languages whose OCR packs Windows installed with the user's display languages; when none is
//! there the text stays empty. Runs on the engine's background worker.

use muesli_core::ports::{Frame, TextRecognizer};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// The `TextRecognizer` adapter.
pub struct WindowsOcr;

impl TextRecognizer for WindowsOcr {
    fn recognize(&self, frame: &Frame, _languages: &[String]) -> Result<String, String> {
        if frame.width < 2 || frame.height < 2 {
            return Ok(String::new());
        }
        // WinRT on this (background) thread; already done or in another mode is fine too.
        // SAFETY: no pointers; balanced by the thread's end.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else {
            return Ok(String::new()); // no OCR language installed for the user's languages
        };
        let max = OcrEngine::MaxImageDimension().unwrap_or(2600).max(1);
        let frame = fit(frame, max);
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

/// The frame, scaled down (nearest pixel) so neither side exceeds `max`; OCR only needs the text
/// legible, and Windows refuses larger pictures.
fn fit(frame: &Frame, max: u32) -> Frame {
    if frame.width <= max && frame.height <= max {
        return frame.clone();
    }
    let scale = max as f64 / frame.width.max(frame.height) as f64;
    let (w, h) = (((frame.width as f64 * scale) as u32).max(1), ((frame.height as f64 * scale) as u32).max(1));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let sy = ((y as f64 / scale) as u32).min(frame.height - 1);
        for x in 0..w {
            let sx = ((x as f64 / scale) as u32).min(frame.width - 1);
            let i = ((sy * frame.width + sx) * 4) as usize;
            rgba.extend_from_slice(&frame.rgba[i..i + 4]);
        }
    }
    Frame { width: w, height: h, rgba }
}
