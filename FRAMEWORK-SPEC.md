# FRAMEWORK-SPEC.md

# Tallo — Framework Specification (developer-facing API)

| | |
|---|---|
| **Status** | Draft v2 — normative where marked **MUST/SHOULD**; examples illustrate intent |
| **Applies to** | `@tallo/ui`, `@tallo/react`, `@tallo/styles`, `@tallo/testing`, `@tallo/cli`, `tallo.config.ts` |
| **Implementation target** | Desktop (Windows, macOS, Linux) |
| **Designed for** | Desktop, iOS, Android, Web — every API states its portability class |
| **Related** | `ARCHITECTURE.md` (how), `ROADMAP.md` (when), `docs/spec/` (detailed normative sub-specs) |

Keywords **MUST**, **SHOULD**, **MAY** follow RFC 2119.

---

## 1. Scope and conventions

### 1.1 What this document defines

The public contract application developers rely on: packages, entry points, components, props, styles, layout semantics, events, hooks, platform APIs, configuration, platform-specific files, testing APIs, diagnostics and compatibility rules.

### 1.2 What it does not define

Internal crates, the bridge protocol, threading or renderer internals (see `ARCHITECTURE.md`). Anything not documented here is **not** public API, even if reachable.

### 1.3 Portability classes

Every component and API in this spec is labelled:

| Label | Meaning |
|---|---|
| **Portable** | Same semantics on every Tallo target (current and future). |
| **Adapted** | Same API and intent; presentation or interaction follows platform conventions. |
| **Desktop** | Only on desktop targets; guarded by a capability. |
| **Platform** | Only on a named platform (e.g. macOS); guarded by a capability. |
| **Experimental** | May change in a minor release; behind an `unstable_` prefix or flag. |

Using a non-Portable API in a file that is not platform-specific produces a lint warning (`@tallo/eslint-plugin`, `no-unguarded-platform-api`).

### 1.4 Naming conventions

- Components: PascalCase nouns (`TextField`, not `Input`).
- Event props: `on` + past-tense-free verb (`onPress`, `onChangeText`, `onValueChange`, `onFocus`).
- Boolean props: adjectives without `is` (`disabled`, `selected`, `multiline`).
- Sizes in logical pixels as numbers; tokens as strings (`"md"`, `"surface"`).
- Edges use `start`/`end` (direction-aware) in addition to `left`/`right` where physical edges are required.

---

## 2. Packages and entry point

### 2.1 Packages

| Package | Purpose |
|---|---|
| `@tallo/ui` | All components, hooks, style types, platform APIs. The one package apps import day to day. |
| `@tallo/react` | Renderer: `createRoot`, low-level host APIs. Apps rarely import it directly. |
| `@tallo/styles` | Tokens, themes, `defineTheme`, utility-class compiler (build-time). |
| `@tallo/testing` | Headless rendering and queries for unit/component tests. |
| `@tallo/cli` | `tallo` command. |
| `create-tallo` | `npm create tallo@latest`. |
| `@tallo/eslint-plugin` | Lints for portability, accessibility, unsupported patterns. |

Peer dependencies: `react` (pinned supported range, §17), `typescript` for types.

### 2.2 Entry point

`src/main.tsx` (configurable):

```tsx
import { run } from "@tallo/ui";
import { App } from "./app/App";

run(<App />);
```

`run(element, options?)` creates the React root, connects to the runtime, mounts the tree and starts the app lifecycle. It MUST be called exactly once.

### 2.3 Application shape

```tsx
import { App as TalloApp, Window, MenuBar, Menu, MenuItem } from "@tallo/ui";

export function App() {
  return (
    <TalloApp
      onReady={() => console.log("ready")}
      onBeforeQuit={async () => confirmUnsavedChanges()}
    >
      <MenuBar>
        <Menu label="File">
          <MenuItem label="New" shortcut="Mod+N" onSelect={newDoc} />
          <MenuItem role="quit" />
        </Menu>
      </MenuBar>

      <Window id="main" title="My App" initialSize={{ width: 960, height: 640 }}>
        <MainScreen />
      </Window>
    </TalloApp>
  );
}
```

- `App` MUST be the root. It provides theme, platform, focus and navigation contexts.
- Each `Window` is a separate surface and layout root. Unmounting a `Window` closes it; mounting opens it.
- `Mod` in shortcuts means Cmd on macOS and Ctrl elsewhere.

---

## 3. Host model and JSX rules

- JSX elements MUST be Tallo components or user components composed from them. Lowercase intrinsic elements (`div`, `span`) are **compile-time type errors** and runtime errors in development.
- Raw strings MUST appear inside `Text` (or components that accept text children such as `Button`). A string directly inside `Box` is a development error with a fix suggestion ("wrap in <Text>").
- `key` semantics match React.
- Refs point to **Tallo handles** (§13), never DOM nodes or native OS handles.
- `Fragment`, context, error boundaries, `StrictMode`, `Suspense` (§17.2) behave as in React.

---

## 4. Component catalogue

### 4.1 Overview

| Category | Components | v1 | Portability |
|---|---|---|---|
| App & windows | `App`, `Window`, `MenuBar`, `Menu`, `MenuItem`, `MenuSeparator`, `ContextMenu`, `TrayIcon` | ✅ | `App` Portable; `Window`, `MenuBar`, `TrayIcon` Desktop; `Menu`/`ContextMenu` Adapted |
| Layout | `Box`, `Row`, `Column`, `Stack`, `Grid`, `ScrollView`, `Spacer`, `Divider`, `SafeArea` | ✅ (`Grid` Experimental) | Portable |
| Content | `Text`, `Image`, `Icon` | ✅ | Portable |
| Actions | `Button`, `IconButton`, `Pressable`, `Link` | ✅ | Portable/Adapted |
| Inputs | `TextField`, `TextArea`, `Checkbox`, `Switch`, `RadioGroup`, `Radio`, `Select`, `Slider`, `Form`, `Field` | ✅ | Adapted |
| Collections | `List`, `ListItem`, `Table` (Experimental) | ✅ | Portable |
| Overlays | `Dialog`, `AlertDialog`, `Popover`, `Tooltip`, `Toast`, `Portal` | ✅ | Adapted |
| Navigation | `Tabs`, `TabList`, `Tab`, `TabPanel`, `Navigator`, `Screen`, `Sidebar` | ✅ | Adapted |
| Feedback | `ProgressBar`, `Spinner`, `Badge` | ✅ | Portable |
| Advanced | `Canvas` (custom drawing), `NativeView` | ❌ post-v1 | Experimental |

