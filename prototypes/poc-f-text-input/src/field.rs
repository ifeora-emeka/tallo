//! The text-editing core for POC F, independent of any window: a multi-line text area on
//! Parley's `PlainEditor` (caret, selection, IME composition, cluster-aware deletion), plus
//! undo/redo and a pluggable clipboard. Fed by `Edit` and `Ime` values, so tests can replay
//! exactly what an input method sends.

use parley::{FontContext, LayoutContext, PlainEditor};
use poc_a_window::text::Brush;
use vello::Scene;
use vello::kurbo::{Affine, Rect};
use vello::peniko::{Color, Fill};

/// What the keyboard asked for, already mapped from platform keys (see main.rs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Move { motion: Motion, extend: bool },
    Backspace { word: bool },
    Delete { word: bool },
    Insert(String),
    Newline,
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    LineStart,
    LineEnd,
    TextStart,
    TextEnd,
}

/// What the input method sent (mirrors winit's `Ime` events).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ime {
    /// Composition in progress: preedit text and the cursor/selection inside it (byte offsets).
    Preedit(String, Option<(usize, usize)>),
    /// Final text to insert.
    Commit(String),
    /// The IME was turned off; any preedit is discarded.
    Disabled,
}

pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);
}

/// In-memory clipboard for tests, and the fallback when the OS clipboard is unavailable.
#[derive(Default)]
pub struct MemoryClipboard(pub Option<String>);

impl Clipboard for MemoryClipboard {
    fn get(&mut self) -> Option<String> {
        self.0.clone()
    }
    fn set(&mut self, text: &str) {
        self.0 = Some(text.to_string());
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    text: String,
    anchor: usize,
    focus: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Typing,
    Deleting,
    Other,
}

pub struct Field {
    editor: PlainEditor<Brush>,
    fonts: FontContext,
    layouts: LayoutContext<Brush>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    group: Option<Group>,
    clipboard: Box<dyn Clipboard>,
}

pub const FONT_SIZE: f32 = 22.0;

impl Field {
    pub fn new(width: f32, clipboard: Box<dyn Clipboard>) -> Self {
        let mut editor = PlainEditor::new(FONT_SIZE);
        editor.set_width(Some(width));
        let styles = editor.edit_styles();
        styles.insert(parley::StyleProperty::Brush(Brush(Color::from_rgb8(
            0x1d, 0x1d, 0x1f,
        ))));
        styles.insert(parley::StyleProperty::LineHeight(
            parley::LineHeight::FontSizeRelative(1.4),
        ));
        Self {
            editor,
            fonts: FontContext::new(),
            layouts: LayoutContext::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            group: None,
            clipboard,
        }
    }

    /// Committed text, without any in-progress IME preedit.
    pub fn text(&self) -> String {
        self.editor.text().to_string()
    }

    /// Text as displayed, including the preedit.
    #[cfg(test)]
    pub fn raw_text(&self) -> &str {
        self.editor.raw_text()
    }

    pub fn preedit(&self) -> Option<&str> {
        self.editor
            .raw_compose()
            .clone()
            .map(|r| &self.editor.raw_text()[r])
    }

    pub fn is_composing(&self) -> bool {
        self.editor.is_composing()
    }

    /// Selection as byte offsets (anchor, focus) into the committed text.
    pub fn selection(&self) -> (usize, usize) {
        let s = self.editor.raw_selection();
        (s.anchor().index(), s.focus().index())
    }

    pub fn set_width(&mut self, width: f32) {
        self.editor.set_width(Some(width));
    }

    fn snapshot(&self) -> Snapshot {
        let (anchor, focus) = self.selection();
        Snapshot {
            text: self.text(),
            anchor,
            focus,
        }
    }

    fn restore(&mut self, s: &Snapshot) {
        let mut d = self.editor.driver(&mut self.fonts, &mut self.layouts);
        d.editor.set_text(&s.text);
        d.select_byte_range(s.anchor, s.focus);
    }

    /// Records an undo point before a text change, coalescing runs of typing or deleting.
    fn begin(&mut self, group: Group) {
        if self.group != Some(group) || group == Group::Other {
            self.undo.push(self.snapshot());
            if self.undo.len() > 500 {
                self.undo.remove(0);
            }
        }
        self.group = Some(group);
        self.redo.clear();
    }

