# POC F: Text input + IME

**Question (ROADMAP §3.2):** can a framework-drawn text field handle IME (Chinese Pinyin, Japanese, Korean), selection, clipboard and undo on all three OSes?
**Pass condition:** the manual test matrix passes, with no dropped characters in controlled mode. This POC can't be waived.

## What it is

A GPU-drawn text area (POC A's renderer). The editing core is [`src/field.rs`](./src/field.rs), built on Parley's `PlainEditor`:
- caret, selection, and cluster-aware delete (one Backspace removes a whole emoji, never half),
- word and line movement, select all,
- OS clipboard via arboard,
- undo/redo grouped by word,
- IME composition: the preedit text is shown underlined at the caret, and the candidate window is positioned via `set_ime_cursor_area`.

Shortcuts follow platform conventions: Ctrl on Windows/Linux and Cmd on macOS for commands; Ctrl or Alt + arrows for word movement. A debug panel shows the committed text, the current preedit, and character / UTF-8 / UTF-16 counts. The JS bridge converts UTF-8 to UTF-16, so those counts matter.

The **controlled-input fast path** (ARCHITECTURE §9.4) is modelled in [`src/controlled.rs`](./src/controlled.rs) and stress-tested. Each run types 2,000 random keystrokes (Latin, accents, CJK, Hangul, emoji with skin tones) while a simulated slow, jittery JS thread transforms the value (upper-casing or dropping digits). Replies arrive in order or adversarially out of order. Every keystroke shows immediately; late replies are dropped by revision; and the final text always equals what JS wants for the full input. **No dropped or reordered characters** across 57 seeded runs.

## Status

| Check | Linux | Windows | macOS |
|---|---|---|---|
| Unit tests: editing, clipboard, undo, IME event sequences, hostile input (12) | ✅ | CI | CI |
| Controlled-mode stress test, no dropped/reordered characters | ✅ | CI | CI |
| Window opens, typing works | ✅ (smoke run) | ❌ no machine | ❌ no machine |
| **Real IME test matrix** (below) | ⏳ needs input methods installed | ❌ | ❌ |

The IME tests replay the event sequences real input methods send (ibus-libpinyin, Mozc, Hangul). They don't replace typing with the real input methods, which only a person can do.

## Setting up the input methods (Ubuntu/GNOME, one time)

1. Install them (needs your password):
   ```bash
   sudo apt install ibus-libpinyin ibus-mozc ibus-hangul
   ```
2. Log out and back in, or restart IBus:
   ```bash
   ibus restart
   ```
3. Open **Settings → Keyboard → Input Sources → Add Input Source (+)** and add:
   - **Chinese → Chinese (Intelligent Pinyin)**
   - **Japanese → Japanese (Mozc)**
   - **Korean → Korean (Hangul)**
4. Switch between them with **Super + Space**. The current one shows in the top bar.

## Running

```bash
cd ~/web/projects/tallo/prototypes && cargo run --release -p poc-f-text-input
```

## IME test checklist (about 15 minutes)

Click in the box first. After each row, check the box and the "Committed" line in the panel below it.

| # | Keyboard | Do this | Expected | OK? |
|---|---|---|---|---|
| 1 | English | Type `Hello wörld 👋` (emoji via **Super + .**) | Exactly that text; a candidate/emoji window near the caret | |
| 2 | English | Ctrl+A, Ctrl+X, then Ctrl+V twice | Text cut, then pasted twice | |
| 3 | English | Ctrl+Z a few times, then Ctrl+Shift+Z | Undoes word by word, then redoes | |
| 4 | Chinese (Pinyin) | Type `nihao`, then Space | Underlined `ni hao` while typing; a candidate list **next to the caret**; Space gives **你好** | |
| 5 | Chinese (Pinyin) | Type `zhongwen`, pick candidate 2 with the `2` key | The second candidate is inserted | |
| 6 | Japanese (Mozc) | Type `konnichiha`, Space, Enter | Hiragana while typing, converts to **今日は** (or similar), Enter commits | |
| 7 | Korean (Hangul) | Type `dkssudgktpdy` | Syllables build live: **안녕하세요** | |
| 8 | Any IME | Mid-composition, press Escape | The underlined text disappears; nothing committed | |
| 9 | Any | Type fast for 10 seconds, mixing IMEs | No missing or doubled characters | |
| 10 | Any | Resize the window while composing | The candidate window follows the caret | |

Tell me which rows misbehave and what you saw. A rough description is fine.

## Limitations

- No mouse selection yet (click, drag, double-click word), and no caret blink.
- No accessibility here; POC G covered the text model. Combining F's editor with G's AccessKit text runs is Stage 3 work.
- The controlled path is a model; the real JS bridge version comes in Stage 3 (built on POC E).
- macOS-specific keys (Emacs-style Ctrl+A/E, Option+Delete) and Windows Alt+number input are untested.
