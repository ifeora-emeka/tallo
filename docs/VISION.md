# VISION.md

# Tallo — Native-capable apps with React and TypeScript, powered by Rust

| | |
|---|---|
| **Document type** | Product vision |
| **Status** | Draft v2 — foundational |
| **Name** | Tallo (pronounced *TAL-oh*) |
| **Audience** | Maintainers, contributors, early adopters, sponsors |
| **Owns** | *Why* the project exists, *who* it serves, *what* it promises and *what it will never become* |
| **Does not own** | Technical design (`ARCHITECTURE.md`), public API (`FRAMEWORK-SPEC.md`), sequencing (`ROADMAP.md`), individual decisions (`docs/decisions/`) |

---

## 1. One-paragraph summary

Tallo lets developers who already know React and TypeScript build real desktop applications for Windows, macOS and Linux — without shipping a browser. Application code is ordinary React: components, hooks, context, JSX, TypeScript, npm packages that do not touch the DOM. Underneath, a Rust runtime owns windows, layout, text, rendering, input, accessibility and operating-system integration. Desktop is the first and only shipping target until it is excellent. Mobile (iOS, Android) and web are planned future renderers, and the architecture is built from day one so that adding them extends the framework instead of rewriting it.

> **Write React. Ship a real app. No browser inside.**

---

## 2. The problem

### 2.1 Today's choices for a React developer who wants a desktop app

| Option | What you get | What you give up |
|---|---|---|
| **Electron** | Full web platform, huge ecosystem | Ships Chromium per app; large binaries and memory; UI is a web page |
| **Tauri / webview wrappers** | Small binaries, Rust backend | UI still rendered by a system webview that differs per OS (WebView2, WKWebView, WebKitGTK); browser quirks become your quirks |
| **React Native for Windows / macOS** | Real native controls, React model | No Linux; two separate out-of-tree projects; heavy native toolchains; desktop is not the core team's focus |
| **Lynx (ByteDance)** | React-style authoring, native rendering, strong mobile story | Mobile-first; real CSS and web-like markup; desktop still maturing |
| **Dioxus Native, Slint, Iced, egui, gpui** | Excellent Rust-native UI | You write UI in Rust or a custom DSL, not TypeScript/React |
| **Qt, platform SDKs** | Mature and deeply native | New language, new component model, new tooling, per-platform effort |

### 2.2 The gap

There is no mature option that combines **all** of:

1. TypeScript + React + JSX as the authoring model.
2. No embedded browser or webview for the primary UI.
3. First-class Windows, macOS **and Linux** from one codebase.
4. A small, predictable styling and layout model instead of partial CSS.
5. Tooling that feels like modern web development (create, dev, fast refresh, inspect, build, package).

That intersection is Tallo's reason to exist. It is narrow, which is the point: a narrow, complete product beats a broad, unfinished one.

### 2.3 Honest note on competition

The space is active and well funded. Lynx in particular targets a similar developer and has publicly committed to desktop. Tallo does not win by out-featuring large teams. It wins, if it wins, by being:

- **Desktop-first and Linux-inclusive** rather than mobile-first with desktop later.
- **Smaller and stricter**: a documented style spec instead of "most of CSS".
- **Easy to contribute to**: clear boundaries, Rust ecosystem crates instead of bespoke engines, agent-friendly repository.
- **Honest**: every claim in the docs is backed by a test on the named platform.

If a competitor delivers this intersection first and well, maintainers should re-evaluate rather than compete for its own sake (see §14).

---

## 3. Vision statement

**Make shipping a real, accessible, native-integrated desktop application as approachable as shipping a React web app.**

Long term: **one React application model, several first-class platform renderers — desktop first, then mobile, then web.**

---

## 4. What "native" means here

"Native" is a product requirement, not a marketing word. Tallo uses it precisely:

