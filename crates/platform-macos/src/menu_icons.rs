//! SF Symbols and second lines on the items of the menu bar menu, as macOS's own menus have them.
//!
//! Tauri's menus (muda) can only show colour images, which stay black in dark mode, and have no
//! subtitles; the tray also hands macOS its menu only while it is open. So both are added when a
//! menu starts tracking (`NSMenuDidBeginTrackingNotification`), matched by position and title
//! (several recent transcripts can share a title). Symbols
//! are template images: macOS tints them for light, dark and the highlighted row. The item with a
//! start time gets how long transcribing has run, and a timer in the run loop's common modes (so
//! it fires while the menu tracks the mouse) updates that subtitle every second until the menu
//! closes (`NSMenuDidEndTrackingNotification`). Only the subtitle changes: the menu is not
//! rebuilt, so it stays open and usable.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::{Mutex, Once};

use block2::RcBlock;
use chrono::{DateTime, Utc};
use muesli_core::store::elapsed;
use objc2::rc::Retained;
use objc2::Message;
use objc2_app_kit::{NSImage, NSMenu, NSMenuDidBeginTrackingNotification, NSMenuDidEndTrackingNotification, NSMenuItem};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};

/// What one menu item gets.
#[derive(Debug, Clone, Default)]
pub struct Extras {
    pub symbol: Option<&'static str>,
    pub subtitle: Option<String>,
    /// Adds " · 12:07", the time since then, to the subtitle.
    pub since: Option<DateTime<Utc>>,
}

/// One menu item: its title and its extras.
pub type Item = (String, Option<Extras>);

/// Every item of the menu shown now, in order.
static ITEMS: Mutex<Option<Vec<Item>>> = Mutex::new(None);

/// Sets the extras for the menu's items and starts watching menus. Other menus, whose items do
/// not line up with these, are left alone.
pub fn set(items: Vec<Item>) {
    *ITEMS.lock().unwrap() = Some(items);
    watch();
}

/// The open menu whose clock is ticking, and its timer. Main thread only (menus live there).
struct Ticking {
    menu: Retained<NSMenu>,
    timer: Retained<NSTimer>,
}

thread_local! {
    static TICKING: RefCell<Option<Ticking>> = const { RefCell::new(None) };
}

fn watch() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: AppKit's notification names are immutable statics.
        observe(unsafe { NSMenuDidBeginTrackingNotification }, decorate);
        observe(unsafe { NSMenuDidEndTrackingNotification }, stop_ticking);
    });
}

/// Calls `then` with the menu of every `name` notification, for the app's lifetime.
fn observe(name: &'static NSString, then: fn(&NSMenu)) {
    let block = RcBlock::new(move |note: NonNull<NSNotification>| {
        // SAFETY: AppKit passes a valid notification.
        let note = unsafe { note.as_ref() };
        if let Some(menu) = note.object().and_then(|o| o.downcast::<NSMenu>().ok()) {
            then(&menu);
        }
    });
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: the block lives as long as the observer; both are kept for the app's lifetime.
    let observer = unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) };
    std::mem::forget(observer);
    std::mem::forget(block);
}

/// The item's second line now: its detail, the running clock, or both.
fn subtitle(extras: &Extras) -> Option<String> {
    let running = extras.since.map(|t| elapsed((Utc::now() - t).num_seconds()));
    match (&extras.subtitle, running) {
        (Some(text), Some(clock)) => Some(format!("{text} · {clock}")),
        (Some(text), None) => Some(text.clone()),
        (None, Some(clock)) => Some(clock),
        (None, None) => None,
    }
}

/// Updates the clocks of `live` every second while `menu` is open.
fn start_ticking(menu: &NSMenu, live: Vec<(Retained<NSMenuItem>, Extras)>) {
    stop_ticking(menu);
    let block = RcBlock::new(move |_: NonNull<NSTimer>| {
        for (item, extras) in &live {
            if let Some(text) = subtitle(extras) {
                item.setSubtitle(Some(&NSString::from_str(&text)));
            }
        }
    });
    // SAFETY: the timer keeps the block; it runs on the main run loop, where the items live.
    let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(1.0, true, &block) };
    // SAFETY: the common modes include the menu's event tracking mode.
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    TICKING.with(|t| *t.borrow_mut() = Some(Ticking { menu: menu.retain(), timer }));
}

/// Stops the clock when its menu closes (or before another starts). Other menus are left alone.
fn stop_ticking(menu: &NSMenu) {
    TICKING.with(|t| {
        let mut t = t.borrow_mut();
        if t.as_ref().is_some_and(|x| std::ptr::eq(&*x.menu, menu)) {
            if let Some(x) = t.take() {
                x.timer.invalidate();
            }
        }
    });
}

fn decorate(menu: &NSMenu) {
    let Ok(guard) = ITEMS.lock() else { return };
    let Some(items) = guard.as_ref() else { return };
    let shown = menu.itemArray();
    if shown.count() != items.len() {
        return;
    }
    let lines_up = shown.iter().zip(items.iter()).all(|(item, (title, extras))| extras.is_none() || item.title().to_string() == *title);
    if !lines_up {
        return;
    }
    let mut live = Vec::new();
    for (item, (_, extras)) in shown.iter().zip(items.iter()) {
        let Some(extras) = extras else { continue };
        if let Some(name) = extras.symbol {
            if item.image().is_none() {
                if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None) {
                    item.setImage(Some(&image));
                }
            }
        }
        if let Some(text) = subtitle(extras) {
            item.setSubtitle(Some(&NSString::from_str(&text)));
        }
        if extras.since.is_some() {
            live.push((item.clone(), extras.clone()));
        }
    }
    drop(guard);
    if !live.is_empty() {
        start_ticking(menu, live);
    }
}
