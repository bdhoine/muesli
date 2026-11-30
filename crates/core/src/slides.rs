//! New slides (REQUIREMENTS SC6). While a call is transcribed with automatic screenshots on, the
//! engine looks at the shared content once a second as a small grey picture (a [`Thumb`], kept in
//! memory only) and asks the [`SlideWatcher`] whether to keep a full screenshot now.
//!
//! A slide is a picture that changes all at once and then stays still; a video, a scroll or a
//! live demo keeps changing. So a screenshot is kept when the picture has been still for
//! [`STILL_FOR`] and differs from every screenshot of the last minute, at most once per
//! [`MIN_GAP`]. Parts that keep changing (the video tiles beside shared content, a clock) are left
//! out of both checks: the picture is split into a grid, and a cell that changed in most of the
//! last [`HISTORY`] samples does not count.

use std::collections::VecDeque;

use crate::ports::Frame;

/// The size of a [`Thumb`]: 16 × 9 cells of 4 × 4 pixels.
pub const THUMB_WIDTH: usize = 64;
pub const THUMB_HEIGHT: usize = 36;
const CELL: usize = 4;
const COLUMNS: usize = THUMB_WIDTH / CELL;
const ROWS: usize = THUMB_HEIGHT / CELL;

/// How long the picture must stay still, in seconds.
pub const STILL_FOR: f64 = 2.0;
/// The least time between two automatic screenshots, in seconds; slides clicked through faster
/// are merged (the one still on screen when the time is up is kept).
pub const MIN_GAP: f64 = 5.0;
/// How many samples (one a second) decide which cells keep changing.
pub const HISTORY: usize = 10;
/// A screenshot is not kept again when it matches one kept this many seconds before.
pub const REMEMBER_FOR: f64 = 60.0;

/// A cell changed when its pixels moved this much on average (0–255).
const CELL_CHANGED: f64 = 6.0;
/// A cell differs from a kept screenshot when its pixels differ this much on average.
const CELL_DIFFERS: f64 = 12.0;
/// A cell that changed in more than this share of the history keeps changing.
const VOLATILE: f64 = 0.5;
/// A new slide differs from a kept one in at least this share of the steady cells.
const NEW_SLIDE: f64 = 0.04;
/// With fewer steady cells than this share (a video, a grid of cameras), nothing is kept.
const MIN_STEADY: f64 = 0.3;
/// A picture whose pixels differ less than this (standard deviation, 0–255) is one colour:
/// protected content that came out black, an empty screen.
const BLANK: f64 = 3.0;

/// A small grey copy of a picture, for comparing; never written anywhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Thumb {
    pixels: Vec<u8>,
}

impl Thumb {
    /// Shrinks a frame to [`THUMB_WIDTH`] × [`THUMB_HEIGHT`] grey pixels, averaging each area.
    pub fn of(frame: &Frame) -> Self {
        let (w, h) = (frame.width as usize, frame.height as usize);
        let mut pixels = vec![0u8; THUMB_WIDTH * THUMB_HEIGHT];
        if w == 0 || h == 0 || frame.rgba.len() < w * h * 4 {
            return Self { pixels };
        }
        for ty in 0..THUMB_HEIGHT {
            let (y0, y1) = (ty * h / THUMB_HEIGHT, ((ty + 1) * h / THUMB_HEIGHT).max(ty * h / THUMB_HEIGHT + 1).min(h));
            for tx in 0..THUMB_WIDTH {
                let (x0, x1) = (tx * w / THUMB_WIDTH, ((tx + 1) * w / THUMB_WIDTH).max(tx * w / THUMB_WIDTH + 1).min(w));
                // At most 8 × 8 samples per area: plenty for an average, cheap for a 4K screen.
                let (sy, sx) = (((y1 - y0) / 8).max(1), ((x1 - x0) / 8).max(1));
                let (mut sum, mut n) = (0u64, 0u64);
                for y in (y0..y1).step_by(sy) {
                    for x in (x0..x1).step_by(sx) {
                        let i = (y * w + x) * 4;
                        let (r, g, b) = (frame.rgba[i] as u64, frame.rgba[i + 1] as u64, frame.rgba[i + 2] as u64);
                        sum += (r * 299 + g * 587 + b * 114) / 1000;
                        n += 1;
                    }
                }
                pixels[ty * THUMB_WIDTH + tx] = (sum / n.max(1)) as u8;
            }
        }
        Self { pixels }
    }

    /// The picture is (almost) a single colour: nothing worth keeping.
    pub fn is_blank(&self) -> bool {
        let n = self.pixels.len() as f64;
        let mean = self.pixels.iter().map(|&p| p as f64).sum::<f64>() / n;
        let var = self.pixels.iter().map(|&p| (p as f64 - mean).powi(2)).sum::<f64>() / n;
        var.sqrt() < BLANK
    }