    /// Applies a keyboard edit. Returns true if anything visible changed.
    /// While the IME is composing, it owns the keyboard and edits are ignored.
    pub fn apply(&mut self, edit: Edit) -> bool {
        if self.is_composing() {
            return false;
        }
        let before = (self.text(), self.selection());
        match edit {
            Edit::Undo => return self.undo_redo(true),
            Edit::Redo => return self.undo_redo(false),
            Edit::Copy => {
                if let Some(t) = self.editor.selected_text() {
                    let t = t.to_string();
                    self.clipboard.set(&t);
                }
                return false;
            }
            Edit::Insert(ref s) if s.is_empty() => return false,
            Edit::Insert(ref s) => {
                // A space ends the typing group so undo works word by word.
                self.begin(if s.chars().all(char::is_whitespace) {
                    Group::Other
                } else {
                    Group::Typing
                });
            }
            Edit::Newline | Edit::Cut | Edit::Paste => self.begin(Group::Other),
            Edit::Backspace { .. } | Edit::Delete { .. } => self.begin(Group::Deleting),
            Edit::Move { .. } | Edit::SelectAll => self.group = None,
        }
        let paste = matches!(edit, Edit::Paste)
            .then(|| self.clipboard.get())
            .flatten();
        let cut = matches!(edit, Edit::Cut)
            .then(|| self.editor.selected_text().map(str::to_string))
            .flatten();
        let mut d = self.editor.driver(&mut self.fonts, &mut self.layouts);
        match edit {
            Edit::Insert(s) => d.insert_or_replace_selection(&s),
            Edit::Newline => d.insert_or_replace_selection("\n"),
            Edit::Backspace { word: false } => d.backdelete(),
            Edit::Backspace { word: true } => d.backdelete_word(),
            Edit::Delete { word: false } => d.delete(),
            Edit::Delete { word: true } => d.delete_word(),
            Edit::SelectAll => d.select_all(),
            Edit::Paste => {
                if let Some(p) = &paste {
                    d.insert_or_replace_selection(p);
                }
            }
            Edit::Cut => {
                if cut.is_some() {
                    d.delete_selection();
                }
            }
            Edit::Move { motion, extend } => match (motion, extend) {
                (Motion::Left, false) => d.move_left(),
                (Motion::Left, true) => d.select_left(),
                (Motion::Right, false) => d.move_right(),
                (Motion::Right, true) => d.select_right(),
                (Motion::WordLeft, false) => d.move_word_left(),
                (Motion::WordLeft, true) => d.select_word_left(),
                (Motion::WordRight, false) => d.move_word_right(),
                (Motion::WordRight, true) => d.select_word_right(),
                (Motion::Up, false) => d.move_up(),
                (Motion::Up, true) => d.select_up(),
                (Motion::Down, false) => d.move_down(),
                (Motion::Down, true) => d.select_down(),
                (Motion::LineStart, false) => d.move_to_line_start(),
                (Motion::LineStart, true) => d.select_to_line_start(),
                (Motion::LineEnd, false) => d.move_to_line_end(),
                (Motion::LineEnd, true) => d.select_to_line_end(),
                (Motion::TextStart, false) => d.move_to_text_start(),
                (Motion::TextStart, true) => d.select_to_text_start(),
                (Motion::TextEnd, false) => d.move_to_text_end(),
                (Motion::TextEnd, true) => d.select_to_text_end(),
            },
            Edit::Copy | Edit::Undo | Edit::Redo => {}
        }
        if let Some(c) = cut {
            self.clipboard.set(&c);
        }
        let changed = (self.text(), self.selection()) != before;
        if !changed && self.undo.last().is_some_and(|s| s.text == before.0) && self.group.is_some()
        {
            // Nothing changed (e.g. backspace at start): drop the undo point we just pushed.
            if matches!(self.group, Some(Group::Other)) {
                self.undo.pop();
            }
        }
        changed
    }

    fn undo_redo(&mut self, undo: bool) -> bool {
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(s) = from.pop() else { return false };
        let now = {
            let (anchor, focus) = {
                let sel = self.editor.raw_selection();
                (sel.anchor().index(), sel.focus().index())
            };
            Snapshot {
                text: self.editor.text().to_string(),
                anchor,
                focus,
            }
        };
        to.push(now);
        self.restore(&s);
        self.group = None;
        true
    }

