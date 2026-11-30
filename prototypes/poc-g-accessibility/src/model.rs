//! Headless model of the POC G screen: control state, the AccessKit tree it produces,
//! and how keyboard input and assistive-technology actions change it. No window or OS
//! code here, so it is unit-tested directly (ARCHITECTURE §9.7: core builds the
//! semantics; the backend only hands updates to the platform adapter).

use accesskit::{
    Action, ActionData, ActionRequest, Live, Node, NodeId, Rect, Role, TextPosition, TextSelection,
    Toggled, TreeInfo, TreeUpdate,
};

pub const ROOT: NodeId = NodeId(1);
pub const HEADING: NodeId = NodeId(2);
pub const BUTTON: NodeId = NodeId(3);
pub const COUNT: NodeId = NodeId(4);
pub const CHECKBOX: NodeId = NodeId(5);
pub const TEXTFIELD: NodeId = NodeId(6);
pub const TEXT_RUN: NodeId = NodeId(7);
pub const LIST: NodeId = NodeId(8);
const FIRST_OPTION: u64 = 100;

pub const FRUITS: [&str; 5] = ["Apple", "Banana", "Cherry", "Mango", "Orange"];

pub fn option_id(i: usize) -> NodeId {
    NodeId(FIRST_OPTION + i as u64)
}

/// The focusable controls, in tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Button,
    Checkbox,
    TextField,
    List,
}

const TAB_ORDER: [Focus; 4] = [
    Focus::Button,
    Focus::Checkbox,
    Focus::TextField,
    Focus::List,
];

/// Keys the model understands, already translated from platform key events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Tab { shift: bool },
    Activate, // Space or Enter
    Up,
    Down,
    Home,
    End,
    Backspace,
    Text(String),
}

#[derive(Clone, Debug)]
pub struct Model {
    pub count: u32,
    pub notifications: bool,
    pub name: String,
    pub selected: usize,
    pub focus: Focus,
}

/// Layout in logical pixels: x, y, width, height.
pub type Bounds = (f64, f64, f64, f64);

pub const WIDTH: f64 = 440.0;
pub const HEIGHT: f64 = 560.0;

