//! POC F (docs/ROADMAP.md §3.2): can a framework-drawn text field handle IME (Chinese
//! Pinyin, Japanese, Korean), selection, clipboard and undo on all three OSes, without
//! dropped characters? The window is a GPU-drawn text area (POC A's renderer) driven by
//! `field::Field`; the controlled-input fast path is modelled and stress-tested in
//! `controlled.rs`. Throwaway prototype code, not product code.

// The controlled-input protocol is modelled and stress-tested headlessly; wiring it to a
// real JS engine is Stage 3 work.
#[cfg(test)]
mod controlled;
mod field;

use std::sync::Arc;

use field::{Clipboard, Edit, Field, Ime, MemoryClipboard, Motion};
use poc_a_window::gpu::{GpuWindow, Presented};
use poc_a_window::text::{self, Text};
use vello::Scene;
use vello::kurbo::{Affine, Rect, RoundedRect, Stroke};
use vello::peniko::{Color, Fill};
use vello::util::RenderContext;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, Ime as WIme, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

const MARGIN: f64 = 32.0;
const PAD: f64 = 14.0;
const FIELD_TOP: f64 = 112.0;

/// The OS clipboard through arboard, falling back to memory if it's unavailable.
struct OsClipboard(Option<arboard::Clipboard>, MemoryClipboard);

impl Clipboard for OsClipboard {
    fn get(&mut self) -> Option<String> {
        match &mut self.0 {
            Some(c) => c.get_text().ok(),
            None => self.1.get(),
        }
    }
    fn set(&mut self, text: &str) {
        match &mut self.0 {
            Some(c) => {
                if let Err(e) = c.set_text(text.to_string()) {
                    eprintln!("clipboard: {e}");
                }
            }
            None => self.1.set(text),
        }
    }
}

struct App {
    cx: RenderContext,
    gfx: Option<GpuWindow>,
    field: Field,
    text: Text,
    modifiers: ModifiersState,
    ime_enabled: bool,
}

impl App {
    fn field_width(&self) -> f64 {
        self.gfx.as_ref().map_or(600.0, |g| g.logical_size().0) - 2.0 * MARGIN - 2.0 * PAD
    }

    /// Tells the IME where the caret is, so the candidate window opens next to it.
    fn update_ime_area(&mut self) {
        let Some(g) = &self.gfx else { return };
        let r = self.field.ime_area();
        let (x, y) = (MARGIN + PAD + r.x0, FIELD_TOP + PAD + r.y0);
        g.window.set_ime_cursor_area(
            LogicalPosition::new(x, y),
            LogicalSize::new(r.width().max(1.0), r.height().max(1.0)),
        );
    }

    fn changed(&mut self) {
        self.update_ime_area();
        if let Some(g) = &self.gfx {
            g.window.request_redraw();
        }
    }

    fn render(&mut self) {
        let width = self.field_width();
        self.field.set_width(width as f32);
        let Some(g) = &mut self.gfx else { return };
        let (w, _h) = g.logical_size();
        let col = (w - 2.0 * MARGIN) as f32;
        let mut s = Scene::new();
        s.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(0xf4, 0xf3, 0xef),
            None,
            &Rect::new(0.0, 0.0, w, 4000.0),
        );
        let ink = Color::from_rgb8(0x1d, 0x1d, 0x1f);
        let muted = Color::from_rgb8(0x6e, 0x6e, 0x73);
        let title = self.text.layout(
            "Tallo · POC F: text input",
            26.0,
            700.0,
            ink,
            col,
            parley::Alignment::Start,
        );
        text::draw(&mut s, &title, MARGIN, MARGIN);
        let hint = self.text.layout(
            "Type here. Switch keyboards (Super+Space) to try Chinese, Japanese or Korean. Super+. opens emoji. Ctrl+Z undo, Ctrl+A/C/X/V, Ctrl+←/→ by word.",
            14.0, 400.0, muted, col, parley::Alignment::Start,
        );
        text::draw(&mut s, &hint, MARGIN, MARGIN + 38.0);

        let fh = self.field.height().max(field::FONT_SIZE as f64 * 1.4) + 2.0 * PAD;
        let fh = fh.max(140.0);
        let r = RoundedRect::new(MARGIN, FIELD_TOP, w - MARGIN, FIELD_TOP + fh, 10.0);
        s.fill(Fill::NonZero, Affine::IDENTITY, Color::WHITE, None, &r);
        s.stroke(
            &Stroke::new(2.0),
            Affine::IDENTITY,
            Color::from_rgb8(0x2f, 0x5b, 0xdb),
            None,
            &r,
        );
        self.field.draw(&mut s, MARGIN + PAD, FIELD_TOP + PAD, true);