    /// Applies an input-method event (wiring as in Parley's own editor example).
    pub fn ime(&mut self, ev: Ime) -> bool {
        match ev {
            Ime::Preedit(text, cursor) => {
                if !self.is_composing() && !text.is_empty() {
                    self.begin(Group::Other);
                }
                let mut d = self.editor.driver(&mut self.fonts, &mut self.layouts);
                if text.is_empty() {
                    d.clear_compose();
                } else {
                    d.set_compose(&text, cursor);
                }
            }
            Ime::Commit(text) => {
                let mut d = self.editor.driver(&mut self.fonts, &mut self.layouts);
                d.clear_compose();
                if !text.is_empty() {
                    d.insert_or_replace_selection(&text);
                }
                self.group = None;
            }
            Ime::Disabled => {
                let mut d = self.editor.driver(&mut self.fonts, &mut self.layouts);
                d.clear_compose();
            }
        }
        true
    }

    /// Where the IME candidate window should appear, in field-local logical pixels.
    pub fn ime_area(&mut self) -> Rect {
        self.editor
            .refresh_layout(&mut self.fonts, &mut self.layouts);
        let b = self.editor.ime_cursor_area();
        Rect::new(b.x0, b.y0, b.x1, b.y1)
    }

    pub fn height(&mut self) -> f64 {
        self.editor
            .refresh_layout(&mut self.fonts, &mut self.layouts);
        self.editor.try_layout().map_or(0.0, |l| l.height() as f64)
    }

