//! POC G (docs/ROADMAP.md §3.2): can screen readers read and operate framework-drawn
//! controls exposed through AccessKit? A window with a button, a live "Count" label, a
//! checkbox, a text field and a list. Everything is drawn by us; nothing is an OS widget.
//!
//! Throwaway prototype code, not product code.

mod font;
mod model;
mod render;

use std::num::NonZeroU32;
use std::rc::Rc;

use accesskit_winit::{Adapter, Event as AccessKitEvent, WindowEvent as AccessKitWindowEvent};
use model::{Key, Model};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

struct Ui {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    adapter: Adapter,
}

struct App {
    proxy: EventLoopProxy<AccessKitEvent>,
    model: Model,
    ui: Option<Ui>,
    modifiers: ModifiersState,
}

impl App {
    fn changed(&mut self) {
        let Some(ui) = &mut self.ui else { return };
        let scale = ui.window.scale_factor();
        let model = &self.model;
        ui.adapter.update_if_active(|| model.tree(scale));
        ui.window.set_title(&model.status());
        ui.window.request_redraw();
    }

    fn paint(&mut self) {
        let Some(ui) = &mut self.ui else { return };
        let size = ui.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        if let Err(e) = ui.surface.resize(w, h) {
            eprintln!("resize failed: {e}");
            return;
        }
        match ui.surface.buffer_mut() {
            Ok(mut buf) => {
                let mut canvas = render::Canvas {
                    px: &mut buf,
                    w: size.width as usize,
                    h: size.height as usize,
                    scale: ui.window.scale_factor(),
                };
                render::paint(&mut canvas, &self.model);
                if let Err(e) = buf.present() {
                    eprintln!("present failed: {e}");
                }
            }
            Err(e) => eprintln!("buffer failed: {e}"),
        }
    }

    fn translate(&self, ev: &KeyEvent) -> Option<Key> {
        if ev.state != ElementState::Pressed {
            return None;
        }
        Some(match &ev.logical_key {
            WKey::Named(NamedKey::Tab) => Key::Tab {
                shift: self.modifiers.shift_key(),
            },
            WKey::Named(NamedKey::Enter) => Key::Activate,
            WKey::Named(NamedKey::Space) if self.model.focus != model::Focus::TextField => {
                Key::Activate
            }
            WKey::Named(NamedKey::ArrowUp) => Key::Up,
            WKey::Named(NamedKey::ArrowDown) => Key::Down,
            WKey::Named(NamedKey::Home) => Key::Home,
            WKey::Named(NamedKey::End) => Key::End,
            WKey::Named(NamedKey::Backspace) => Key::Backspace,
            _ if self.modifiers.control_key()
                || self.modifiers.alt_key()
                || self.modifiers.super_key() =>
            {
                return None;
            }
            _ => Key::Text(ev.text.as_ref()?.to_string()),
        })
    }
}

impl ApplicationHandler<AccessKitEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.ui.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(self.model.status())
            .with_inner_size(LogicalSize::new(model::WIDTH, model::HEIGHT))
            .with_resizable(false)
            // AccessKit requires the adapter to exist before the window is first shown.
            .with_visible(false);
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                eprintln!("could not create window: {e}");
                event_loop.exit();
                return;
            }
        };
        let adapter = Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        let surface = softbuffer::Context::new(window.clone())
            .and_then(|ctx| softbuffer::Surface::new(&ctx, window.clone()));
        let surface = match surface {
            Ok(s) => s,
            Err(e) => {
                eprintln!("could not create drawing surface: {e}");
                event_loop.exit();
                return;
            }
        };
        window.set_visible(true);
        window.set_ime_allowed(true);
        self.ui = Some(Ui {
            window,
            surface,
            adapter,
        });
        self.changed();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(ui) = &mut self.ui {
            ui.adapter.process_event(&ui.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => {
                // Committed IME text (e.g. Pinyin → 李) arrives here, not as key events.
                let changed = self.model.key(Key::Text(text));
                if changed {
                    self.changed();
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                if let Some(key) = self.translate(&event)
                    && self.model.key(key)
                {
                    self.changed();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Resized(_) => self.changed(),
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AccessKitEvent) {
        match event.window_event {
            AccessKitWindowEvent::InitialTreeRequested => {
                if let Some(ui) = &mut self.ui {
                    let scale = ui.window.scale_factor();
                    let model = &self.model;
                    ui.adapter.update_if_active(|| model.tree(scale));
                }
            }
            AccessKitWindowEvent::ActionRequested(req) => {
                if self.model.action(&req) {
                    self.changed();
                }
            }
            AccessKitWindowEvent::AccessibilityDeactivated => {}
        }
    }
}

fn main() {
    let event_loop = match EventLoop::<AccessKitEvent>::with_user_event().build() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("could not start the event loop: {e}");
            std::process::exit(1);
        }
    };
    let mut app = App {
        proxy: event_loop.create_proxy(),
        model: Model::default(),
        ui: None,
        modifiers: ModifiersState::empty(),
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("event loop error: {e}");
        std::process::exit(1);
    }
}