**Removed from earlier drafts to avoid ambiguity:** `View` (use `Box`), `TextInput` (use `TextField`/`TextArea`), `Card`, `Avatar` (higher-level; belong in an optional kit package), `DatePicker` (post-v1).

### 4.2 Shared props

All visual components accept:

| Prop | Type | Notes |
|---|---|---|
| `style` | `StyleProp<ViewStyle>` | Typed style object or array (falsy entries ignored) |
| `className` | `string` | Compiled utilities (§6.8). Requires build plugin. |
| `testID` | `string` | For tests and devtools; not exposed to users |
| `hidden` | `boolean` | Removed from layout and accessibility |
| `accessibilityLabel` | `string` | Overrides computed name |
| `accessibilityDescription` | `string` | |
| `accessibilityRole` | `Role` | Only where semantics differ from default |
| `accessibilityHidden` | `boolean` | Hide from AT but keep visible (decorative) |
| `accessibilityLiveRegion` | `"off" \| "polite" \| "assertive"` | |
| `onLayout` | `(e: LayoutEvent) => void` | Fires after layout changes |
| Pointer/focus events | §8 | Where applicable |

Layout shorthands are accepted as props on layout components (`gap`, `padding`, `align`, `justify`, `flex`, `width`, `height`) and are equivalent to the same keys in `style`. Explicit props override `style` (§6.7).

### 4.3 Layout components

#### `Box` — Portable
Generic container. Default `flexDirection: "column"`, `alignItems: "stretch"`, no padding, transparent.

#### `Row` / `Column` — Portable
`Box` with `flexDirection` fixed to `row`/`column`. Props: `gap`, `align` (`alignItems`), `justify` (`justifyContent`), `wrap` (`Row` only).

```tsx
<Row gap="md" align="center" justify="between">
  <Text>Title</Text>
  <Button>Action</Button>
</Row>
```

#### `Stack` — Portable
Children are layered on top of each other (z-axis), sized to the largest child. Children may use `alignSelf` and `position: "absolute"` offsets. (Different from "vertical stack" in some libraries; use `Column` for that.)

#### `Grid` — Portable, Experimental in v1
`columns: number | TrackList`, `rows`, `gap`, `columnGap`, `rowGap`. Children: `gridColumn`, `gridRow` (span syntax `"1 / 3"` or `{ start, span }`). No named areas in v1.

#### `ScrollView` — Portable
| Prop | Type | Default |
|---|---|---|
| `direction` | `"vertical" \| "horizontal" \| "both"` | `"vertical"` |
| `scrollbars` | `"auto" \| "always" \| "never"` | platform default |
| `onScroll` | `(e: ScrollEvent) => void` | throttled to frame rate |
| `contentInset` | `Edges` | 0 |
| `scrollEventThrottle` | `number` ms | 16 |

Handle methods: `scrollTo({ x?, y?, animated? })`, `scrollToEnd()`, `scrollIntoView(handle)`.
Scrolling runs in the runtime; `onScroll` is informational.

#### `Spacer` — Portable
Flexible empty space (`flex: 1`) or fixed `size`.

#### `Divider` — Portable
`orientation`, `inset`. Semantics: separator.

#### `SafeArea` — Portable [Foundation]
Applies the surface's safe-area insets as padding. On desktop insets are 0 except under custom title bars (`edges` prop selects sides). Exists now so mobile apps need no changes later.

### 4.4 Content components

#### `Text` — Portable
| Prop | Type | Notes |
|---|---|---|
| `variant` | `TextVariant` token | `"display" \| "title" \| "heading" \| "subheading" \| "body" \| "label" \| "caption" \| "code"` + custom |
| `weight`, `size`, `color` | tokens or values | Shorthands for style |
| `maxLines` | `number` | Truncates with ellipsis |
| `truncate` | `"end" \| "middle" \| "start"` | default `"end"` |
| `selectable` | `boolean` | default `false` |
| `align` | `"start" \| "center" \| "end" \| "justify"` | |
| `dir` | `"auto" \| "ltr" \| "rtl"` | default `"auto"` |

Nested `Text` creates styled spans (bold word inside a sentence). Nested `Text` MUST NOT contain layout components. Text inherits typography from its nearest `Text` ancestor only.

#### `Image` — Portable
| Prop | Type | Notes |
|---|---|---|
| `source` | `ImageSource` | `asset("logo.png")`, `{ uri: "file:..." }`, `{ data, mimeType }`. No http(s) in v1 (use `fetch` + data). |
| `fit` | `"contain" \| "cover" \| "fill" \| "none" \| "scale-down"` | default `"contain"` |
| `alt` | `string` | **MUST** be provided unless `decorative` |
| `decorative` | `boolean` | hides from AT |
| `onLoad`, `onError` | callbacks | |
| `placeholder` | `ReactNode` | shown while loading |

#### `Icon` — Portable
`name` from a registered icon set (SVG assets compiled at build), `size`, `color`. Decorative by default; give `label` when meaningful.

### 4.5 Actions

#### `Button` — Adapted
| Prop | Type | Default |
|---|---|---|
| `variant` | `"primary" \| "secondary" \| "ghost" \| "danger"` | `"secondary"` |
| `size` | `"sm" \| "md" \| "lg"` | `"md"` |
| `disabled` | `boolean` | |
| `loading` | `boolean` | shows spinner, sets `busy` |
| `icon`, `iconPosition` | | |
| `onPress` | `(e: PressEvent) => void` | |
| `default` | `boolean` | activates on Enter in the window/dialog (platform default-button styling) |
| `cancel` | `boolean` | activates on Escape |