    /// The average difference of each cell's pixels, row by row.
    fn cell_differences(&self, other: &Thumb) -> [f64; COLUMNS * ROWS] {
        let mut out = [0.0; COLUMNS * ROWS];
        for (c, cell) in out.iter_mut().enumerate() {
            let (cx, cy) = (c % COLUMNS * CELL, c / COLUMNS * CELL);
            let mut sum = 0u32;
            for y in cy..cy + CELL {
                for x in cx..cx + CELL {
                    let i = y * THUMB_WIDTH + x;
                    sum += self.pixels[i].abs_diff(other.pixels[i]) as u32;
                }
            }
            *cell = sum as f64 / (CELL * CELL) as f64;
        }
        out
    }

    /// A thumb from grey pixels, for tests.
    pub fn from_pixels(pixels: Vec<u8>) -> Self {
        assert_eq!(pixels.len(), THUMB_WIDTH * THUMB_HEIGHT);
        Self { pixels }
    }
}

/// Decides, one sample at a time, when a new slide is on screen. One per meeting.
#[derive(Debug, Default)]
pub struct SlideWatcher {
    previous: Option<Thumb>,
    /// For each sample, which cells changed since the one before.
    changes: VecDeque<[bool; COLUMNS * ROWS]>,
    /// When a steady cell last changed.
    last_change: Option<f64>,
    /// The screenshots kept, with when, for "already kept".
    kept: VecDeque<(f64, Thumb)>,
    last_kept: Option<f64>,
}