| Tallo claims | Tallo does **not** claim |
|---|---|
| No browser engine or webview renders the primary UI | That every control is an OS widget |
| Real OS windows, menus, menu bar, context menus, file dialogs, message boxes, tray, notifications, clipboard, drag and drop | Pixel-identical appearance to each OS's built-in controls |
| Real platform accessibility APIs (UI Automation, NSAccessibility, AT-SPI) | Accessibility parity before it is tested with real screen readers |
| Real platform input methods (IME), keyboard conventions and shortcuts | That every platform convention is matched in v1 |
| Respects system theme, scale factor, reduced motion, high contrast | That apps look the same everywhere (they should feel at home instead) |

In-window controls (buttons, text fields, lists) are **drawn by the framework** and themed to fit each platform, with native accessibility and input wired underneath. This is the approach used by Flutter, Slint, gpui and Qt Quick. Native child widgets inside a window are an escape hatch, not the default (see `ARCHITECTURE.md` §5 and ADR-0003).

Documentation and marketing must never say "native controls" where the implementation is custom-drawn.

---

## 5. Who it is for

### 5.1 Primary developer

- Knows TypeScript and React; has shipped web apps.
- Wants to build a desktop app (internal tool, productivity app, developer tool, data tool, client-facing utility).
- Does not want to learn Swift, C#, C++ or GTK.
- Cares about startup time, memory, keyboard behaviour and accessibility more than about reusing arbitrary DOM libraries.

### 5.2 Secondary developers

- Rust developers who want a TypeScript UI layer over Rust logic.
- Teams standardising on one design system across web and desktop.
- Agencies and freelancers who need cross-platform desktop delivery from small teams.

### 5.3 End users

They should never need to know Tallo exists. They experience an app that starts fast, responds instantly, works with their keyboard, screen reader and system settings, and installs and uninstalls like any other app on their OS.

---

## 6. Product principles

When principles conflict, the earlier one usually wins; record the trade-off in an ADR.

1. **Ship something whole.** A narrow, complete, reliable product beats broad, half-finished capability. Desktop v1 must build real apps.
2. **No browser for native targets.** Desktop and (future) mobile UI never depends on a browser engine, webview, HTML parser or CSS engine. Optional embedded web content may exist later as an explicit component, clearly labelled.
3. **React is the programming model, not the renderer.** Use React through a custom host renderer. Never depend on React DOM or DOM APIs.
4. **Predictability over compatibility.** A small, typed, documented style and layout spec. Unsupported things fail loudly in development.
5. **Accessible by default.** Every built-in component ships with roles, names, states, keyboard behaviour and focus handling. A component that a screen reader cannot use is not finished.
6. **Platform integration where users feel it.** Windows, menus, dialogs, shortcuts, IME, clipboard, theme, accessibility.
7. **Portable core, explicit platform edges.** Shared code never imports platform code. Platform-specific behaviour lives behind capability interfaces and explicitly named files.
8. **Assemble, don't reinvent.** Prefer proven Rust ecosystem crates (layout, text, accessibility, windowing, GPU) over bespoke engines. Build what is unique: the bridge, the components, the style system and the tooling.
9. **Developer experience is the product.** `create → dev → fast refresh → inspect → build → package` must be smooth before v1.
10. **Measure, then claim.** No performance or platform claim without a reproducible benchmark or test on that platform.
11. **Future targets shape the foundation, not the schedule.** Mobile and web constraints are enforced in architecture and CI from day one; their implementations wait for desktop v1.
12. **Open by default.** Developed in public, permissively licensed, with decisions recorded where contributors can read them.

---

## 7. The developer experience we want

### 7.1 First five minutes

```bash
npm create tallo@latest my-app
cd my-app
npm run dev        # opens a native window; edits appear instantly
```

### 7.2 Code that feels familiar