Keyboard: Space/Enter activate (platform rules). Semantics: role `button`, states `disabled`, `busy`.

#### `IconButton` — requires `label` (type-enforced).

#### `Pressable` — Portable
Unstyled press target; render-prop children receive `{ pressed, hovered, focused, focusVisible }`. Used to build custom controls; MUST receive `accessibilityRole` when not a button.

#### `Link` — Adapted
`href` (external URL opens via `shell.openUrl` after capability check) or `to` (navigation target). Role `link`.

### 4.6 Inputs

All inputs follow the **controlled/uncontrolled** rule:
- Controlled: `value` + change handler. The runtime displays edits immediately; the app's `value` is authoritative on the next commit (see Architecture §9.4).
- Uncontrolled: `defaultValue`; read via ref `getValue()`.
- Every input accepts `label` (required unless `accessibilityLabel` given — type-enforced), `description`, `error` (string → invalid state + announced), `disabled`, `readOnly`, `required`, `name` (for `Form`).

#### `TextField` — Adapted
| Prop | Type | Notes |
|---|---|---|
| `value` / `defaultValue` | `string` | |
| `onChangeText` | `(text: string) => void` | |
| `onSubmit` | `(text: string) => void` | Enter |
| `placeholder` | `string` | |
| `type` | `"text" \| "password" \| "search" \| "email" \| "number" \| "url"` | affects keyboard (mobile), semantics, masking |
| `maxLength` | `number` | |
| `autoFocus` | `boolean` | |
| `selectTextOnFocus` | `boolean` | |
| `prefix`, `suffix` | `ReactNode` | icons/adornments |

Handle: `focus()`, `blur()`, `select()`, `setSelection(start, end)`, `getSelection()`.

#### `TextArea` — Adapted
`TextField` plus `rows`, `autoGrow` (`{ minRows, maxRows }`), `wrap`.

#### `Checkbox` — Adapted
`checked: boolean | "mixed"`, `onCheckedChange`, `label`.

#### `Switch` — Adapted
`checked`, `onCheckedChange`, `label`. Role `switch`.

#### `RadioGroup` / `Radio` — Adapted
`value`, `onValueChange`, `orientation`; arrow keys move selection (roving focus).

#### `Select` — Adapted
`value`, `onValueChange`, `options: { value, label, disabled? }[]` or `<Select.Option>` children, `placeholder`. Desktop renders a framework-drawn popup list with type-ahead; future mobile MAY use platform picker.

#### `Slider` — Adapted
`value`, `onValueChange`, `onValueCommit`, `min`, `max`, `step`, `orientation`. Arrow/Page/Home/End keys.

#### `Form` and `Field` — Portable
`Form` collects named inputs, handles Enter-to-submit, exposes `onSubmit(values)`. It does **not** include a validation library; integrates with React Hook Form or similar through refs and `name`. `Field` lays out label/description/error consistently.

### 4.7 Collections

#### `List` — Portable
Virtualised by default.

```tsx
<List
  data={messages}
  keyExtractor={(m) => m.id}
  estimatedItemSize={48}
  renderItem={({ item, selected }) => <MessageRow message={item} selected={selected} />}
  selectionMode="single"
  selectedKeys={selected}
  onSelectionChange={setSelected}
  onEndReached={loadMore}
  emptyState={<Text>No messages</Text>}
/>
```

- Selection modes: `none`, `single`, `multiple` (Shift/Cmd/Ctrl range rules per platform).
- Keyboard: arrows, Home/End, PageUp/PageDown, type-ahead (`textValue` per item).
- Semantics: `list`/`listbox`, item count and position exposed even for unrendered rows.
- Variable heights supported with measurement; `getItemSize` for fixed heights is fastest.

#### `Table` — Experimental
Columns, sorting indicators, column resizing; v1 ships basic version.

### 4.8 Overlays

All overlays render into a per-window overlay layer, trap focus where modal, restore focus on close, and support `dismissOnEscape`, `dismissOnOutsidePress`.

#### `Dialog` — Adapted
`open`, `onOpenChange`, `title` (required, used as accessible name), `description`, `size`. Rendered inside the window (sheet-style on macOS when `presentation="sheet"`). For OS-native message boxes use `dialog.message()` (§11).

#### `AlertDialog` — confirmation pattern with `confirmLabel`, `cancelLabel`, `destructive`.

#### `Popover` — `trigger`, `placement`, `offset`, collision-aware positioning within the window (v1) and across screens (later, for desktop separate popup windows).

#### `Tooltip` — `content`, `delay`; shown on hover and keyboard focus; not focusable.

#### `Toast` — via `useToast().show({ title, description, action, duration })`; announced politely.

#### `Portal` — renders children into the current window's overlay layer.

### 4.9 Menus — Adapted / Desktop

- `MenuBar` (Desktop): native application/window menu. On macOS becomes the global menu bar; on Windows/Linux a native window menu (or hidden with `presentation="none"` for apps that draw their own).
- `Menu`, `MenuItem`, `MenuSeparator`, submenus by nesting `Menu`.
- `MenuItem` props: `label`, `shortcut`, `onSelect`, `disabled`, `checked`, `role` (`"quit" | "about" | "preferences" | "copy" | "paste" | "cut" | "selectAll" | "undo" | "redo" | "minimize" | "close" ...` mapping to platform-standard items).
- `ContextMenu` (Adapted): wraps a target; opens a **native** context menu on right-click / Shift+F10 / Menu key.

### 4.10 Navigation — Adapted [Foundation]

```tsx
<Navigator initial="inbox">
  <Screen name="inbox" component={Inbox} options={{ title: "Inbox" }} />
  <Screen name="message" component={MessageView} />
</Navigator>

const nav = useNavigation<AppRoutes>();
nav.push("message", { id });
nav.back();
```