impl SlideWatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// What is captured changed (someone else started sharing): forget how the old one moved,
    /// keep what was kept.
    pub fn restart(&mut self) {
        self.previous = None;
        self.changes.clear();
        self.last_change = None;
    }

    /// The cells that keep changing: changed in most of the samples so far (up to [`HISTORY`]).
    fn volatile(&self) -> [bool; COLUMNS * ROWS] {
        let mut out = [false; COLUMNS * ROWS];
        if self.changes.is_empty() {
            return out;
        }
        for (c, v) in out.iter_mut().enumerate() {
            let changed = self.changes.iter().filter(|s| s[c]).count();
            *v = changed as f64 / self.changes.len() as f64 > VOLATILE;
        }
        out
    }

    /// One sample, `at` seconds into the meeting. True: keep a screenshot of this picture now.
    pub fn sample(&mut self, at: f64, thumb: Thumb) -> bool {
        let Some(previous) = self.previous.replace(thumb.clone()) else {
            self.last_change = Some(at);
            return false;
        };
        let differences = thumb.cell_differences(&previous);
        let mut changed = [false; COLUMNS * ROWS];
        for (c, d) in differences.iter().enumerate() {
            changed[c] = *d > CELL_CHANGED;
        }
        self.changes.push_back(changed);
        while self.changes.len() > HISTORY {
            self.changes.pop_front();
        }
        let volatile = self.volatile();
        let steady: Vec<usize> = (0..COLUMNS * ROWS).filter(|&c| !volatile[c]).collect();
        if steady.iter().any(|&c| changed[c]) {
            self.last_change = Some(at);
        }
        self.kept.retain(|(when, _)| at - when <= REMEMBER_FOR);

        let still = self.last_change.is_some_and(|t| at - t >= STILL_FOR);
        let enough = steady.len() as f64 >= MIN_STEADY * (COLUMNS * ROWS) as f64;
        let waited = self.last_kept.is_none_or(|t| at - t >= MIN_GAP);
        if !still || !enough || !waited || thumb.is_blank() {
            return false;
        }
        let new = self.kept.iter().all(|(_, kept)| {
            let d = thumb.cell_differences(kept);
            let differing = steady.iter().filter(|&&c| d[c] > CELL_DIFFERS).count();
            differing as f64 >= NEW_SLIDE * steady.len() as f64
        });
        if new {
            self.kept.push_back((at, thumb));
            self.last_kept = Some(at);
        }
        new
    }

    /// A screenshot was taken by hand: it counts as kept (a slide already taken by hand is not
    /// taken again), but does not hold back the next automatic one (SC7).
    pub fn kept_by_hand(&mut self, at: f64, thumb: Thumb) {
        self.kept.push_back((at, thumb));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A "slide": a light background with dark bars whose positions depend on `n`.
    fn slide(n: u32) -> Vec<u8> {
        let mut p = vec![235u8; THUMB_WIDTH * THUMB_HEIGHT];
        for bar in 0..4u32 {
            let y = (4 + bar * 7 + n % 3) as usize;
            let len = 20 + ((n * 13 + bar * 7) % 36) as usize;
            for x in 6..6 + len {
                for dy in 0..3 {
                    p[(y + dy) * THUMB_WIDTH + x] = 40;
                }
            }
        }
        p
    }

    /// Noise in the right quarter: a video tile that never stops.
    fn with_video(mut p: Vec<u8>, t: u32) -> Vec<u8> {
        for y in 0..THUMB_HEIGHT {
            for x in 48..THUMB_WIDTH {
                p[y * THUMB_WIDTH + x] = ((x as u32 * 31 + y as u32 * 17 + t * 97) % 251) as u8;
            }
        }
        p
    }

    /// Feeds one sample a second from `from`, returns the seconds at which a screenshot was kept.
    fn run(w: &mut SlideWatcher, from: u32, frames: impl IntoIterator<Item = Vec<u8>>) -> Vec<u32> {
        let mut kept = Vec::new();
        for (i, p) in frames.into_iter().enumerate() {
            let at = from + i as u32;
            if w.sample(at as f64, Thumb::from_pixels(p)) {
                kept.push(at);
            }
        }
        kept
    }

    #[test]
    fn a_slide_is_kept_once_it_has_been_still_for_two_seconds() {
        let mut w = SlideWatcher::new();
        assert_eq!(run(&mut w, 0, (0..10).map(|_| slide(1))), [2]);
    }

    #[test]
    fn each_new_slide_is_kept_once() {
        let mut w = SlideWatcher::new();
        let frames = (0..30).map(|t| slide(t / 10)); // three slides, ten seconds each
        assert_eq!(run(&mut w, 0, frames), [2, 12, 22]);
    }

    #[test]
    fn slides_clicked_through_quickly_are_merged() {
        let mut w = SlideWatcher::new();
        // Slide 0 for 4 s, then 1, 2 and 3 for 3 s each, then 4 stays.
        let frames: Vec<Vec<u8>> = (0..30).map(|t| slide(if t < 4 { 0 } else { ((t - 4) / 3 + 1).min(4) })).collect();
        let kept = run(&mut w, 0, frames);
        assert_eq!(kept[0], 2);
        for pair in kept.windows(2) {
            assert!(pair[1] - pair[0] >= MIN_GAP as u32, "{kept:?}");
        }
        assert!(kept.len() < 5, "five slides merged into fewer screenshots: {kept:?}");
    }

    #[test]
    fn going_back_to_a_slide_within_a_minute_keeps_nothing_new() {
        let mut w = SlideWatcher::new();
        let frames = (0..40).map(|t| slide(if (10..20).contains(&t) { 2 } else { 1 }));
        assert_eq!(run(&mut w, 0, frames), [2, 12]);
    }

    #[test]
    fn video_beside_the_slide_does_not_count() {
        let mut w = SlideWatcher::new();
        let frames = (0..25).map(|t| with_video(slide(t / 12), t));
        assert_eq!(run(&mut w, 0, frames), [2, 14]);
    }

    #[test]
    fn a_video_on_the_whole_screen_is_never_kept() {
        let mut w = SlideWatcher::new();
        let frames = (0..30).map(|t| {
            let mut p = vec![0u8; THUMB_WIDTH * THUMB_HEIGHT];
            for (i, x) in p.iter_mut().enumerate() {
                *x = ((i as u32 * 7 + t * 131) % 253) as u8;
            }
            p
        });
        assert_eq!(run(&mut w, 0, frames), Vec::<u32>::new());
    }

    #[test]
    fn a_black_picture_is_never_kept() {
        let mut w = SlideWatcher::new();
        assert_eq!(run(&mut w, 0, (0..10).map(|_| vec![2u8; THUMB_WIDTH * THUMB_HEIGHT])), Vec::<u32>::new());
        assert!(Thumb::from_pixels(vec![0; THUMB_WIDTH * THUMB_HEIGHT]).is_blank());
        assert!(!Thumb::from_pixels(slide(1)).is_blank());
    }

    #[test]
    fn a_slide_taken_by_hand_is_not_taken_again() {
        let mut w = SlideWatcher::new();
        w.kept_by_hand(0.0, Thumb::from_pixels(slide(5)));
        assert_eq!(run(&mut w, 0, (0..10).map(|_| slide(5))), Vec::<u32>::new());
    }

    #[test]
    fn a_thumb_averages_the_frame() {
        let (w, h) = (640u32, 360u32);
        let mut rgba = vec![255u8; (w * h * 4) as usize];
        for y in 0..h / 2 {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        let t = Thumb::of(&Frame { width: w, height: h, rgba });
        assert_eq!(t.pixels[0], 0);
        assert_eq!(t.pixels[THUMB_WIDTH * THUMB_HEIGHT - 1], 255);
        assert!(!t.is_blank());
    }
}
