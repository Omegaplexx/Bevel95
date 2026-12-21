# External Win32 frames: local experiment

Standalone experiment based on upstream `f4d3538aa6f0`, branch
`prototype/foreign-window-frame`. It does not change the taskbar or install
anything. Target styles, system colors, registry and application code are
untouched. No DLL injection or Explorer hooks.

## Run

The current development machine has Rust GNU/MinGW. Build:

```powershell
cargo +stable-x86_64-pc-windows-gnu build -p bevel95 --example foreign_frame --target x86_64-pc-windows-gnu
```

Launchers under `tools/dev`:

- `foreign-frame-all-demo.cmd`: all compatible windows, including new windows.
- `foreign-frame-notepad-demo.cmd`: a new classic Notepad on this machine.
- `foreign-frame-demo.cmd`: a new Character Map.

All demos run **without a time limit**. **Ctrl+Shift+F10** removes all frames.
Only one instance runs. A second launch prints an already-running explanation
and exits successfully without launching another target or overlay.
Single-process mode also exits when its last target closes. All-window mode
remains running until explicitly stopped. Nothing is installed at startup.

```powershell
.\target\x86_64-pc-windows-gnu\debug\examples\foreign_frame.exe --all --theme auto
.\target\x86_64-pc-windows-gnu\debug\examples\foreign_frame.exe --all --theme win7
.\target\x86_64-pc-windows-gnu\debug\examples\foreign_frame.exe --pid 1234 --theme win2000
.\target\x86_64-pc-windows-gnu\debug\examples\foreign_frame.exe --launch C:\Windows\System32\notepad.exe --theme win95
```

For normal use, open **Bevel95 Settings → General** and enable **Custom window
borders (experimental)**. It is off by default and is stored as
`custom_window_borders = yes|no`. Applying the setting starts the detached frame
companion for the current Bevel95 process; clearing it stops the companion.
Bevel95's own windows are excluded.

The companion deliberately does **not** remove `WS_CAPTION` or replace the
target's window procedure. It paints an opaque classic caption over the
compatible native caption while leaving the native non-client frame in place
underneath. Windows therefore continues to own native move/resize hit testing,
minimize/restore, maximize and edge Snap. If the companion exits, only its own
overlay windows disappear; target application styles are untouched.

The old caption-removal experiment and its journal are no longer part of the
product. The current host makes no foreign-window style changes, so stopping or
crashing it removes only its own overlay windows and leaves the target style
untouched.

`--seconds N` is an optional test timeout only. `--list` prints candidates.
The default (`--theme auto`) reads the running Bevel95 copy's settings without
changing them. Its portable folder is resolved from the actual bar's executable.
The existing bounded state-file reader and config parser supply era, colors,
per-style size and sampling method. The existing preview mapping can supply a
held first-launch look, retaining publisher/path/start-time validation. Changes
are checked every 250 ms; an empty or unreadable file retains the previous look.
`--settings FULL_PATH` provides an explicit read-only source for testing.
`--theme win95|win98|win2000|win7` is an explicit override for isolated demos.
The launchers now use `auto`. Windows 7 currently uses Basic, even with Aero
enabled in Bevel95. Other later styles have not been implemented by this host.
Source: `platform/win/examples/foreign_frame.rs` (host),
`platform/win/examples/foreign_frame/render.rs` (pure rendering).
The example uses the core's existing built-in artwork configuration. No new
runtime dependencies or copied Windows artwork are added. MSVC remains the
upstream supported release toolchain; GNU here is a local experiment.

## Current implementation (2026-12-21)

- Each target has four narrow decorative layered windows (caption, left, right,
  bottom) and a small separate caption-button input surface. No full-window
  transparent bitmap is allocated or uploaded.
- DIBs and memory DCs are retained and grow in buckets. Height-only changes
  reuse the caption pixels; only strips with changed appearance are repainted.
- Positions are applied in a single `DeferWindowPos` batch. Unchanged placement
  is skipped. Events post a coalesced refresh; a moving target gets priority.
- During an active native size/move loop, caption metrics are retained and
  cached system-button bounds translated with the right edge, avoiding repeated
  synchronous accessibility/title-bar queries. The active target is refreshed
  before housekeeping; new-window discovery and settings reads wait until the
  gesture ends. Windows 7 Basic reuses decoded/scaled frame templates and button
  faces. This reduces application work, not cross-process compositor latency.
- Ordinary windows have ordinary Z-order. Overlays are immediately above
  their target and below intervening application/modal windows.
