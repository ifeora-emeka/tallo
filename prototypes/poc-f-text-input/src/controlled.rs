//! The controlled-input fast path from ARCHITECTURE §9.4, modelled without a JS engine.
//!
//! Keystrokes update the runtime's text immediately and bump a revision; the runtime sends
//! `ChangeText { revision, text }` to JS. JS (React) answers with the value it wants shown
//! for that revision (e.g. upper-cased or with digits removed). The runtime applies an
//! answer only if its revision is still the latest; stale answers are dropped, because a
//! newer `ChangeText` is already on its way to JS. Typing therefore never waits for JS.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeText {
    pub revision: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsValue {
    pub revision: u64,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct Controlled {
    pub text: String,
    pub revision: u64,
    pub stale_dropped: u64,
}

impl Controlled {
    /// A local edit (keystroke, IME commit, paste): shown at once, reported to JS.
    pub fn edit(&mut self, f: impl FnOnce(&mut String)) -> ChangeText {
        f(&mut self.text);
        self.revision += 1;
        ChangeText {
            revision: self.revision,
            text: self.text.clone(),
        }
    }

    /// JS's answer. Returns true if it was applied.
    pub fn receive_js(&mut self, v: JsValue) -> bool {
        if v.revision != self.revision {
            self.stale_dropped += 1;
            return false;
        }
        self.text = v.text;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Small deterministic PRNG so failures reproduce.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    const ALPHABET: &[&str] = &[
        "a", "b", "Z", "1", "9", " ", "é", "你", "好", "안", "👋🏽", "😀",
    ];

    /// Simulates a user typing while a slow, jittery JS thread transforms the value.
    /// `reorder` lets the bridge deliver JS replies out of order (adversarial).
    fn stress(seed: u64, transform: fn(&str) -> String, reorder: bool) {
        let mut rng = Rng(seed);
        let mut field = Controlled::default();
        let mut typed = String::new();
        let mut to_js: VecDeque<ChangeText> = VecDeque::new();
        let mut to_rust: Vec<(u64, JsValue)> = Vec::new(); // (deliver_at_tick, value)
        let keystrokes = 2_000;
        let mut tick = 0u64;
        let mut typed_count = 0;
        while typed_count < keystrokes || !to_js.is_empty() || !to_rust.is_empty() {
            tick += 1;
            // User types at random moments.
            if typed_count < keystrokes && rng.below(3) == 0 {
                let s = ALPHABET[rng.below(ALPHABET.len() as u64) as usize];
                typed.push_str(s);
                to_js.push_back(field.edit(|t| t.push_str(s)));
                typed_count += 1;
                // The displayed text must reflect every keystroke immediately.
                assert_eq!(
                    transform(&field.text),
                    transform(&typed),
                    "keystroke lost or reordered"
                );
            }
            // JS processes messages in order, sometimes slowly.
            if rng.below(4) == 0
                && let Some(msg) = to_js.pop_front()
            {
                let delay = rng.below(20);
                to_rust.push((
                    tick + delay,
                    JsValue {
                        revision: msg.revision,
                        text: transform(&msg.text),
                    },
                ));
            }
            // Bridge delivers replies whose time has come (in order unless `reorder`).
            if !reorder {
                to_rust.sort_by_key(|(_, v)| v.revision);
                let mut floor = 0;
                for (at, _) in to_rust.iter_mut() {
                    floor = floor.max(*at);
                    *at = floor;
                }
            }
            let (due, later): (Vec<_>, Vec<_>) =
                to_rust.into_iter().partition(|(at, _)| *at <= tick);
            to_rust = later;
            for (_, v) in due {
                field.receive_js(v);
                assert_eq!(
                    transform(&field.text),
                    transform(&typed),
                    "a JS reply broke the text"
                );
            }
        }
        // Once everything is delivered, the field shows exactly what JS wants for all input.
        assert_eq!(field.text, transform(&typed));
        assert!(
            field.stale_dropped > 0,
            "the test should exercise stale replies"
        );
    }

    fn upper(s: &str) -> String {
        s.to_uppercase()
    }
    fn no_digits(s: &str) -> String {
        s.chars().filter(|c| !c.is_ascii_digit()).collect()
    }

    #[test]
    fn uppercase_transform_never_drops_keystrokes() {
        for seed in 1..20 {
            stress(seed, upper, false);
        }
    }

    #[test]
    fn filtering_transform_never_drops_keystrokes() {
        for seed in 1..20 {
            stress(seed * 7919, no_digits, false);
        }
    }

    #[test]
    fn out_of_order_bridge_delivery_is_safe() {
        for seed in 1..20 {
            stress(seed * 104_729, upper, true);
        }
    }

    #[test]
    fn stale_reply_is_ignored() {
        let mut f = Controlled::default();
        let first = f.edit(|t| t.push('a'));
        f.edit(|t| t.push('b'));
        assert!(!f.receive_js(JsValue {
            revision: first.revision,
            text: "A".into()
        }));
        assert_eq!(f.text, "ab", "a late reply must not erase newer typing");
        assert!(f.receive_js(JsValue {
            revision: 2,
            text: "AB".into()
        }));
        assert_eq!(f.text, "AB");
    }
}
