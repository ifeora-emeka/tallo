---
paths:
  - "crates/tallo-desktop/**"
  - "crates/tallo-render/**"
  - "crates/tallo-platform/**"
---

# Platform backend rules

- `tallo-desktop` is the only crate that may depend on winit, muda, rfd, arboard, tray-icon, `windows`, `objc2` or `zbus` (`deny.toml` wrappers). `tallo-render` owns wgpu and Vello.
- `tallo-platform` holds traits and capability types only, with no OS code.
- All windowing/AppKit calls run on the main thread (macOS requirement). Never spawn UI work elsewhere.
- Behaviour is gated by capabilities, never by OS-name checks in shared code.
- `SurfaceInfo` always carries safe-area insets and orientation (zero/landscape on desktop) (ARCHITECTURE §16.1).
- Linux: test window and IME changes on both Wayland and X11 (`WAYLAND_DISPLAY=` forces X11).
- Never claim a platform works unless it ran there or CI ran it. State "untested on …" plainly.
- "Native" means OS surfaces (menus, dialogs, tray, clipboard), never framework-drawn controls.