- Geometry comes from a single `WINDOWINFO` snapshot. Physical frame thickness
  comes from the left client/window edge, subtracting a left-side scrollbar
  where present. This avoids legacy DPI virtualization of `cxWindowBorders`
  (Character Map reported 3 while the physical frame was 9). The right and
  bottom client gaps are never used as border widths: they contain scrollbars.
  A separate presentation rectangle trims surplus invisible native margins
  down to 3 logical pixels for fixed windows and 4 for sizable windows. Native
  client edges stay unchanged. A maximized presentation is intersected with the
  monitor's work area: hidden native top/side margins do not clip caption ink.
  Caption height comes from title-bar bounds with a per-DPI metric fallback.
- Fonts use the existing quarter-step DPI scaler. Caption artwork uses the
  same `core::window::paint_frame` and `title_button_rect` as Hearts: 16×14
  logical-pixel buttons, a 16×16 application icon and the same title spacing.
  Long titles are clipped before the first compact button. Maximized windows
  show the Restore glyph and place the full icon/title below the visible top.
  Scale follows Bevel95's per-style size, capped to the available native
  caption height. An explicit theme demo without a size fits the caption
  (38px classic caption: 1.5×, 24×21px controls). Scale is retained across
  width, height and position changes; only DPI/look changes select it again.
  Every control is painted separately at a fixed sampling phase and dimensions:
  resizing from the top-left no longer resamples its edges/glyphs by window width.
  The target's own non-client height is preserved.
- Windows 7 Basic uses the existing `aero_controls::frame_plain` artwork and
  shared Explorer caption geometry/control painter (`folder::seven`). Minimize,
  Maximize/Restore and Close use their original Basic faces/glyphs, Segoe UI
  caption text, application icon, active/inactive and pressed states. Aero/glass
  composition is intentionally not used. The shared APIs are also used by the
  existing folder painter, avoiding a second implementation of the theme parts.
- The application icon is cached from `WM_GETICON`, then class-icon fallbacks;
  the generic application icon is used only if the target supplies none.
- **The four decorative strips have `WS_EX_LAYERED | WS_EX_TRANSPARENT |
  WS_EX_NOACTIVATE`** and answer `HTTRANSPARENT`. The actual window receives
  native caption dragging, double-clicks, border sizing and Snap directly.
  This path still uses no custom window-move implementation.
- The fifth surface receives input over the compact controls and the hidden
  native-button area, so old native buttons cannot be clicked accidentally.
  The native top/right sizing edges remain transparent. Pressed rendering
  updates immediately, dragging out raises the button, and release outside
  cancels. Capture plus physical-button polling handles cross-process capture
  limits. Successful release posts the appropriate `WM_SYSCOMMAND`; only the
  target application is activated, never the overlay. Empty space within the
  former native-button area now starts the target's own caption move loop. A
  single worker temporarily attaches the relevant input queues and posts the
  original non-client caption gesture, then detaches on release/shutdown. The
  overlay does not calculate or apply target movement. Queue posting matters:
  synchronous forwarding lost the initial message position and caused jumps.
  Physical tests cover exact pointer/window displacement, double-click maximize
  and Snap from here. The double-click interval follows Windows' setting.
  Disabled compact buttons remain inert rather than becoming drag points.
- Temporary geometry-read failures retain the last valid surfaces during
  resizing. Actual minimized, hidden or cloaked targets hide their overlays.
  Button-state changes repaint only the caption/input, reusing one caption
  rendering for both; visible windows are not repeatedly shown on every update.
- Minimum-sized windows remain supported. Invalid or unsupported geometry
  is skipped rather than painting over client-drawn application controls.

## Coverage and honest limits

`--all` means **compatible standard Win32 non-client frames on this desktop**,
not every application using a Win32 HWND. A visible system caption and valid
non-client geometry are required. Client-drawn Chromium/Electron/WinUI headers,
custom ribbons, tool/no-activate/RTL windows and inaccessible desktops are
excluded or unsupported. No attempt is made to change privilege levels.
The installed Classic Paint has client-drawn chrome and was rejected. This
machine's classic Notepad and Character Map use compatible system captions.

The renderer does not theme menus, application controls, taskbar thumbnails or
the application content. Caption accessibility, touch, custom frame shapes,
unusual menu behavior, virtual desktops and true mixed-monitor DPI still need
broader testing. A target changing its icon while already attached still uses
the initially cached icon. Caption-button accessibility remains native in the
target and does not currently expose the compact overlay geometry.

