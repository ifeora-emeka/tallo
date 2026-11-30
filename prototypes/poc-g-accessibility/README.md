# POC G: Accessibility

**Question (ROADMAP §3.2):** does AccessKit expose a framework-drawn button, checkbox, text field and list to Narrator/NVDA, VoiceOver and Orca?
**Pass condition:** each screen reader can read and operate them. This POC can't be waived.

## What it is

A window with a heading, an **Increment** button, a live **Count** label, an **Enable notifications** checkbox, a **Your name** text field and a **Fruits** list. Everything is drawn by us into a plain pixel buffer (softbuffer); nothing is an OS widget. The accessibility tree is built by a headless model ([`src/model.rs`](./src/model.rs)) and handed to AccessKit (`accesskit_winit` → AT-SPI on Linux, UIA on Windows, NSAccessibility on macOS).

The window title always shows what's focused, for sighted testers. Non-English letters show as boxes on screen because of the crude test font; the screen reader still gets the real text.

## Status

| Check | Linux | Windows | macOS |
|---|---|---|---|
| Unit tests (roles, names, states, keyboard walkthrough, AT actions) | ✅ | ✅ CI | ✅ CI |
| Automated check over the real accessibility bus ([`atspi_check.py`](./atspi_check.py)), 12/12 | ✅ GNOME 50 / Wayland | n/a | n/a |
| **Listening test with a real screen reader** | ⏳ Orca: owner to run the checklist below | ❌ no machine | ❌ no machine |

What the automated check proves on Linux: the app appears on AT-SPI. All controls have the right roles and names: `button`, `check box`, `entry`, `list box` with 5 `list item`s, and `heading`. Focus is reported, and assistive technology can press the button (the live count updates), toggle the checkbox, set the text field's value, and select and focus a list item.

What it doesn't prove: that Orca *speaks* these correctly and that typing echo, live announcements and list navigation sound right. Only a person listening can confirm that.

Windows and macOS: the code builds and its tests pass in CI, but **no screen reader has been tried**. POC G can't be marked passed there until someone does.

## Running

```bash
cd prototypes
cargo run --release -p poc-g-accessibility
```

Automated Linux check (temporarily turns on the session's accessibility bus and restores it afterwards):

```bash
cd prototypes
cargo build --release -p poc-g-accessibility
python3 -I poc-g-accessibility/atspi_check.py target/release/poc-g-accessibility
```

## Orca listening checklist (about 10 minutes)

1. Open a terminal and start the app:
   ```bash
   cd ~/web/projects/tallo/prototypes && cargo run --release -p poc-g-accessibility
   ```
2. Turn Orca on: press **Super + Alt + S**. You should hear "Screen reader on".
3. Click once on the test window so it has focus. Then try each step and tick what you hear:

| # | Do this | You should hear (roughly) | OK? |
|---|---|---|---|
| 1 | Click the window | "Tallo accessibility test … Increment, push button" | |
| 2 | Press **Space** twice | "Count: 1", then "Count: 2" | |
| 3 | Press **Tab** | "Enable notifications, check box, not checked" | |
| 4 | Press **Space** | "checked" | |
| 5 | Press **Tab** | "Your name, entry" (maybe "Type your name") | |
| 6 | Type **Ada** | each letter as you type: "A", "d", "a" | |
| 7 | Press **Backspace** | the deleted letter, "a" | |
| 8 | Press **Tab** | "Fruits, list box … Apple, 1 of 5" | |
| 9 | Press **Down arrow** twice | "Banana, 2 of 5", "Cherry, 3 of 5" | |
| 10 | Press **Shift + Tab** | back to "Your name, entry, Ad" | |

4. Turn Orca off: press **Super + Alt + S** again. Close the window.

Tell me which rows didn't sound right, and what you heard instead. A rough description is fine.

## Limitations

- No real text rendering or layout (POCs B and C); bounds are hand-placed.
- The text field keeps the caret at the end: no cursor movement, selection or IME composition yet (POC F).
- The whole tree is re-sent on every change; the real runtime sends only what changed (ARCHITECTURE §8.3).