        // Debug panel for testers: committed text, preedit, and the counts the bridge cares about.
        let committed = self.field.text();
        let info = format!(
            "Committed: {:?}\nComposing: {}\nCharacters: {} · UTF-8 bytes: {} · UTF-16 units: {} · IME {}",
            if committed.len() > 120 {
                format!("{}…", committed.chars().take(120).collect::<String>())
            } else {
                committed.clone()
            },
            self.field
                .preedit()
                .map_or("(none)".to_string(), |p| format!("{p:?}")),
            committed.chars().count(),
            committed.len(),
            committed.encode_utf16().count(),
            if self.ime_enabled { "on" } else { "off" },
        );
        let panel = self
            .text
            .layout(&info, 13.0, 400.0, muted, col, parley::Alignment::Start);
        text::draw(&mut s, &panel, MARGIN, FIELD_TOP + fh + 16.0);

        match g.present(&self.cx, &s) {
            Ok(Presented::Yes | Presented::Skipped) => {}
            Ok(Presented::Reconfigured) => g.window.request_redraw(),
            Err(e) => eprintln!("{e}"),
        }
    }

    /// Maps a key press to an edit, following each platform's main conventions
    /// (Cmd on macOS, Ctrl elsewhere; Alt+arrows for words on macOS).
    fn edit_for(&self, ev: &KeyEvent) -> Option<Edit> {
        if ev.state != ElementState::Pressed {
            return None;
        }
        let m = self.modifiers;
        let mac = cfg!(target_os = "macos");
        let cmd = if mac { m.super_key() } else { m.control_key() };
        let word = if mac { m.alt_key() } else { m.control_key() };
        let extend = m.shift_key();
        let mv = |motion| Some(Edit::Move { motion, extend });
        match &ev.logical_key {
            Key::Named(NamedKey::ArrowLeft) => {
                mv(if word { Motion::WordLeft } else { Motion::Left })
            }
            Key::Named(NamedKey::ArrowRight) => mv(if word {
                Motion::WordRight
            } else {
                Motion::Right
            }),
            Key::Named(NamedKey::ArrowUp) => mv(Motion::Up),
            Key::Named(NamedKey::ArrowDown) => mv(Motion::Down),
            Key::Named(NamedKey::Home) => mv(if cmd {
                Motion::TextStart
            } else {
                Motion::LineStart
            }),
            Key::Named(NamedKey::End) => mv(if cmd {
                Motion::TextEnd
            } else {
                Motion::LineEnd
            }),
            Key::Named(NamedKey::Backspace) => Some(Edit::Backspace { word }),
            Key::Named(NamedKey::Delete) => Some(Edit::Delete { word }),
            Key::Named(NamedKey::Enter) => Some(Edit::Newline),
            Key::Character(c) if cmd => match c.to_lowercase().as_str() {
                "a" => Some(Edit::SelectAll),
                "c" => Some(Edit::Copy),
                "x" => Some(Edit::Cut),
                "v" => Some(Edit::Paste),
                "z" if extend => Some(Edit::Redo),
                "z" => Some(Edit::Undo),
                "y" if !mac => Some(Edit::Redo),
                _ => None,
            },
            _ if m.control_key() || m.alt_key() || m.super_key() => None,
            _ => ev.text.as_ref().map(|t| Edit::Insert(t.to_string())),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Tallo POC F: text input")
            .with_inner_size(LogicalSize::new(820.0, 520.0))
            .with_min_inner_size(LogicalSize::new(360.0, 320.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("could not create window: {e}");
                event_loop.exit();
                return;
            }
        };
        window.set_ime_allowed(true);
        window.set_ime_purpose(winit::window::ImePurpose::Normal);
        match GpuWindow::new(&mut self.cx, window) {
            Ok(g) => {
                self.gfx = Some(g);
                self.changed();
            }
            Err(e) => {
                eprintln!("{e}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let changed = match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                false
            }
            WindowEvent::RedrawRequested => {
                self.render();
                false
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => true,
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                false
            }
            WindowEvent::Ime(ime) => match ime {
                WIme::Enabled => {
                    self.ime_enabled = true;
                    true
                }
                WIme::Preedit(text, cursor) => self.field.ime(Ime::Preedit(text, cursor)),
                WIme::Commit(text) => self.field.ime(Ime::Commit(text)),
                WIme::Disabled => {
                    self.ime_enabled = false;
                    self.field.ime(Ime::Disabled)
                }
            },
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => self.edit_for(&event).is_some_and(|e| self.field.apply(e)),
            _ => false,
        };
        if changed {
            self.changed();
        }
    }
}

fn main() {
    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("could not start the event loop: {e}");
            std::process::exit(1);
        }
    };
    let clipboard = OsClipboard(
        arboard::Clipboard::new()
            .map_err(|e| eprintln!("clipboard unavailable: {e}"))
            .ok(),
        MemoryClipboard::default(),
    );
    let mut app = App {
        cx: RenderContext::new(),
        gfx: None,
        field: Field::new(600.0, Box::new(clipboard)),
        text: Text::new(),
        modifiers: ModifiersState::empty(),
        ime_enabled: false,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("event loop error: {e}");
        std::process::exit(1);
    }
}