pub fn bounds(id: NodeId) -> Bounds {
    match id {
        ROOT => (0.0, 0.0, WIDTH, HEIGHT),
        HEADING => (24.0, 20.0, 392.0, 28.0),
        BUTTON => (24.0, 64.0, 160.0, 40.0),
        COUNT => (200.0, 64.0, 216.0, 40.0),
        CHECKBOX => (24.0, 120.0, 392.0, 40.0),
        TEXTFIELD | TEXT_RUN => (24.0, 192.0, 392.0, 40.0),
        LIST => (24.0, 268.0, 392.0, 5.0 * 40.0 + 8.0),
        NodeId(n) if n >= FIRST_OPTION => {
            let i = (n - FIRST_OPTION) as f64;
            (28.0, 272.0 + i * 40.0, 384.0, 40.0)
        }
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

impl Default for Model {
    fn default() -> Self {
        Self {
            count: 0,
            notifications: false,
            name: String::new(),
            selected: 0,
            focus: Focus::Button,
        }
    }
}

impl Model {
    pub fn focused_node(&self) -> NodeId {
        match self.focus {
            Focus::Button => BUTTON,
            Focus::Checkbox => CHECKBOX,
            Focus::TextField => TEXTFIELD,
            // Listbox pattern: focus sits on the selected option.
            Focus::List => option_id(self.selected),
        }
    }

    pub fn count_text(&self) -> String {
        format!("Count: {}", self.count)
    }

    /// Human-readable status, used for the window title so sighted testers can follow along.
    pub fn status(&self) -> String {
        let focus = match self.focus {
            Focus::Button => "Increment button".to_string(),
            Focus::Checkbox => format!(
                "Notifications checkbox ({})",
                if self.notifications { "on" } else { "off" }
            ),
            Focus::TextField => format!("Name field (\"{}\")", self.name),
            Focus::List => format!("Fruit list ({})", FRUITS[self.selected]),
        };
        format!("Tallo POC G | focus: {focus} | {}", self.count_text())
    }

    /// Applies a key. Returns true if anything changed.
    pub fn key(&mut self, key: Key) -> bool {
        match (key, self.focus) {
            (Key::Tab { shift }, _) => {
                let i = TAB_ORDER.iter().position(|f| *f == self.focus).unwrap_or(0);
                let n = TAB_ORDER.len();
                self.focus = TAB_ORDER[if shift { (i + n - 1) % n } else { (i + 1) % n }];
                true
            }
            (Key::Activate, Focus::Button) => {
                self.count += 1;
                true
            }
            (Key::Activate, Focus::Checkbox) => {
                self.notifications = !self.notifications;
                true
            }
            (Key::Text(t), Focus::TextField) => {
                // Control characters arrive as text on some platforms; ignore them.
                let t: String = t.chars().filter(|c| !c.is_control()).collect();
                if t.is_empty() {
                    return false;
                }
                self.name.push_str(&t);
                true
            }
            (Key::Backspace, Focus::TextField) => self.name.pop().is_some(),
            (Key::Up, Focus::List) if self.selected > 0 => {
                self.selected -= 1;
                true
            }
            (Key::Down, Focus::List) if self.selected + 1 < FRUITS.len() => {
                self.selected += 1;
                true
            }
            (Key::Home, Focus::List) => std::mem::replace(&mut self.selected, 0) != 0,
            (Key::End, Focus::List) => {
                std::mem::replace(&mut self.selected, FRUITS.len() - 1) != FRUITS.len() - 1
            }
            _ => false,
        }
    }

    /// Applies an action requested by assistive technology. Returns true if anything changed.
    pub fn action(&mut self, req: &ActionRequest) -> bool {
        let target = req.target_node;
        match req.action {
            Action::Focus => match self.focus_for(target) {
                Some(f) => {
                    if let (Focus::List, NodeId(n)) = (f, target)
                        && n >= FIRST_OPTION
                    {
                        self.selected = (n - FIRST_OPTION) as usize;
                    }
                    self.focus = f;
                    true
                }
                None => false,
            },
            Action::Click => match target {
                BUTTON => {
                    self.focus = Focus::Button;
                    self.count += 1;
                    true
                }
                CHECKBOX => {
                    self.focus = Focus::Checkbox;
                    self.notifications = !self.notifications;
                    true
                }
                NodeId(n) if (FIRST_OPTION..FIRST_OPTION + FRUITS.len() as u64).contains(&n) => {
                    self.focus = Focus::List;
                    self.selected = (n - FIRST_OPTION) as usize;
                    true
                }
                _ => false,
            },
            Action::SetValue if target == TEXTFIELD => match &req.data {
                Some(ActionData::Value(v)) => {
                    self.name = v.to_string();
                    true
                }
                _ => false,
            },
            Action::ReplaceSelectedText if target == TEXTFIELD => match &req.data {
                // The caret is always at the end in this POC, so "replace selection" appends.
                Some(ActionData::Value(v)) => {
                    self.name.push_str(v);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn focus_for(&self, id: NodeId) -> Option<Focus> {
        match id {
            BUTTON => Some(Focus::Button),
            CHECKBOX => Some(Focus::Checkbox),
            TEXTFIELD | TEXT_RUN => Some(Focus::TextField),
            LIST => Some(Focus::List),
            NodeId(n) if (FIRST_OPTION..FIRST_OPTION + FRUITS.len() as u64).contains(&n) => {
                Some(Focus::List)
            }
            _ => None,
        }
    }

    /// The full accessibility tree. `scale` converts logical to physical pixels.
    pub fn tree(&self, scale: f64) -> TreeUpdate {
        let rect = |id: NodeId| {
            let (x, y, w, h) = bounds(id);
            Rect {
                x0: x * scale,
                y0: y * scale,
                x1: (x + w) * scale,
                y1: (y + h) * scale,
            }
        };
        let mut nodes = Vec::new();

        let mut root = Node::new(Role::Window);
        root.set_label("Tallo accessibility test");
        root.set_children(vec![HEADING, BUTTON, COUNT, CHECKBOX, TEXTFIELD, LIST]);
        root.set_bounds(rect(ROOT));
        nodes.push((ROOT, root));

        let mut heading = Node::new(Role::Heading);
        heading.set_label("Accessibility test");
        heading.set_level(1);
        heading.set_bounds(rect(HEADING));
        nodes.push((HEADING, heading));

        let mut button = Node::new(Role::Button);
        button.set_label("Increment");
        button.add_action(Action::Click);
        button.add_action(Action::Focus);
        button.set_bounds(rect(BUTTON));
        nodes.push((BUTTON, button));

        // A polite live region: screen readers announce the new count after each press.
        let mut count = Node::new(Role::Label);
        count.set_value(self.count_text());
        count.set_live(Live::Polite);
        count.set_bounds(rect(COUNT));
        nodes.push((COUNT, count));

        let mut checkbox = Node::new(Role::CheckBox);
        checkbox.set_label("Enable notifications");
        checkbox.set_toggled(Toggled::from(self.notifications));
        checkbox.add_action(Action::Click);
        checkbox.add_action(Action::Focus);
        checkbox.set_bounds(rect(CHECKBOX));
        nodes.push((CHECKBOX, checkbox));

        let mut field = Node::new(Role::TextInput);
        field.set_label("Your name");
        field.set_placeholder("Type your name");
        field.set_value(self.name.clone());
        field.add_action(Action::Focus);
        field.add_action(Action::SetValue);
        field.add_action(Action::ReplaceSelectedText);
        field.set_children(vec![TEXT_RUN]);
        // Caret at the end of the text (character index into the single run).
        let end = TextPosition {
            node: TEXT_RUN,
            character_index: self.name.chars().count(),
        };
        field.set_text_selection(TextSelection {
            anchor: end,
            focus: end,
        });
        field.set_bounds(rect(TEXTFIELD));
        nodes.push((TEXTFIELD, field));

        // Text runs carry per-character data so screen readers can echo typing and
        // navigate by character/word (AccessKit's text model).
        let mut run = Node::new(Role::TextRun);
        run.set_value(self.name.clone());
        let lengths: Vec<u8> = self.name.chars().map(|c| c.len_utf8() as u8).collect();
        let word_starts: Vec<u8> = word_starts(&self.name);
        run.set_character_lengths(lengths);
        run.set_word_starts(word_starts);
        run.set_bounds(rect(TEXT_RUN));
        nodes.push((TEXT_RUN, run));

        let mut list = Node::new(Role::ListBox);
        list.set_label("Fruits");
        list.add_action(Action::Focus);
        list.set_children((0..FRUITS.len()).map(option_id).collect::<Vec<_>>());
        list.set_bounds(rect(LIST));
        nodes.push((LIST, list));

        for (i, fruit) in FRUITS.iter().enumerate() {
            let mut opt = Node::new(Role::ListBoxOption);
            opt.set_label(*fruit);
            opt.set_selected(i == self.selected);
            opt.set_position_in_set(i + 1);
            opt.set_size_of_set(FRUITS.len());
            opt.add_action(Action::Click);
            opt.add_action(Action::Focus);
            opt.set_bounds(rect(option_id(i)));
            nodes.push((option_id(i), opt));
        }

        TreeUpdate {
            nodes,
            tree: Some(TreeInfo {
                root: ROOT,
                toolkit_name: Some("Tallo POC G".into()),
                toolkit_version: Some("0.0.0".into()),
            }),
            tree_id: accesskit::TreeId::ROOT,
            focus: self.focused_node(),
        }
    }
}

/// Character indices where words start (u8 per AccessKit's text-run format; fine for a
/// short name field, a real text run splits long text across several runs).
fn word_starts(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut prev_space = true;
    for (i, c) in s.chars().enumerate() {
        if !c.is_whitespace() && prev_space && i <= u8::MAX as usize {
            out.push(i as u8);
        }
        prev_space = c.is_whitespace();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(update: &TreeUpdate, id: NodeId) -> &Node {
        &update
            .nodes
            .iter()
            .find(|(n, _)| *n == id)
            .expect("node present")
            .1
    }

    fn req(action: Action, target: NodeId, data: Option<ActionData>) -> ActionRequest {
        ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node: target,
            data,
        }
    }

    #[test]
    fn every_control_has_role_name_and_actions() {
        let t = Model::default().tree(1.0);
        assert_eq!(node(&t, BUTTON).role(), Role::Button);
        assert_eq!(node(&t, BUTTON).label(), Some("Increment"));
        assert!(node(&t, BUTTON).supports_action(Action::Click));
        assert_eq!(node(&t, CHECKBOX).toggled(), Some(Toggled::False));
        assert_eq!(node(&t, TEXTFIELD).label(), Some("Your name"));
        assert_eq!(node(&t, LIST).role(), Role::ListBox);
        assert_eq!(node(&t, option_id(2)).label(), Some("Cherry"));
        assert_eq!(node(&t, option_id(2)).position_in_set(), Some(3));
        assert_eq!(node(&t, option_id(2)).size_of_set(), Some(5));
        assert_eq!(node(&t, COUNT).live(), Some(Live::Polite));
        // Every child listed by a parent exists in the update.
        for (_, n) in &t.nodes {
            for c in n.children() {
                assert!(t.nodes.iter().any(|(id, _)| id == c), "missing child {c:?}");
            }
        }
    }

    #[test]
    fn keyboard_only_walkthrough() {
        let mut m = Model::default();
        assert_eq!(m.focused_node(), BUTTON);
        m.key(Key::Activate);
        m.key(Key::Activate);
        assert_eq!(m.count, 2);
        assert_eq!(node(&m.tree(1.0), COUNT).value(), Some("Count: 2"));

        m.key(Key::Tab { shift: false });
        m.key(Key::Activate);
        assert!(m.notifications);
        assert_eq!(node(&m.tree(1.0), CHECKBOX).toggled(), Some(Toggled::True));

        m.key(Key::Tab { shift: false });
        m.key(Key::Text("Adé".into()));
        m.key(Key::Text("\u{8}".into())); // stray control char is ignored
        m.key(Key::Text(" 李".into()));
        m.key(Key::Backspace);
        assert_eq!(m.name, "Adé ");
        let t = m.tree(1.0);
        assert_eq!(node(&t, TEXT_RUN).character_lengths(), &[1, 1, 2, 1]);
        let sel = node(&t, TEXTFIELD).text_selection().expect("caret");
        assert_eq!(sel.focus.character_index, 4);

        m.key(Key::Tab { shift: false });
        assert_eq!(m.focused_node(), option_id(0));
        m.key(Key::Down);
        m.key(Key::Down);
        m.key(Key::End);
        assert!(!m.key(Key::Down), "can't move past the last option");
        assert_eq!(m.tree(1.0).focus, option_id(4));
        assert_eq!(node(&m.tree(1.0), option_id(4)).is_selected(), Some(true));

        m.key(Key::Tab { shift: false });
        assert_eq!(m.focus, Focus::Button, "tab wraps around");
        m.key(Key::Tab { shift: true });
        assert_eq!(m.focus, Focus::List, "shift+tab goes back");
    }

    #[test]
    fn assistive_technology_actions() {
        let mut m = Model::default();
        assert!(m.action(&req(Action::Click, BUTTON, None)));
        assert_eq!(m.count, 1);
        assert!(m.action(&req(Action::Click, CHECKBOX, None)));
        assert!(m.notifications);
        assert!(m.action(&req(
            Action::SetValue,
            TEXTFIELD,
            Some(ActionData::Value("Grace".into()))
        )));
        assert_eq!(m.name, "Grace");
        assert!(m.action(&req(Action::Focus, option_id(3), None)));
        assert_eq!((m.focus, m.selected), (Focus::List, 3));
        assert!(m.action(&req(Action::Click, option_id(1), None)));
        assert_eq!(m.selected, 1);
        // Unknown targets and unsupported actions are ignored, never panic.
        assert!(!m.action(&req(Action::Click, NodeId(9999), None)));
        assert!(!m.action(&req(
            Action::SetValue,
            BUTTON,
            Some(ActionData::Value("x".into()))
        )));
        assert!(!m.action(&req(Action::SetValue, TEXTFIELD, None)));
    }
}
