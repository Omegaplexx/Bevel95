# Foreign caption rendering: verified options

Local prototype notes, December 21, 2026. The external frame host deliberately
does **not** remove `WS_CAPTION`: the explicitly experimental Bevel95 Settings
checkbox remains off by default, but when enabled it paints an opaque custom
caption over compatible native captions and leaves native non-client behavior
intact. The experiments below use only new scratch
Notepad and Character Map instances, restore attributes/styles in `finally`, and
verify the original window styles before those scratch windows are closed.

## Supported APIs and their limits

- `SetWindowThemeAttribute(WTA_NONCLIENT, WTA_OPTIONS)` can suppress the title
  text (`WTNCA_NODRAWCAPTION`) and icon (`WTNCA_NODRAWICON`). `WTNCA_NOSYSMENU`
  suppresses the system-icon menu, not the three caption buttons. These options
  are not a switch making the full native title bar transparent.
- `SetWindowLongPtr(GWL_STYLE)` can remove `WS_CAPTION` on windows of a process
  not above the caller in the UIPI hierarchy. Apply frame changes through
  `SetWindowPos(..., SWP_FRAMECHANGED)`. This removes native non-client geometry,
  changing the client rectangle and caption hit testing, rather than hiding
  only the pixels. A target can also change its own style later.
- `DwmSetWindowAttribute(DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED)` disables
  DWM non-client rendering. This is not a documented promise of a transparent
  caption: the target/default window procedure can draw a non-DWM frame.
- The documented complete custom-frame approach handles `WM_NCCALCSIZE`,
  `WM_NCHITTEST`, painting and activation in the target's window procedure.
  `SetWindowSubclass` cannot install a subclass across threads; replacing the
  procedure of another process is not the supported external-overlay model.

The current opaque overlay conceals native drawing while both surfaces are
aligned. Keeping the native caption underneath is intentional: it preserves
Windows' own `WM_NCCALCSIZE`, `WM_NCHITTEST`, minimize/restore, resize, and
Snap behavior. A truly transparent overlay would blend with the native caption
still underneath. For Aero Glass this requires control/cooperation inside the target
(or a separately scoped in-process integration), plus layout/hit-testing and
recovery. A public universal external hide-chrome/preserve-geometry switch has
not been identified.

## Actual experiments

`tools/dev/foreign-frame-caption-probe.ps1` uses freshly launched scratch
targets, capturing each state under `target/foreign-frame-caption-probe` with
geometry/hit-test results. The probe restores styles/attributes before closing
its test windows.

| Newly launched target | Native client top | Removed WS_CAPTION (no compensation) | Removed + compensated client |
|---|---:|---:|---:|
| Notepad | 183 | 153; HTMENU | client top stays 183; HTNOWHERE |
| Character Map | 158 | 120; HTCLIENT | client top stays 158; HTNOWHERE |

Window origins were (200,120). Suppressing title text/icon returned S_OK, kept
both client rectangles and HTCAPTION, and screenshots changed only around the
native title/icon. The native caption background and buttons remained. Disabling
DWM rendering returned S_OK and changed the caption's appearance without
removing its client offset. Restoring all test attributes/styles produced
identical caption pixels and original client rectangles.

### Removing caption style while preserving client coordinates (not used)

The probe also clears `WS_CAPTION`, applies `SWP_FRAMECHANGED`, then repositions
and resizes each **new scratch window** so its client rectangle stays at the
original screen coordinates. On these Notepad and Character Map builds, the
client rectangle was preserved exactly, although the outer window necessarily
moved/shrank. `WM_NCHITTEST` at the former title-bar point then returned
`HTNOWHERE` (0), not `HTCAPTION` (2); a Bevel95 overlay would have to provide
caption dragging/system commands itself. The original style was restored before
each scratch application closed. See the additional
`*-remove-caption-preserve-client.png` screenshots and `results.txt` rows.

This demonstrates a geometry-compensation technique, **not** safe compatibility
for arbitrary windows. Standard style bits and native `HTCAPTION` results cannot
prove that an app has not custom-painted its title bar. Windows exposes no
documented cross-process query that authoritatively answers “does this app draw
the standard caption?” A conservative heuristic can reject obvious client-drawn
and unusual non-client windows, but cannot guarantee the requested distinction.
The old runtime style-changing experiment is retained in this document only as
a record of why the normal frame host no longer changes target styles.
The old runtime style-changing experiment is not shipped by the current host.
This avoids the undocumented cross-process behavior that caused cropped headers
after minimize/restore and lost native Snap behavior.

## Bevel95 recovery audit

The existing `restore-taskbar.exe --watch` process continues to recover
Bevel95's taskbar state. The current external frame host does not modify a
foreign window's style, so it needs no additional caption journal or crash
recovery service: if the host exits, its own overlay windows are destroyed and
the target's native frame remains intact.

The caption-removal experiments below are retained for reference only. They
must not be applied to arbitrary user windows as part of the normal checkbox
path: removing the caption drops native hit testing and requires the overlay to
reimplement dragging, commands, Snap, geometry compensation, and recovery.

## Resize work completed

- While a native move/size loop is active, keep measured caption metrics and
  translate cached native button bounds with the right edge. Avoid repeated
  synchronous `WM_GETTITLEBARINFOEX` queries (50 ms timeout) while sizing.
- Refresh the active target before housekeeping; defer unrelated new-window
  discovery and settings-file reads until the gesture ends.
- Reuse decoded/scaled Basic frame templates and fixed button faces. Stretch
  only their long middle/edge spans; retain opaque backgrounds under ClearType.
- Update diagnostic geometry only when appearance/size actually changes.
- Retain event-coalesced updates and native input. The WinEvent callback is
  out-of-context, hence asynchronous. `WM_TIMER` is a low-priority fallback,
  not a display synchronization primitive.

`--profile` records layout, rendering, upload and whole-update CPU wall times
in microseconds on exit. `foreign-frame-resize-video.ps1 -Theme win7 -Profile`
records the same varied-speed top-left corner gesture with FFmpeg at 60 fps.
These are application-side timings, not input-to-photon latency or proof of
atomic target/overlay composition. Separate processes/surfaces can still be
presented in different DWM frames.

## Microsoft documentation

- https://learn.microsoft.com/en-us/windows/win32/api/uxtheme/nf-uxtheme-setwindowthemeattribute
- https://learn.microsoft.com/en-us/windows/win32/controls/wtnca
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowlongptrw
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos
- https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmncrenderingpolicy
- https://learn.microsoft.com/en-us/windows/win32/dwm/customframe
- https://learn.microsoft.com/en-us/windows/win32/api/commctrl/nf-commctrl-setwindowsubclass
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook
- https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-timer
