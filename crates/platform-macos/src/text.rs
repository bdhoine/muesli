//! The text on a screenshot (REQUIREMENTS SC11): Vision's `VNRecognizeTextRequest`, on this Mac.
//! Needs no permission; runs on the engine's background worker.

use muesli_core::ports::{Frame, TextRecognizer};
use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
};
use objc2_foundation::{NSArray, NSDictionary, NSString};
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};

/// The `TextRecognizer` adapter.
pub struct VisionText;

/// Lines Vision is less sure of than this are left out.
const MIN_CONFIDENCE: f32 = 0.5;

impl TextRecognizer for VisionText {
    fn checks_confidence(&self) -> bool {
        true
    }

    fn recognize(&self, frame: &Frame, languages: &[String], words: &[String]) -> Result<String, String> {
        if frame.width < 2 || frame.height < 2 {
            return Ok(String::new());
        }
        objc2::rc::autoreleasepool(|_| {
            let image = cg_image(frame)?;
            let request = VNRecognizeTextRequest::new();
            request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
            request.setUsesLanguageCorrection(true);
            // Names and terms to expect: language correction leans towards them (LocalVQE, not Local VQE).
            if !words.is_empty() {
                let words: Vec<Retained<NSString>> = words.iter().map(|w| NSString::from_str(w)).collect();
                request.setCustomWords(&NSArray::from_retained_slice(&words));
            }
            let wanted = supported(&request, languages);
            if wanted.is_empty() {
                request.setAutomaticallyDetectsLanguage(true);
            } else {
                let wanted: Vec<Retained<NSString>> = wanted.iter().map(|l| NSString::from_str(l)).collect();
                request.setRecognitionLanguages(&NSArray::from_retained_slice(&wanted));
            }
            let handler =
                unsafe { VNImageRequestHandler::initWithCGImage_options(VNImageRequestHandler::alloc(), &image, &NSDictionary::new()) };
            let requests: Retained<NSArray<VNRequest>> = NSArray::from_slice(&[&**request]);
            handler.performRequests_error(&requests).map_err(|e| e.localizedDescription().to_string())?;

            // Top to bottom (Vision's origin is the lower left), then left to right.
            let mut lines: Vec<(f64, f64, String)> = request
                .results()
                .map(|results| {
                    results
                        .iter()
                        .filter_map(|o| {
                            let best = o.topCandidates(1).firstObject()?;
                            if best.confidence() < MIN_CONFIDENCE {
                                return None; // a guess: no help to anyone, and a wrong word for Whisper
                            }
                            let bounds = unsafe { o.boundingBox() };
                            Some((bounds.origin.y + bounds.size.height, bounds.origin.x, best.string().to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            lines.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
            Ok(lines.into_iter().map(|(_, _, t)| t.trim().to_string()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n"))
        })
    }
}

/// Vision's own codes ("en-US", "nl-NL") for the user's languages ("en", "nl") it supports.
fn supported(request: &VNRecognizeTextRequest, languages: &[String]) -> Vec<String> {
    let known: Vec<String> = unsafe { request.supportedRecognitionLanguagesAndReturnError() }
        .map(|list| list.iter().map(|l| l.to_string()).collect())
        .unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for lang in languages {
        let lang = lang.to_lowercase();
        if let Some(code) = known.iter().find(|k| {
            let k = k.to_lowercase();
            k == lang || k.split(['-', '_']).next() == Some(lang.as_str())
        }) {
            if !out.contains(code) {
                out.push(code.clone());
            }
        }
    }
    out
}

/// The frame as a CGImage (RGBA, no alpha).
fn cg_image(frame: &Frame) -> Result<objc2_core_foundation::CFRetained<CGImage>, String> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let mut pixels = frame.rgba.clone();
    let space = CGColorSpace::new_device_rgb().ok_or("No RGB colour space.")?;
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            CGImageAlphaInfo::NoneSkipLast.0 | CGImageByteOrderInfo::Order32Big.0,
        )
    }
    .ok_or("Could not read the screenshot.")?;
    // The image copies the pixels, so `pixels` may go after this.
    CGBitmapContextCreateImage(Some(&context)).ok_or_else(|| "Could not read the screenshot.".to_string())
}