- Types: `Navigator` (stack), `Tabs` (tabbed), `Sidebar` (split view with selection).
- Route params are typed via a route map type.
- Desktop: keyboard back (Alt+Left / Cmd+[), mouse back buttons.
- Future web: maps to URL paths; future mobile: native stack transitions and back gesture. Apps do not change.
- Opening a route in a new window: `openWindow("message", { id })` (Desktop capability).

### 4.11 Feedback

`ProgressBar` (`value` 0–1 or indeterminate), `Spinner` (respects reduced motion), `Badge`.

### 4.12 Per-component documentation requirement

Every component's reference page MUST contain: purpose, props table with types and defaults, events, keyboard behaviour, focus behaviour, accessibility semantics, style surface (which style keys apply, which parts can be themed), portability class and per-platform notes, controlled/uncontrolled behaviour, handle methods, examples, and known limitations. A component without this page is not considered released.

---

## 5. Units, values and tokens

### 5.1 Units

| Kind | Syntax | Meaning |
|---|---|---|
| Length | `16` | Logical pixels (1 lp = 1/96 in at 100% OS scale). Scaled by the backend. |
| Percentage | `"50%"` | Of the parent's corresponding content-box dimension (as in flexbox). |
| Auto | `"auto"` | Intrinsic or flex-determined. |
| Token | `"md"`, `"surface"` | Resolved from the active theme. |
| Font size | `14` | Logical pixels, multiplied by the OS text scale setting unless `allowFontScaling={false}`. |
| Duration | `200` | Milliseconds. |
| Angle | `"45deg"`, `"0.5turn"` | Transforms. |

No `em`, `rem`, `vh`, `vw`, `calc()`. Responsive values use §6.9.

### 5.2 Colours

`"#RRGGBB"`, `"#RRGGBBAA"`, `"rgb(…)"`, `"rgba(…)"`, `"hsl(…)"`, `"oklch(…)"`, `"transparent"`, theme tokens (`"text"`, `"surface"`, `"accent"`, …), and `platformColor("accent")` (Adapted: OS accent colour; falls back to theme accent).

### 5.3 Tokens

Themes define token scales:

| Scale | Example keys |
|---|---|
| `colors` | `background`, `surface`, `surfaceRaised`, `text`, `textMuted`, `border`, `accent`, `accentText`, `danger`, `success`, `warning`, `focusRing` |
| `space` | `none`, `xs`, `sm`, `md`, `lg`, `xl`, `2xl` |
| `radii` | `none`, `sm`, `md`, `lg`, `full` |
| `fontSizes`, `fontWeights`, `lineHeights`, `fonts` | |
| `textVariants` | composite text styles |
| `shadows` | `none`, `sm`, `md`, `lg` |
| `durations`, `easings` | motion tokens |
| `zIndices` | `base`, `raised`, `overlay`, `toast` |

Token keys are typed: TypeScript autocompletes them and rejects unknown keys after `defineTheme`.

---

## 6. Style specification

The normative table lives in `docs/spec/style.md`. This section summarises it. **Each property lists its mapping for desktop (Rust runtime), web (CSS) and mobile so future renderers have no ambiguity.** A property MUST NOT be added without all three mappings (CI lint enforces this).

### 6.1 Layout properties

| Property | Values | Default | Desktop | Web (future) | Mobile (future) |
|---|---|---|---|---|---|
| `display` | `"flex" \| "grid" \| "none"` | `"flex"` | Taffy | `display` | runtime |
| `flexDirection` | `row`, `column`, `row-reverse`, `column-reverse` | `column` | Taffy | same | runtime |
| `flexWrap` | `nowrap`, `wrap`, `wrap-reverse` | `nowrap` | Taffy | same | runtime |
| `flex` | `number` | — | `flexGrow = n, flexShrink = 1, flexBasis = 0` | same expansion | runtime |
| `flexGrow` / `flexShrink` | `number` | `0` / `1` | Taffy | same | runtime |
| `flexBasis` | length, %, `auto` | `auto` | Taffy | same | runtime |
| `alignItems` | `start`, `center`, `end`, `stretch`, `baseline` | `stretch` | Taffy | `flex-start`… | runtime |
| `alignSelf` | + `auto` | `auto` | Taffy | same | runtime |
| `alignContent` | `start`, `center`, `end`, `stretch`, `between`, `around`, `evenly` | `start` | Taffy | same | runtime |
| `justifyContent` | `start`, `center`, `end`, `between`, `around`, `evenly` | `start` | Taffy | `space-between`… | runtime |
| `gap`, `rowGap`, `columnGap` | length, token | 0 | Taffy | same | runtime |
| `width`, `height` | length, %, `auto` | `auto` | Taffy | same | runtime |
| `minWidth`…`maxHeight` | length, %, `auto`/`none` | `auto` / `none` | Taffy | same | runtime |
| `aspectRatio` | `number` | — | Taffy | same | runtime |
| `padding*`, `margin*` | length, %, token; `*Start/End/Horizontal/Vertical` | 0 | Taffy | logical properties | runtime |
| `position` | `relative`, `absolute` | `relative` | Taffy | same | runtime |
| `top/right/bottom/left/start/end`, `inset` | length, % | `auto` | Taffy | `inset-*` | runtime |
| `overflow` | `visible`, `hidden`, `clip` | `visible` | clip in scene | same | runtime |
| `zIndex` | integer or token | 0 | sibling paint order within parent | same (stacking context per positioned parent) | runtime |
| `direction` | `inherit`, `ltr`, `rtl` | `inherit` | layout direction | `direction` | runtime |

**Important defaults (differ from CSS):** `flexDirection: column`; `flexShrink: 1`; every node is a flex container; no block/inline flow; `minWidth: auto` behaves as CSS flexbox's automatic minimum for text only (documented edge case).

### 6.2 Visual properties

| Property | Values | Notes |
|---|---|---|
| `backgroundColor` | colour | |
| `background` | `linearGradient(...)`, `radialGradient(...)` | v1: linear + radial |
| `opacity` | 0–1 | Group opacity |
| `borderWidth`, `border{Top,…}Width` | length | |
| `borderColor`, per side | colour | |
| `borderStyle` | `solid`, `dashed`, `dotted` | |
| `borderRadius`, per corner (`borderTopStartRadius`…) | length, token | |
| `shadow` | token or `{ x, y, blur, spread, color }[]` | Outer shadows; inner in later release |
| `transform` | `[{ translateX }, { scale }, { rotate }, { skewX }]` | Paint-only; does not affect layout |
| `transformOrigin` | `"center"`, `[x, y]` | |
| `cursor` | `default`, `pointer`, `text`, `grab`, `grabbing`, `not-allowed`, `resize-*`, `crosshair` | Desktop; ignored elsewhere |
| `visibility` | `visible`, `hidden` | Hidden keeps layout space, removed from AT |
| `filter` | `blur(n)` | Experimental |

### 6.3 Typography properties (on `Text` and text-bearing controls)

`fontFamily` (token or family list), `fontSize`, `fontWeight` (100–900 or token), `fontStyle` (`normal`, `italic`), `lineHeight` (multiplier number or length), `letterSpacing`, `textAlign` (`start`, `center`, `end`, `justify`), `textDecoration` (`none`, `underline`, `line-through`), `textTransform` (`none`, `uppercase`, `lowercase`, `capitalize`), `color`, `fontVariant` (`tabular-nums`, `small-caps`), `whiteSpace` (`normal`, `nowrap`, `pre`, `pre-wrap`), `wordBreak` (`normal`, `break-word`).

### 6.4 Interaction state styles

```tsx
<Pressable
  style={{
    backgroundColor: "surface",
    hovered: { backgroundColor: "surfaceRaised" },
    pressed: { opacity: 0.8 },
    focusVisible: { borderColor: "focusRing", borderWidth: 2 },
    disabled: { opacity: 0.5 },
  }}
/>
```

States: `hovered`, `pressed`, `focused`, `focusVisible`, `disabled`, `selected`, `checked`, `invalid`. Resolution order when several apply: `disabled` > `pressed` > `focusVisible` > `focused` > `hovered` > `selected`/`checked` > `invalid` > base. State styles are evaluated in the runtime without JS round trips.

### 6.5 Transitions

```tsx
style={{ opacity: visible ? 1 : 0, transition: { opacity: { duration: "fast", easing: "standard" } } }}
```

Transitions animate between resolved values in the runtime. Reduced-motion setting reduces durations to 0 unless `respectReducedMotion: false` (discouraged; lint warning).

### 6.6 Style composition

```ts
import { createStyles } from "@tallo/ui";

const styles = createStyles({
  card: { padding: "lg", borderRadius: "md", backgroundColor: "surface", shadow: "sm" },
  title: { fontWeight: "semibold" },
});

<Box style={[styles.card, selected && { borderColor: "accent", borderWidth: 2 }]} />
```

`createStyles` validates in dev and pre-registers styles with the runtime (sent once, referenced by ID) for performance.

### 6.7 Precedence (lowest → highest)

1. Component default styles
2. Theme component overrides (`theme.components.Button.base`)
3. Variant styles (`variant`, `size`)
4. Compiled `className` utilities
5. `style` prop (array entries left → right)
6. Explicit shorthand props (`padding={…}`, `gap={…}`)
7. Interaction state styles from the same layers above, applied in the state order of §6.4

Precedence is deterministic, documented in devtools ("why is this value applied?"), and tested.

### 6.8 Utility classes (`className`)

- Compiled at build time by `@tallo/styles` into style IDs; zero runtime parsing.
- Vocabulary documented and versioned (`docs/spec/utilities.md`); Tailwind-inspired names where they map cleanly (`p-4`, `gap-2`, `flex-1`, `items-center`, `text-lg`, `font-bold`, `bg-surface`, `rounded-md`), but Tailwind compatibility is **not** a goal.
- Variants: `hover:`, `pressed:`, `focus-visible:`, `disabled:`, `dark:`, `compact:`/`regular:`/`wide:` (size classes), `macos:`/`windows:`/`linux:` (platform, Desktop).
- Unknown utilities are build errors with "did you mean".
- Dynamic class strings MUST be statically analysable (template literals with known alternatives); otherwise a build error suggests `style`.
- Ships in v1 if Stage 3 exit criteria are met, otherwise v1.1 (ROADMAP).

### 6.9 Responsive and adaptive values

Size classes based on the window/surface width (not device): `compact` (< 600 lp), `regular` (600–1199), `wide` (≥ 1200); thresholds configurable in theme.

```tsx
<Grid columns={{ compact: 1, regular: 2, wide: 4 }} gap="md" />
const size = useSizeClass();
```

Any style value MAY be a size-class object. Platform-conditional values use `Platform.select` (§12.2), not style keys.

### 6.10 Unsupported CSS (explicit)

Selectors, cascade, `!important`, pseudo-elements, `float`, block/inline formatting, tables layout, `position: fixed`/`sticky` (sticky planned), CSS variables (use tokens), media queries (use size classes), `calc()`, arbitrary units. TypeScript rejects them; dev runtime warns; docs list alternatives.

---

## 7. Theming

```ts
// src/theme/index.ts
import { defineTheme, baseTheme } from "@tallo/styles";

export const theme = defineTheme({
  extends: baseTheme,
  colors: {
    light: { accent: "#3b5bdb", surface: "#ffffff" },
    dark:  { accent: "#91a7ff", surface: "#1c1c1f" },
  },
  space: { md: 12 },
  components: {
    Button: { base: { borderRadius: "md" }, variants: { primary: { backgroundColor: "accent" } } },
  },
});
```

- `App` accepts `theme` and `colorScheme` (`"system" | "light" | "dark"`, default `"system"`).
- `useTheme()`, `useColorScheme()`, `useSystemPreferences()` (`reducedMotion`, `highContrast`, `fontScale`, `accentColor`).
- Platform themes (`macosTheme`, `windowsTheme`, `linuxTheme`) are provided and selected automatically unless the app sets `platformTheme={false}` for a fully custom look.
- High-contrast mode: themes MUST provide a `highContrast` palette or inherit the base one; focus rings never disappear.
- Theme switching at runtime re-resolves styles in the runtime without re-rendering React.

---

## 8. Events

### 8.1 Event objects

All events share `{ type, target: Handle, currentTarget: Handle, timestamp, stopPropagation() }`.

| Event | Fields |
|---|---|
| `PressEvent` | `pointerType: "mouse" \| "touch" \| "pen" \| "keyboard" \| "assistive"`, `x`, `y` (local), `modifiers` |
| `PointerEvent` | `pointerId`, `pointerType`, `x`, `y`, `screenX`, `screenY`, `buttons`, `pressure`, `modifiers` |
| `KeyEvent` | `key` (logical, e.g. `"a"`, `"Enter"`), `code` (physical, e.g. `"KeyA"`), `modifiers` (`shift`, `ctrl`, `alt`, `meta`, `mod`), `repeat`, `isComposing` |
| `FocusEvent` | `focusVisible`, `relatedTarget` |
| `ScrollEvent` | `offset {x,y}`, `contentSize`, `viewportSize` |
| `LayoutEvent` | `x`, `y`, `width`, `height` (relative to parent) |
| `DragEvent` / `DropEvent` | `data: DataTransfer` (`types`, `getText()`, `getFiles()`), `operation` |

### 8.2 Handlers

| Handler | Components | Notes |
|---|---|---|
| `onPress`, `onLongPress` | Pressable-based | Press fires on release inside; keyboard and AT activate too |
| `onPressIn`, `onPressOut` | Pressable-based | |
| `onHoverIn`, `onHoverOut` | all | Desktop/web; no-op on touch |
| `onPointerDown/Move/Up/Cancel` | all | Low level |
| `onKeyDown`, `onKeyUp` | focusable | Informational (see §8.4) |
| `onFocus`, `onBlur` | focusable | |
| `onScroll` | ScrollView, List | |
| `onLayout` | all | |
| `onDragStart`, `onDrop`, `onDragEnter`, `onDragLeave` | with `draggable` / `acceptsDropTypes` | |

### 8.3 Propagation

Capture (`onPressCapture`, `onKeyDownCapture`) → target → bubble, through the component tree (including portals, which bubble to their React parent). `stopPropagation()` stops further JS handlers.

### 8.4 Default actions and cancellation (differs from DOM)

Handlers run asynchronously in the JS thread, so **they cannot synchronously prevent runtime default actions**. Instead, cancellable behaviours are declared:

| Need | API |
|---|---|
| Handle a key combo and stop default | `shortcuts={{ "Mod+S": save, "Escape": close }}` on any focusable or window; matched in runtime; prevents default |
| Accept or reject drops | `acceptsDropTypes={["files", "text"]}` — declared data types, checked in the runtime during the drag |
| Prevent window close | `onCloseRequested={async () => boolean}` |
| Prevent dialog dismiss | `dismissOnEscape={false}`, `dismissOnOutsidePress={false}` |
| Block text input characters | `inputFilter="digits" \| RegExp` (runtime-side) or controlled `value` |

### 8.5 Keyboard shortcuts

Syntax: `"Mod+Shift+K"`, `"Alt+ArrowLeft"`, `"F5"`. Scopes: focused component → nearest ancestor with `shortcuts` → window → app menus. Conflicts with OS-reserved shortcuts produce a dev warning.

---

## 9. Focus and keyboard navigation

- Focusable by default: all inputs, buttons, links, list items (roving), tabs.
- `focusable={true|false}` on any component; `focusOrder={n}` within the nearest `FocusScope`.
- `FocusScope` (`trapped`, `restoreFocus`, `autoFocus`) — used internally by `Dialog`, `Popover`.
- Tab/Shift+Tab traverse; arrows navigate within composite widgets (radio groups, lists, menus, tabs).
- `useFocusManager()` → `focusNext()`, `focusPrevious()`, `focusFirst()`.
- Focus visibility follows platform heuristics; focus rings are never removable without providing an alternative indicator (lint).

---

## 10. Accessibility contract

- Every built-in component maps to a platform role (button, checkbox, switch, radio, slider, textbox, list, listitem, tab, tabpanel, dialog, alertdialog, menu, menuitem, progressbar, image, heading, link, separator, group, …).
- Names are computed from `label`, text content, or `accessibilityLabel`, in that order. Inputs without a name are type errors.
- `Text variant="title" | "heading"` exposes heading role with `level` (overridable via `headingLevel`).
- `useAnnounce()` → `announce(message, "polite" | "assertive")`.
- `accessibilityActions` + `onAccessibilityAction` for custom actions.
- Hit targets SHOULD be at least 24×24 lp; lint warns for smaller interactive components.
- Colour contrast checked by devtools against WCAG 2.2 AA.
- `@tallo/testing` queries are role-first (`getByRole("button", { name: "Save" })`) so tests encourage accessible UIs.

---

## 11. Platform APIs

All imported from `@tallo/ui`. All async APIs return promises and reject with `TalloError { code: "Unsupported" | "PermissionDenied" | "Cancelled" | "NotFound" | "Failed", message }`.

| Module | API (abridged) | Portability |
|---|---|---|
| `app` | `quit()`, `relaunch()`, `version`, `name`, `onOpenUrl(cb)`, `onOpenFiles(cb)`, `setBadge(n)` | Portable/Adapted |
| `windows` | `openWindow(routeOrId, params)`, `getCurrentWindow()` → `setTitle`, `setSize`, `center`, `minimize`, `maximize`, `setFullscreen`, `focus`, `close` | Desktop |
| `dialog` | `openFile({ filters, multiple })`, `saveFile({ defaultName, filters })`, `openDirectory()`, `message({ title, message, kind, buttons })` | Adapted (native) |
| `clipboard` | `readText()`, `writeText()`, `readImage()`, `writeImage()`, `hasText()` | Portable |
| `notifications` | `requestPermission()`, `show({ title, body, actions })` | Adapted |
| `shell` | `openUrl(url)`, `openPath(path)`, `revealInFolder(path)` | Adapted |
| `fs` | `readText(file)`, `writeText(file, text)`, `readBytes`, `writeBytes`, `stat`, `list` — only for `FileHandle`s from dialogs/drops or `paths.*` scopes | Adapted |
| `paths` | `appData`, `appConfig`, `appCache`, `temp`, `documents` (scoped) | Portable |
| `storage` | `kv.get/set/delete` (small persistent key–value store) | Portable |
| `secureStorage` | `get/set/delete` (OS keychain / Credential Manager / Secret Service) | Adapted |
| `tray` | `<TrayIcon icon tooltip menu onPress>` | Desktop |
| `globalShortcuts` | `register("Mod+Shift+Space", cb)` | Desktop, capability |
| `system` | `platform`, `os`, `arch`, `locale`, `preferences`, `onPreferencesChange` | Portable |
| `capabilities` | `has("tray")`, `require("tray")` | Portable |

`fetch`, `URL`, `TextEncoder`, `AbortController`, `setTimeout`, `queueMicrotask`, `crypto.getRandomValues`, `console` are provided as standard globals. `localStorage`, `document`, `window` are **not** provided.

### 11.1 Capabilities manifest

```ts
// tallo.config.ts
import { defineConfig } from "@tallo/cli";

export default defineConfig({
  app: { id: "com.example.notes", name: "Notes", version: "1.0.0" },
  capabilities: ["dialog", "clipboard", "notifications", "fs:user-selected", "secureStorage", "tray"],
});
```

Calls to undeclared capabilities reject with `PermissionDenied` and a dev message showing how to declare them. The same manifest becomes mobile permission declarations later.

---

## 12. Platform-specific code

### 12.1 Platform files

Resolution order for `import "./Toolbar"` on macOS: `Toolbar.macos.tsx` → `Toolbar.desktop.tsx` → `Toolbar.native.tsx` (future: desktop + mobile) → `Toolbar.tsx`. Equivalent for `.windows`, `.linux`, and later `.ios`, `.android`, `.mobile`, `.web`. Devtools and `tallo info --resolve ./Toolbar` show which file was used.

### 12.2 Runtime selection

```ts
import { Platform } from "@tallo/ui";

const radius = Platform.select({ macos: 10, windows: 4, default: 6 });
if (capabilities.has("tray")) { /* ... */ }
```

Prefer capabilities over platform names for behaviour; use platform names for appearance only.

---

## 13. Refs and handles

`useRef<BoxHandle>()` etc. Handles are stable for a node's lifetime.

| Handle | Methods |
|---|---|
| All | `measure(): Promise<Rect>` (window-relative), `measureInWindow()`, `focus()`, `blur()`, `isFocused()` |
| `ScrollViewHandle` | `scrollTo`, `scrollToEnd`, `scrollIntoView` |
| `TextFieldHandle` | `select`, `setSelection`, `getSelection`, `getValue`, `clear` |
| `ListHandle` | `scrollToIndex`, `scrollToKey` |
| `WindowHandle` | window methods (§11) |

`measure` is async because layout lives in the runtime. Native OS handles are not exposed in v1; `NativeView` (post-v1) defines a separate, documented path.

---

## 14. Hooks reference (summary)

| Hook | Returns |
|---|---|
| `useTheme()`, `useColorScheme()`, `useSystemPreferences()` | theme values, scheme, OS preferences |
| `useSizeClass()`, `useWindowSize()` | responsive information |
| `useWindow()` | current `WindowHandle` |
| `useNavigation()`, `useRoute()` | navigation API, typed params |
| `useFocusManager()` | focus helpers |
| `useAnnounce()` | screen reader announcements |
| `useToast()` | toasts |
| `useAnimatedValue(initial)` + `animate(value, to, config)` | runtime-driven animation |
| `useShortcut(combo, handler, options)` | scoped shortcut |
| `useAppLifecycle({ onActivate, onDeactivate, onBeforeQuit })` | lifecycle |
| `useCapability(name)` | `boolean` |

---

## 15. Animation API

```tsx
const x = useAnimatedValue(0);
<Box style={{ transform: [{ translateX: x }] }} />;
animate(x, 200, { type: "spring", stiffness: 300, damping: 30 });
```

- Animated values are runtime-owned; reading `x.value` in JS returns the last sampled value.
- `animate` returns a promise resolving on completion or rejecting on cancel.
- `Presence` component (post-v1) for exit animations.

---

## 16. Testing API

```tsx
import { render, screen, user } from "@tallo/testing";

test("submits name", async () => {
  const onSubmit = vi.fn();
  render(<NameForm onSubmit={onSubmit} />);
  await user.type(screen.getByRole("textbox", { name: "Your name" }), "Ada");
  await user.press(screen.getByRole("button", { name: "Continue" }));
  expect(onSubmit).toHaveBeenCalledWith("Ada");
});
```

- Runs on the headless backend: real runtime tree, styles, layout and semantics; no window or GPU.
- Queries: `getByRole`, `getByLabel`, `getByText`, `getByTestId` (+ `query*`, `find*`).
- Interactions: `user.press`, `user.type` (including IME composition simulation), `user.keyboard("Mod+S")`, `user.scroll`, `user.hover`.
- Assertions: `toHaveLayout({ width: 200 })`, `toHaveStyle`, `toBeFocused`, `toHaveAccessibleName`, `toBeAccessible()` (runs a11y checks).
- Platform mocks: `mockCapabilities({ tray: false })`, `mockPlatform("windows")`, `mockDialog.openFile.resolve([...])`.
- Works with Vitest (primary) and Jest.

---

## 17. Compatibility

### 17.1 React

| Item | Policy |
|---|---|
| React | One supported major per Tallo minor (initially React 19.x); exact range in `peerDependencies` |
| JSX | Automatic runtime (`jsxImportSource: "react"`) |
| TypeScript | Latest two minors at release time |
| StrictMode | Supported (double-invocation safe) |
| Concurrent features | `useTransition`, `useDeferredValue` supported once tested; listed in matrix |
| Suspense | `lazy()` code-splitting and data Suspense supported; resource (image) Suspense post-v1 |
| Server Components, `react-dom`, `react-dom/server` | Not supported |

### 17.2 npm packages

| Works | Doesn't |
|---|---|
| Pure JS/TS logic: state (Zustand, Redux, Jotai, TanStack Query), validation (Zod, Valibot), dates (date-fns), utilities | Anything importing `react-dom` or touching `document`/`window` |
| React libraries with no DOM dependency (React Hook Form core via refs/controllers) | DOM component libraries (MUI, Chakra, shadcn/ui, Radix DOM) |
| `fetch`-based clients | Node built-ins (`fs`, `path`, `child_process`) — use Tallo APIs |

`tallo doctor --deps` scans dependencies for DOM/Node usage and reports likely incompatibilities.

### 17.3 Platform support matrix

Published per release in docs: OS versions, architectures, GPU backends, per-component and per-API status. "Supported" means CI-tested on that platform.

---

## 18. Configuration (`tallo.config.ts`)

```ts
export default defineConfig({
  app: { id, name, version, description, copyright, icon: "assets/icon.png" },
  entry: "src/main.tsx",
  capabilities: [...],
  windows: { defaults: { minSize: { width: 480, height: 320 } } },
  fonts: [{ family: "Inter", src: "assets/fonts/Inter.ttf" }],
  icons: { set: "lucide" },
  styles: { utilities: true },
  targets: {
    macos:   { minimumVersion: "12.0", category: "public.app-category.productivity", signing: { identity: env("MAC_SIGN_ID") } },
    windows: { installer: "msi", signing: { certificate: env("WIN_CERT") } },
    linux:   { packages: ["appimage", "deb"] },
  },
  runtime: "prebuilt", // or "custom" when using native modules
});
```

Config is typed and validated; unknown keys are errors.

---

## 19. CLI

| Command | Purpose |
|---|---|
| `npm create tallo@latest` | Scaffold from template (`minimal`, `app`, `multi-window`) |
| `tallo dev` | Run with fast refresh, devtools socket, error overlay |
| `tallo build` | Production bundle + bytecode + assets |
| `tallo package [--target]` | Installers for the current OS (cross-packaging documented limits) |
| `tallo test` | Run Vitest with the Tallo environment |
| `tallo doctor` | Check toolchain, OS deps, signing setup, dependency compatibility |
| `tallo info` | Versions, resolved config, capability list, platform-file resolution |
| `tallo devtools` | Open inspector |
| `tallo upgrade` | Upgrade framework packages and run codemods |

Errors MUST state: what happened, where (file:line or component stack), why, and how to fix (with a docs link).

---

## 20. Generated project structure

```text
my-app/
├── tallo.config.ts
├── package.json
├── tsconfig.json
├── src/
│   ├── main.tsx
│   ├── app/            # App.tsx, providers, menus
│   ├── screens/
│   ├── components/
│   ├── features/
│   ├── state/
│   ├── theme/
│   └── platform/       # optional *.macos.tsx etc.
├── assets/             # icons, images, fonts
└── tests/
```

No `native/`, `ios/`, `android/` or `web/` folders until those targets exist and the developer opts in (`tallo add-target ios`, future). Templates MUST NOT ship empty placeholder folders for unimplemented targets.

---

## 21. Diagnostics

Development builds detect and report, with component stack and fix suggestion:

- Unknown or unsupported style properties/values; invalid tokens.
- Text outside `Text`; intrinsic HTML elements.
- Inputs or icon buttons without accessible names; images without `alt`.
- Undeclared capability use; unguarded platform API in shared files.
- Layout problems: zero-size scroll content, overflowing text without `maxLines`, conflicting min/max.
- Performance warnings: very large non-virtualised lists, re-render storms, oversized images.
- Deprecated APIs with removal version.

Production builds keep only error-level diagnostics and never crash on unknown props.

---

## 22. Versioning and stability

- SemVer. `0.x` minors may break with migration notes; from `1.0` breaking changes only in majors.
- API stability levels: `experimental` (prefixed `unstable_` or flagged), `preview`, `stable`, `deprecated` (warns, removed no earlier than next major).
- Codemods ship with `tallo upgrade` for every breaking change where automatable.
- Runtime binary and JS packages share one version number; mismatch is a startup error.

---

## 23. Future-target behaviour notes

| Area | Desktop (now) | Mobile (future) | Web (future) |
|---|---|---|---|
| `Window` | OS window | Single scene; additional `Window`s ignored with warning unless platform supports multi-window | Single page; `openWindow` opens new tab/window |
| `MenuBar` | Native menus | Not rendered; items available via `useMenuCommands()` for in-app UI | Not rendered |
| `ContextMenu` | Native context menu | Long-press action sheet | Custom-drawn DOM menu |
| `Dialog` | In-window modal | Sheet/fullscreen per size class | DOM `<dialog>` semantics |
| `TextField` | Runtime-drawn + IME | Platform keyboard types from `type` | `<input>` |
| `Navigator` | In-window stack | Native-style transitions, back gesture | URL routing |
| `SafeArea` | Zero insets | Device insets | `env(safe-area-inset-*)` |
| `hovered` styles | Active | Inactive | Active |
| `secureStorage` | Keychain/Credential Manager/Secret Service | Keychain/Keystore | `Unsupported` |
| `fs` | Scoped files | App sandbox + document picker | File System Access API where available |

These notes are design intent, recorded so v1 APIs do not accidentally block them.

---

## 24. Spec maintenance rules

- Every public API change updates this document (or the relevant `docs/spec/*.md`) in the same PR.
- New style properties MUST include desktop/web/mobile mappings.
- New components MUST include the §4.12 documentation and a portability class.
- API review checklist (in `CONTRIBUTING.md`) is required for PRs labelled `public-api`.