**No promise of zero-frame lag:** native application and overlay belong to
different processes and separate composition surfaces. Out-of-context events
arrive asynchronously. The perimeter design reduces work considerably but
cannot guarantee compositor-atomic resize or identical native-frame latency.
Do not describe this as synchronous system-wide skinning.

**Taskbar restore animation:** foreground/show/minimize-end events trigger
refresh, but the public APIs used here do not provide the target's private DWM
animation transform to apply to unrelated overlay windows. During a transition
an overlay can remain at final coordinates or appear when regular visibility
returns. Matching every animation frame is **not implemented or verified**.
System animations are not disabled and no undocumented DWM patch is used.

## Verification

```powershell
cargo +stable-x86_64-pc-windows-gnu test -p bevel95 --example foreign_frame --target x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu clippy -p bevel95 --example foreign_frame --target x86_64-pc-windows-gnu --no-deps -- -D warnings
powershell -NoProfile -File tools\dev\foreign-frame-native-smoke.ps1
powershell -NoProfile -File tools\dev\foreign-frame-native-smoke.ps1 -All
powershell -NoProfile -File tools\dev\foreign-frame-visual-smoke.ps1
powershell -NoProfile -File tools\dev\foreign-frame-visual-smoke.ps1 -Physical
powershell -NoProfile -File tools\dev\foreign-frame-visual-smoke.ps1 -Notepad -Physical
powershell -NoProfile -File tools\dev\foreign-frame-visual-smoke.ps1 -Charmap -Physical
powershell -NoProfile -File tools\dev\foreign-frame-app-gallery.ps1
powershell -NoProfile -File tools\dev\foreign-frame-visual-smoke.ps1 -Notepad -Physical -Theme win7
powershell -NoProfile -File tools\dev\foreign-frame-theme-smoke.ps1
powershell -NoProfile -File tools\dev\foreign-frame-resize-video.ps1 -Label after-win98 -Theme win98
powershell -NoProfile -File tools\dev\foreign-frame-resize-video.ps1 -Label after-win7 -Theme win7
```

On 2026-12-21 the example's eleven deterministic tests passed, including pixel
invariance of all controls at 30 neighboring widths and five scales, in classic
and Basic looks, plus the complete maximized icon and settings style selection.
The native smoke passed in single-process and all-window modes. The physical
visual smoke passed for the dedicated scratch window, classic Notepad and
Character Map (its disabled Maximize and fixed-size nature are respected),
including native left-edge Snap, dragging the actual sizing corner, compact
button actions and cancellation, narrow/maximized states, and 225/225 visible
surface samples per application during programmatic resizing. All runtime
stderr logs were empty. Screenshots accompany each visual state and application.
These are sampled checks; they do not establish zero-frame compositor lag.
Right-caption regressions additionally require the native window to follow a
 96×32px pointer movement without jumping; the sizable-window case also tests
left-edge Snap from that formerly dead area. Exact button rectangles are exposed
on the prototype's own caption HWND, so interaction tests do not duplicate the
theme's hit-test calculations.

## Resize recordings and live look verification

FFmpeg `gdigrab` captured actual top-left native corner drags at 60 fps, in a
1040×720 test-area crop. Each sequence includes slow (2.4 s), medium (850 ms),
fast (160 ms) and repeated fast (100 ms) legs, with both enlargement and shrinking.
Recordings, FFprobe metadata, logs, sampled geometry and decoded frame sheets:

- `target/foreign-frame-resize-video/before/top-left-resize.mp4` (15.05 s).
- `target/foreign-frame-resize-video/after-win98/top-left-resize.mp4` (15.10 s).
- `target/foreign-frame-resize-video/after-win7/top-left-resize.mp4` (15.20 s).
- `target/foreign-frame-resize-video/latency-final/top-left-resize.mp4` (15.10 s,
  Windows 7 Basic, the profiled varied-speed gesture).

The initial scratch recording's sampled hit-box dimensions stayed 24×21; this
alone did not detect width-dependent pixel resampling. The new deterministic
pixel test catches that distinction. After recordings retained 24×21 (classic)
and 39×22 (Basic) across all sampled speeds. Frame sheets are generated by
`tools/dev/foreign-frame-video-review.py`; compressed video pixels are not an
exact rendering oracle and do not establish compositor-atomic resizing.

For the same Windows 7 Basic gesture, application-side profile counts recorded
21 caption queries before the active-resize optimizations and 2 afterwards.
Layout p50/p95 fell from 185/569 µs to 59/258 µs; whole-update p50/p95 from
531/1930 µs to 93/417 µs. Whole-update samples include unchanged/no-redraw
polling passes and are not input-to-photon latency. Render p50 fell from 2136 µs
to 648 µs; upload p50 changed from 359 µs to 396 µs. Final whole-update max was
33.1 ms (render max 25.6 ms), so occasional stalls remain. These short profiles
are descriptive, not a formal benchmark. See
`docs/foreign-frame-native-caption-options.md` for native-caption experiments.