```tsx
import { App, Window, Column, Row, Text, TextField, Button, dialog } from "@tallo/ui";
import { useState } from "react";

export default function Main() {
  const [name, setName] = useState("");

  return (
    <App>
      <Window title="Welcome" initialSize={{ width: 640, height: 420 }}>
        <Column gap={16} padding={24}>
          <Text variant="title">Welcome</Text>
          <TextField label="Your name" value={name} onChangeText={setName} />
          <Row justify="end">
            <Button disabled={!name.trim()} onPress={() => dialog.message({ title: "Hello", message: `Hi ${name}` })}>
              Continue
            </Button>
          </Row>
        </Column>
      </Window>
    </App>
  );
}
```

### 7.3 What developers should say

- "It's just React. I was productive on day one."
- "The error told me exactly what was wrong and how to fix it."
- "It works with VoiceOver / NVDA / Orca and I didn't have to do anything special."
- "My app is a small download and opens instantly."
- "When something is platform-specific, the framework tells me and gives me a clean way to handle it."

---

## 8. Platform strategy

| Target | Status | Commitment |
|---|---|---|
| Windows 10/11 (x64, arm64) | **First target** | Ships in v1 |
| macOS (Apple Silicon, Intel) | **First target** | Ships in v1 |
| Linux (Wayland + X11; declared distros) | **First target** | Ships in v1 with a published support matrix |
| iOS, Android | Future | Feasibility after desktop v1 and a health review |
| Web (browser) | Future | DOM-backed renderer explored after mobile strategy review |

### 8.1 How the future is protected today

Even though mobile and web are not built yet, the following are mandatory from the first commit (enforced by CI where possible):

- The core runtime has no dependency on desktop windowing.
- Every style property has a documented mapping that a DOM renderer and a mobile renderer could implement.
- Input is modelled as pointers (mouse, touch, pen), keyboard and text input — not "mouse events".
- Navigation is a framework concept, not a browser URL or a desktop window.
- A headless test backend exercises the core without any OS, proving the platform boundary is real.
- Platform APIs are capability-checked, never assumed.

### 8.2 What "cross-platform" will mean later

High reuse of components, state, business logic, design tokens and navigation definitions. Not identical screens everywhere: a desktop sidebar may become a mobile tab bar. Adaptation is expected, structured and documented.

---

## 9. Scope

### 9.1 Desktop v1 must let a developer

1. Create a project with one command.
2. Write a fully typed React/TSX app using framework components.
3. Lay out and style it with the documented style system, tokens and light/dark themes.
4. Handle text (including non-Latin scripts, emoji and IME input), forms, lists, scrolling, menus, dialogs and keyboard navigation.
5. Use OS capabilities: multiple windows, menus, file dialogs, clipboard, notifications, tray, app storage.
6. Iterate with fast refresh and inspect the UI tree, layout and accessibility.
7. Test components headlessly.
8. Build, sign and package installers for all three OSes.
9. Ship an app that passes basic screen reader and keyboard-only checks.

### 9.2 Explicitly after v1

Mobile and web renderers, rich text editing, advanced Grid, custom native widget embedding, plugin marketplace, auto-update service, visual GUI builder.

---

## 10. Non-goals

Tallo will not:

1. Be a browser, browser engine or webview wrapper.
2. Implement HTML, the DOM or CSS (selectors, cascade, the full property set).
3. Run React DOM apps or DOM-dependent npm packages unchanged.
4. Support Next.js or server-rendering frameworks as its foundation.
5. Promise pixel-identical UI across platforms.
6. Hide every platform difference.
7. Require Rust for ordinary application code.
8. Be a game engine.
9. Build mobile or web renderers before desktop v1 ships.
10. Grant unrestricted native access to app code or third-party packages by default.

---

## 11. Quality attributes

| Attribute | What it means for Tallo |
|---|---|
| **Performance** | Fast cold start, low idle CPU, smooth scrolling, small binaries, no full-tree work for small updates. Targets set after baseline measurement on published reference hardware. |
| **Reliability** | Deterministic lifecycle, no leaked native handles, crash-free shutdown, recoverable dev reloads. |
| **Accessibility** | Screen reader, keyboard-only, high contrast, reduced motion and text scaling validated per platform. |
| **Portability** | Core compiles and tests with no OS backend; platform code isolated. |
| **Security** | Least-privilege native APIs, explicit capabilities, audited JS↔Rust boundary, minimal unsafe Rust, dependency auditing. |
| **Maintainability** | Few, meaningful crate boundaries; ADRs for every foundational choice; tests at every layer. |
| **Contributor experience** | One-command setup, green CI on three OSes, small issues, fast review, clear docs. |

---

## 12. Ecosystem vision

1. **Component libraries** built from Tallo primitives, with typed props and platform-support metadata.
2. **Native modules**: typed TypeScript APIs backed by Rust, with declared capabilities and permissions.
3. **Design systems**: tokens and themes shared between a Tallo desktop app and (later) a Tallo web app.
4. **Templates and examples** maintained by the core team and the community.
5. **Third-party backends** (later) via a documented, versioned backend contract.

---

## 13. Success

### 13.1 Milestones of success

| Level | Signal |
|---|---|
| **Proof** | A React/TSX app with text input, a list and a menu runs on Windows, macOS and Linux with a screen reader working. |
| **Alpha** | External developers build small apps without help from maintainers. |
| **v1** | Independent teams ship production apps; packaging works on all three OSes; docs are complete. |
| **Ecosystem** | Third-party component libraries and native modules exist; outside contributors land meaningful features. |
| **Cross-platform** | A real app shares most of its code between desktop and at least one future target. |

### 13.2 Metrics

- Time from `create` to first running window.
- Cold start and memory on the reference apps.
- Input-to-frame latency; frame-time distribution while scrolling.
- Installer size per platform.
- Crash rate in reference apps; open release-blocking bugs.
- Accessibility test pass rate per platform.
- Contributor metrics: time to first review, number of returning contributors.
- Adoption: apps built by people outside the core team.

---

## 14. Risks

| Risk | Response |
|---|---|
| Renderer, text and input are very hard | Use mature crates (Taffy, Parley, AccessKit, winit, wgpu/Vello); build a vertical slice before breadth. |
| Text input and IME on custom-drawn controls | Prototype in Stage 0 on all three OSes; treat as a release gate. |
| React integration depends on `react-reconciler`, which is not a stable public API | Pin React versions; isolate the host config in one package; test every React upgrade. |
| Competitors (Lynx, React Native desktop) close the gap | Stay focused on desktop + Linux + strict style spec; re-evaluate at each milestone. |
| Scope creep (mobile, web, plugins) | Enforced by `ROADMAP.md` gates; future targets only through architecture constraints. |
| Single-maintainer bus factor | Open early, document decisions, grow a core team, keep the codebase approachable. |
| Linux fragmentation | Publish a supported-distro matrix; test on real CI runners; never claim "all Linux". |

---

## 15. Decision test

For any feature or design proposal, ask:

1. Does it help someone ship a real desktop app?
2. Does it keep the browser out of native targets?
3. Is its behaviour documented and testable on every platform it claims?
4. Does it keep the core portable to future mobile and web renderers?
5. Is it accessible?
6. Does it belong in this milestone, or later?
7. Is this a permanent general solution, or one app's special case?

If a proposal conflicts with a principle, record why in an ADR rather than quietly weakening the principle.

---

## 16. Document map

| Document | Answers |
|---|---|
| `VISION.md` | Why, for whom, what we promise, what we won't do |
| `ARCHITECTURE.md` | How the system is built: layers, crates, threads, contracts, future backends |
| `FRAMEWORK-SPEC.md` | What developers write: components, props, styles, events, APIs, compatibility rules |
| `ROADMAP.md` | In what order, with what exit criteria, and when it goes public |
| `docs/decisions/` | Individual ADRs with alternatives and reasons |
| `AGENTS.md`, `CONTRIBUTING.md` | How humans and coding agents work in the repository |

When the product direction changes, update this document on purpose, with an ADR that explains why.

---

**One developer experience. One application model. Desktop first — then everywhere it makes sense.**