    /// Draws selection, text, preedit underline and caret at `(x, y)`.
    pub fn draw(&mut self, scene: &mut Scene, x: f64, y: f64, focused: bool) {
        self.editor
            .refresh_layout(&mut self.fonts, &mut self.layouts);
        let at = Affine::translate((x, y));
        let selection = Color::from_rgba8(0x2f, 0x5b, 0xdb, 70);
        for (b, _) in self.editor.selection_geometry() {
            scene.fill(
                Fill::NonZero,
                at,
                selection,
                None,
                &Rect::new(b.x0, b.y0, b.x1, b.y1),
            );
        }
        if let Some(layout) = self.editor.try_layout() {
            poc_a_window::text::draw(scene, layout, x, y);
            // Underline the preedit so the user can see what is still being composed.
            if let Some(range) = self.editor.raw_compose().clone() {
                let sel = parley::Selection::new(
                    parley::Cursor::from_byte_index(
                        layout,
                        range.start,
                        parley::Affinity::Downstream,
                    ),
                    parley::Cursor::from_byte_index(layout, range.end, parley::Affinity::Upstream),
                );
                for (b, _) in sel.geometry(layout) {
                    scene.fill(
                        Fill::NonZero,
                        at,
                        Color::from_rgb8(0x1d, 0x1d, 0x1f),
                        None,
                        &Rect::new(b.x0, b.y1 - 3.0, b.x1, b.y1 - 1.5),
                    );
                }
            }
        }
        if focused && let Some(c) = self.editor.cursor_geometry(2.0) {
            scene.fill(
                Fill::NonZero,
                at,
                Color::from_rgb8(0x2f, 0x5b, 0xdb),
                None,
                &Rect::new(c.x0, c.y0, c.x1, c.y1),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> Field {
        Field::new(400.0, Box::new(MemoryClipboard::default()))
    }

    fn typed(f: &mut Field, s: &str) {
        for ch in s.chars() {
            f.apply(Edit::Insert(ch.to_string()));
        }
    }

    fn mv(motion: Motion) -> Edit {
        Edit::Move {
            motion,
            extend: false,
        }
    }

    #[test]
    fn typing_and_cluster_aware_backspace() {
        let mut f = field();
        typed(&mut f, "café 👨‍👩‍👧 ok");
        assert_eq!(f.text(), "café 👨‍👩‍👧 ok");
        for _ in 0..3 {
            f.apply(Edit::Backspace { word: false });
        }
        // One backspace removes the whole ZWJ family emoji, never a broken half.
        f.apply(Edit::Backspace { word: false });
        assert_eq!(f.text(), "café ");
    }

    #[test]
    fn word_navigation_selection_and_clipboard() {
        let mut f = field();
        typed(&mut f, "hello brave new world");
        f.apply(Edit::Move {
            motion: Motion::WordLeft,
            extend: true,
        });
        f.apply(Edit::Cut);
        assert_eq!(f.text(), "hello brave new ");
        f.apply(mv(Motion::TextStart));
        f.apply(Edit::Paste);
        assert_eq!(f.text(), "worldhello brave new ");
        f.apply(Edit::SelectAll);
        f.apply(Edit::Copy);
        f.apply(mv(Motion::TextEnd));
        f.apply(Edit::Paste);
        assert_eq!(f.text(), "worldhello brave new worldhello brave new ");
        f.apply(Edit::Backspace { word: true });
        assert_eq!(f.text(), "worldhello brave new worldhello brave ");
    }

    #[test]
    fn undo_redo_groups_by_word() {
        let mut f = field();
        typed(&mut f, "one two");
        f.apply(Edit::Undo);
        assert_eq!(f.text(), "one ");
        f.apply(Edit::Undo);
        assert_eq!(f.text(), "one");
        f.apply(Edit::Redo);
        f.apply(Edit::Redo);
        assert_eq!(f.text(), "one two");
        assert!(!f.apply(Edit::Redo), "nothing left to redo");
        f.apply(Edit::Backspace { word: false });
        f.apply(Edit::Backspace { word: false });
        f.apply(Edit::Undo);
        assert_eq!(
            f.text(),
            "one two",
            "a run of backspaces undoes as one step"
        );
    }

    /// What ibus-libpinyin sends for "nihao" + space.
    #[test]
    fn ime_chinese_pinyin() {
        let mut f = field();
        typed(&mut f, "说：");
        for p in ["n", "ni", "ni'h", "ni'ha", "ni'hao"] {
            f.ime(Ime::Preedit(p.into(), Some((p.len(), p.len()))));
            assert!(f.is_composing());
            assert_eq!(f.text(), "说：", "preedit never leaks into committed text");
            assert_eq!(f.preedit(), Some(p));
        }
        assert!(
            !f.apply(Edit::Backspace { word: false }),
            "keys go to the IME while composing"
        );
        f.ime(Ime::Preedit(String::new(), None));
        f.ime(Ime::Commit("你好".into()));
        assert_eq!(f.text(), "说：你好");
        assert!(!f.is_composing());
        f.apply(Edit::Undo);
        assert_eq!(f.text(), "说：", "an IME commit undoes as one step");
    }

    /// Japanese: the IME highlights a segment (cursor range inside the preedit).
    #[test]
    fn ime_japanese_with_segment_selection() {
        let mut f = field();
        typed(&mut f, "ab");
        f.apply(mv(Motion::Left));
        f.ime(Ime::Preedit(
            "こんにちは".into(),
            Some((0, "こんにちは".len())),
        ));
        f.ime(Ime::Preedit("今日は".into(), Some((0, "今日は".len()))));
        assert_eq!(f.raw_text(), "a今日はb", "preedit is shown at the caret");
        f.ime(Ime::Preedit(String::new(), None));
        f.ime(Ime::Commit("今日は".into()));
        assert_eq!(f.text(), "a今日はb");
    }

    /// Korean: each keystroke replaces the syllable being built, then commits it.
    #[test]
    fn ime_korean_syllable_composition() {
        let mut f = field();
        for (pre, commit) in [
            ("ㅇ", None),
            ("아", None),
            ("안", None),
            ("안ㄴ", None),
            ("ㄴ", Some("안")),
            ("녀", None),
            ("녕", None),
        ] {
            if let Some(c) = commit {
                f.ime(Ime::Preedit(String::new(), None));
                f.ime(Ime::Commit(c.into()));
            }
            f.ime(Ime::Preedit(pre.into(), Some((pre.len(), pre.len()))));
        }
        f.ime(Ime::Preedit(String::new(), None));
        f.ime(Ime::Commit("녕".into()));
        assert_eq!(f.text(), "안녕");
    }

    #[test]
    fn ime_disabled_mid_composition_discards_preedit() {
        let mut f = field();
        typed(&mut f, "x");
        f.ime(Ime::Preedit("ni".into(), Some((2, 2))));
        f.ime(Ime::Disabled);
        assert_eq!(f.raw_text(), "x");
        assert!(!f.is_composing());
        typed(&mut f, "y");
        assert_eq!(f.text(), "xy");
    }

    #[test]
    fn hostile_inputs_do_not_panic() {
        let mut f = field();
        // Out-of-range or non-boundary IME cursors from a buggy IME.
        f.ime(Ime::Preedit("日本".into(), Some((1, 999))));
        f.ime(Ime::Commit(String::new()));
        typed(&mut f, "مرحبا abc");
        for m in [
            Motion::Left,
            Motion::WordLeft,
            Motion::Up,
            Motion::LineStart,
            Motion::Right,
            Motion::Down,
        ] {
            f.apply(Edit::Move {
                motion: m,
                extend: true,
            });
        }
        f.apply(Edit::Insert("\u{0}".into()));
        let huge = "a".repeat(50_000);
        f.apply(Edit::Insert(huge));
        assert!(f.text().len() > 50_000);
        assert!(f.height() > 0.0);
    }
}