The live-theme smoke changes only a temporary file, on one target and caption
HWND: Windows 98 → Windows 7 Basic → Windows 95 → Windows 7 Basic, with the
expected 20×18 classic / 39×22 Basic controls at configured 1.25×. Empty settings
retain the prior theme, and maximization starts at the work-area top. Actual
screenshots and results are in `target/foreign-frame-theme-smoke`. Physical
Windows 7 tests passed on classic Notepad and Character Map, preserving caption
commands, cancellation, right-caption dragging, native Snap and corner sizing
where the application supports them.

## Experimental native-caption removal

`tools/dev/foreign-frame-caption-probe.ps1` is a reversible visual experiment on
new Notepad and Character Map windows only; it is **not** enabled by the overlay.
Removing `WS_CAPTION` and compensating the outer window rectangle preserved each
test's client rectangle at the same screen coordinates. The former title hit
then became `HTNOWHERE`, so an external frame would need to take ownership of
caption dragging, double-click, Snap and commands. See
`docs/foreign-frame-native-caption-options.md` and the actual screenshots under
`target/foreign-frame-caption-probe`.

Windows has no documented cross-process query that proves a window paints only
the standard system caption. `WS_CAPTION`, `GetTitleBarInfo` and `HTCAPTION` are
useful conservative compatibility signals, not proof that the application has
not custom-painted its header. Consequently this technique is not applied to
`--all` or any existing user window. An opt-in runtime implementation still
needs a separately reviewed fail-closed eligibility policy, original-style
journaling/recovery if the overlay exits unexpectedly, and regression coverage
for native client layout and all caption gestures before deployment.

The native suite uses a dedicated new Win32 scratch window with both horizontal
and vertical non-client scrollbars (`tools/dev/foreign-frame-scratch.ps1`). It
checks all five surfaces, transparent native caption input, interactive compact
buttons, scrollbar exclusion, minimum sizing, stable button dimensions, duplicate
instances, minimize/restore, target styles and shutdown. The all-window case
also opens a new Character Map and captures it.

The visual suite captures actual screen pixels of its own new scratch window
under `target/foreign-frame-visual`: normal, narrow, maximized, pressed,
dragged-out/cancelled, restored, several resize states, minimize and close. It
compares actual pressed/released pixels and exercises each compact command.
Its resize pass samples 45 size changes (225 surface-visibility checks). This
checks unwanted hiding, not compositor-atomic resize or zero-frame latency.

`-Physical` additionally uses guarded `SendInput` on the script's scratch window
to exercise real mouse-down/up, release outside, native caption dragging,
left-edge shell Snap and native corner resizing. The pointer is restored and held buttons released in
cleanup. Posted down/up messages alone do not prove shell Snap behavior.
An ignored native Character Map test remains for its legacy metrics, but the
native smoke now captures the same application as part of discovery.
`-Notepad` runs the visual suite on a newly launched blank classic Notepad;
those screenshots are stored separately under `target/foreign-frame-notepad-visual`.
`-Charmap` stores its fixed-window run under `target/foreign-frame-charmap-visual`.
The gallery launches new instances of Notepad, Character Map, winver, ODBC and
System Properties; further probes included MMC and Volume Mixer. Notepad,
Character Map, winver and Volume Mixer accepted five overlay surfaces. ODBC,
System Properties and MMC did not accept attachment in this session; their
screenshots are retained as excluded cases, not reported as themed successes.
The write.exe stub did not retain a visible window in the launched process.
No settings were applied in any system dialog.

`foreign_frame_reference` is a separate read-only comparison example using the
actual Hearts form in Bevel95's own kit host, at a supplied quarter-scale
(default 6 = 1.5×). It saves no scores or settings. Its actual window screenshot
is under `target/foreign-frame-app-gallery/bevel95-hearts-reference-150.png`.

Earlier synthetic previews and the superseded full-surface implementation were
removed from `target` after the latency work; neither was a running-window
capture. Full-workspace Clippy remains blocked by upstream
`core/src/paint_app/text_tool.rs:114` (`needless_range_loop`).

Microsoft references:

- https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-windowinfo
- https://learn.microsoft.com/en-us/windows/win32/menurc/wm-gettitlebarinfoex
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-deferwindowpos
- https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute
