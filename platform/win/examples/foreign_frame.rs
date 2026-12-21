//! External classic frames. Experimental: no injection, target style changes or registry writes.
//! `--all` decorates compatible standard captions on this desktop. Ctrl+Shift+F10 exits.
#[path = "foreign_frame/render.rs"]
mod render;
#[path = "foreign_frame/settings.rs"]
mod settings;
#[path = "foreign_frame/seven.rs"]
mod seven;
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::window::TitleButton;
use render::{Appearance, CaptionButton, Layout};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetDoubleClickTime, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, ReleaseCapture,
    SetCapture, UnregisterHotKey, VK_ESCAPE, VK_LBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "Bevel95ForeignFramePrototype";
const NAME: &str = "Bevel95 foreign frame prototype";
const REFRESH: u32 = WM_APP + 41;
const MOVE_FLUSH: u32 = WM_APP + 42;
const CANCEL_PRESS: u32 = WM_APP + 43;
const CAPTION_DRAG: u32 = WM_APP + 44;
static FRAME_ENABLE_EPOCH: AtomicUsize = AtomicUsize::new(0);
static CONTROL: AtomicIsize = AtomicIsize::new(0);
static DIRTY: AtomicBool = AtomicBool::new(false);
static MOVING: AtomicIsize = AtomicIsize::new(0);
static CHANGED: AtomicIsize = AtomicIsize::new(0);
static CAPTION_BRIDGE_ACTIVE: AtomicBool = AtomicBool::new(false);
static PROFILE: AtomicBool = AtomicBool::new(false);
static CAPTION_QUERIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[derive(Default)]
struct Profile {
    layout: Vec<u64>,
    render: Vec<u64>,
    upload: Vec<u64>,
    total: Vec<u64>,
}
impl Profile {
    fn add(values: &mut Vec<u64>, started: Instant) {
        if PROFILE.load(Ordering::Relaxed) {
            values.push(started.elapsed().as_micros() as u64);
        }
    }
    fn describe(values: &mut [u64]) -> String {
        if values.is_empty() {
            return "n=0".into();
        }
        values.sort_unstable();
        format!(
            "n={} p50={}us p95={}us max={}us",
            values.len(),
            values[values.len() / 2],
            values[(values.len() - 1) * 95 / 100],
            values[values.len() - 1]
        )
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        if PROFILE.load(Ordering::Relaxed) {
            println!(
                "PROFILE layout: {}; render: {}; upload: {}; total: {}; caption_queries={}",
                Self::describe(&mut self.layout),
                Self::describe(&mut self.render),
                Self::describe(&mut self.upload),
                Self::describe(&mut self.total),
                CAPTION_QUERIES.load(Ordering::Relaxed)
            );
        }
    }
}
struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: one handle owned by this guard, no recursive mutex ownership.
        unsafe { CloseHandle(self.0) };
    }
}
fn instance() -> std::io::Result<Option<Instance>> {
    let name = wide(r"Local\Bevel95.ForeignFramePrototype");
    // SAFETY: named lifetime guard, initial ownership is false.
    let (handle, already) = unsafe {
        let h = CreateMutexW(null(), 0, name.as_ptr());
        (h, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    let guard = Instance(handle);
    if already {
        drop(guard);
        Ok(None)
    } else {
        Ok(Some(guard))
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn packed_screen_point(point: POINT) -> LPARAM {
    ((point.y as u16 as u32) << 16 | point.x as u16 as u32) as i32 as isize
}
fn caption_handoff_point(cursor: Option<POINT>, queued: LPARAM) -> LPARAM {
    cursor.map_or(queued, packed_screen_point)
}
fn pid(hwnd: HWND) -> u32 {
    let mut id = 0;
    // SAFETY: typed output buffer; invalid window returns zero.
    unsafe { GetWindowThreadProcessId(hwnd, &mut id) };
    id
}
fn title(hwnd: HWND) -> String {
    let mut text = [0u16; 1024];
    // SAFETY: bounded output; native cross-process title retrieval does not invoke target code.
    let n = unsafe { GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}
fn application_icon(hwnd: HWND) -> Option<Arc<Icon>> {
    // SAFETY: bounded system messages and borrowed icon handles, never destroyed here.
    unsafe {
        for kind in [ICON_SMALL2, ICON_SMALL, ICON_BIG] {
            let mut handle = 0;
            if SendMessageTimeoutW(hwnd, WM_GETICON, kind as usize, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 30, &mut handle)
                != 0
                && handle != 0
                && let Some(icon) = bevel_winkit::icon::icon_pixels_fitted(handle as HICON)
            {
                return Some(Arc::new(icon));
            }
        }
        for index in [GCLP_HICONSM, GCLP_HICON] {
            let handle = GetClassLongPtrW(hwnd, index);
            if handle != 0
                && let Some(icon) = bevel_winkit::icon::icon_pixels_fitted(handle as HICON)
            {
                return Some(Arc::new(icon));
            }
        }
        bevel_winkit::icon::icon_pixels_fitted(LoadIconW(null_mut(), IDI_APPLICATION)).map(Arc::new)
    }
}
fn standard(hwnd: HWND) -> bool {
    // SAFETY: read-only queries. Custom/client-drawn chrome is also rejected by layout().
    unsafe {
        if pid(hwnd) == std::process::id() || IsWindowVisible(hwnd) == 0 {
            return false;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let eligible=style & WS_CAPTION == WS_CAPTION
            && style & WS_CHILD == 0
            && ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYOUTRTL) == 0;
        eligible
    }
}
unsafe extern "system" fn enumerate(hwnd: HWND, data: LPARAM) -> i32 {
    if standard(hwnd) {
        // SAFETY: synchronous EnumWindows callback, Vec lives throughout enumeration.
        unsafe { &mut *(data as *mut Vec<usize>) }.push(hwnd as usize);
    }
    1
}
fn windows() -> Vec<usize> {
    let mut result = Vec::new();
    // SAFETY: live Vec and synchronous callback.
    unsafe { EnumWindows(Some(enumerate), &mut result as *mut Vec<usize> as isize) };
    result
}
fn layout(hwnd: HWND, previous: Option<&Layout>) -> Option<Layout> {
    let mut info = WINDOWINFO { cbSize: size_of::<WINDOWINFO>() as u32, ..Default::default() };
    let mut cloaked = 0u32;
    // SAFETY: read-only native geometry with correctly sized output structures.
    unsafe {
        if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return None;
        }
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
        if cloaked != 0 || GetWindowInfo(hwnd, &mut info) == 0 {
            return None;
        }
        // One WINDOWINFO snapshot for bounds and actual frame thickness. In
        // particular, rcClient->rcWindow gaps also contain scrollbars, not frame.
        let bounds = info.rcWindow;
        let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        let dpi = GetDpiForWindow(hwnd).max(96);
        let sizing = MOVING.load(Ordering::Relaxed) == hwnd as isize;
        let stable = previous
            .filter(|p| sizing && p.dpi == dpi && p.style == info.dwStyle && p.maximized == (IsZoomed(hwnd) != 0));
        let mut title_info = TITLEBARINFO { cbSize: size_of::<TITLEBARINFO>() as u32, ..Default::default() };
        let measured_top = if let Some(p) = stable {
            p.top
        } else if GetTitleBarInfo(hwnd, &mut title_info) != 0 {
            title_info.rcTitleBar.bottom - bounds.top
        } else {
            0
        };
        let top = if (18..=240).contains(&measured_top) && measured_top <= info.rcClient.top - bounds.top {
            measured_top
        } else {
            info.cyWindowBorders as i32 + GetSystemMetricsForDpi(SM_CYCAPTION, dpi)
        };
        if info.rcClient.top - bounds.top < top - 2 {
            return None;
        } // Client-drawn chrome.
        // No invented 160px minimum: applications choose their own native minimum.
        if !geometry_ok(width, height, top) {
            return None;
        }
        let maximized = IsZoomed(hwnd) != 0;
        // Legacy DPI-unaware dialogs can report cxWindowBorders=3 while both
        // rectangles are physical pixels (9 here). Derive the physical side
        // thickness from the left edge, subtracting a left scrollbar if present.
        let mut left = info.rcClient.left - bounds.left;
        if info.dwExStyle & WS_EX_LEFTSCROLLBAR != 0 {
            let mut scroll = SCROLLBARINFO { cbSize: size_of::<SCROLLBARINFO>() as u32, ..Default::default() };
            if GetScrollBarInfo(hwnd, OBJID_VSCROLL, &mut scroll) != 0 && scroll.rgstate[0] & 0x8000 == 0 {
                left -= scroll.rcScrollBar.right - scroll.rcScrollBar.left;
            }
        }
        let left = left.clamp(0, width / 2);
        let bottom = left.clamp(0, height - top);
        let mut at = Layout {
            x: bounds.left,
            y: bounds.top,
            width,
            height,
            top,
            left,
            right: left,
            bottom,
            dpi,
            title: stable.map_or_else(|| title(hwnd), |p| p.title.clone()),
            style: info.dwStyle,
            maximized,
            active: GetForegroundWindow() == hwnd,
            controls: Vec::new(),
            icon: previous.and_then(|old| old.icon.clone()),
            appearance: previous.map_or_else(Appearance::default, |p| p.appearance),
            caption_scale: previous.map_or(bevel_core::scale::Scale::ONE, |p| p.caption_scale),
            visible: None,
        };
        let reuse = previous
            .filter(|old| old.width == width && old.dpi == dpi && old.style == at.style && old.maximized == maximized);
        let same_metrics = previous.filter(|old| old.dpi == dpi && old.style == at.style && old.maximized == maximized);
        if let Some(old) = reuse {
            at.top = old.top;
            at.controls = old.controls.clone();
        } else if let Some(old) = same_metrics.filter(|_| MOVING.load(Ordering::Relaxed) == hwnd as isize) {
            // During native sizing keep the already measured controls anchored
            // to the right edge. Never wait on the target's accessibility code.
            at.top = old.top;
            at.controls = old.controls.clone();
            for b in &mut at.controls {
                b.rect.x += width - old.width;
            }
        } else {
            let (caption, controls) = caption_buttons(hwnd, &at, info.rcClient.top - bounds.top)?;
            at.top = caption;
            at.controls = controls;
        }
        // Caption metrics can be inconsistent across the two cross-process reads
        // during live top/left resizing. Width/position are not scale changes.
        if let Some(old) = previous.filter(|old| old.dpi == dpi && old.style == at.style && old.maximized == maximized)
        {
            at.top = old.top;
            if old.controls.len() == at.controls.len() {
                for (button, prior) in at.controls.iter_mut().zip(&old.controls) {
                    button.rect.y = prior.rect.y;
                    button.rect.h = prior.rect.h;
                }
            }
        }
        if maximized {
            at.visible = maximized_visible(hwnd, bounds);
        }
        Some(at)
    }
}
fn caption_buttons(hwnd: HWND, at: &Layout, client_top: i32) -> Option<(i32, Vec<CaptionButton>)> {
    CAPTION_QUERIES.fetch_add(1, Ordering::Relaxed);
    let mut info = TITLEBARINFOEX { cbSize: size_of::<TITLEBARINFOEX>() as u32, ..Default::default() };
    let mut result = 0usize;
    // SAFETY: system message below WM_USER marshals the typed output structure
    // across processes. Bounded wait; native code still owns its own hit regions.
    if unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTITLEBARINFOEX,
            0,
            (&mut info as *mut TITLEBARINFOEX) as isize,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            50,
            &mut result,
        )
    } == 0
    {
        return None;
    }
    let mut controls = Vec::new();
    let measured = info.rcTitleBar.bottom - at.y;
    let top = if (18..=240).contains(&measured) && measured <= client_top { measured } else { at.top };
    for (index, kind) in [(2, TitleButton::Minimize), (3, TitleButton::Maximize), (5, TitleButton::Close)] {
        if info.rgstate[index] & 0x8000 != 0 {
            continue;
        } // STATE_SYSTEM_INVISIBLE.
        let r = info.rgrect[index];
        let rect = Rect::new(r.left - at.x, r.top - at.y, r.right - r.left, r.bottom - r.top);
        if rect.w <= 0 || rect.h <= 0 || rect.x < 0 || rect.y < 0 || rect.right() > at.width || rect.bottom() > top + 2
        {
            return None;
        }
        controls.push(CaptionButton { kind, rect, enabled: info.rgstate[index] & 1 == 0 });
    }
    Some((top, controls))
}
fn geometry_ok(w: i32, h: i32, top: i32) -> bool {
    w > 0 && h > 0 && w <= 16384 && h <= 16384 && (18..=240).contains(&top) && top <= h
}

fn maximized_visible(hwnd: HWND, bounds: RECT) -> Option<Rect> {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let x = info.rcWork.left.max(bounds.left);
        let y = info.rcWork.top.max(bounds.top);
        let right = info.rcWork.right.min(bounds.right);
        let bottom = info.rcWork.bottom.min(bounds.bottom);
        (right > x && bottom > y).then(|| Rect::new(x - bounds.left, y - bounds.top, right - x, bottom - y))
    }
}

/// A reusable DIB/DC. Only the narrow strip is uploaded, never the client area.
struct Surface {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    capacity: (i32, i32),
    rect: Rect,
    visible: bool,
}
impl Surface {
    fn new() -> std::io::Result<Self> {
        let class = wide(CLASS);
        let name = wide(NAME);
        // SAFETY: own registered class, no target parent/owner or foreign data.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                class.as_ptr(),
                name.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self {
            hwnd,
            dc: null_mut(),
            bitmap: null_mut(),
            old: null_mut(),
            bits: null_mut(),
            capacity: (0, 0),
            rect: Rect::default(),
            visible: false,
        })
    }
    fn clear_dib(&mut self) {
        // SAFETY: restore the borrowed object before destroying owned GDI resources.
        unsafe {
            if !self.dc.is_null() {
                if !self.old.is_null() {
                    SelectObject(self.dc, self.old);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap);
                }
                DeleteDC(self.dc);
            }
        }
        self.dc = null_mut();
        self.bitmap = null_mut();
        self.old = null_mut();
        self.bits = null_mut();
        self.capacity = (0, 0);
    }
    fn upload(&mut self, r: Rect, fb: &Framebuffer) -> std::io::Result<()> {
        if r.w <= 0 || r.h <= 0 {
            self.hide();
            return Ok(());
        }
        if fb.width != r.w || fb.height != r.h {
            return Err(std::io::Error::other("Strip geometry mismatch"));
        }
        // SAFETY: own DIB with bounded rows, reused up to its allocated capacity.
        unsafe {
            if r.w > self.capacity.0 || r.h > self.capacity.1 {
                self.clear_dib();
                let (w, h) = ((r.w + 127) / 128 * 128, (r.h + 31) / 32 * 32);
                self.dc = CreateCompatibleDC(null_mut());
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits = null_mut();
                self.bitmap = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                if self.dc.is_null() || self.bitmap.is_null() || bits.is_null() {
                    return Err(std::io::Error::last_os_error());
                }
                self.old = SelectObject(self.dc, self.bitmap);
                self.bits = bits.cast();
                self.capacity = (w, h);
            }
            for y in 0..r.h {
                std::ptr::copy_nonoverlapping(
                    fb.pixels.as_ptr().add((y * r.w) as usize),
                    self.bits.add((y * self.capacity.0) as usize),
                    r.w as usize,
                );
            }
            let screen = GetDC(null_mut());
            let p = POINT { x: r.x, y: r.y };
            let size = SIZE { cx: r.w, cy: r.h };
            let source = POINT::default();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ok = UpdateLayeredWindow(self.hwnd, screen, &p, &size, self.dc, &source, 0, &blend, ULW_ALPHA);
            let error = std::io::Error::last_os_error();
            ReleaseDC(null_mut(), screen);
            if ok == 0 {
                return Err(error);
            }
        }
        self.rect = r;
        Ok(())
    }
    fn hide(&mut self) {
        if self.visible {
            // SAFETY: our surface only.
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.visible = false;
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        self.clear_dib();
        // SAFETY: our own window, no reference remains after drop.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

struct Frame {
    profile: Profile,
    target: HWND,
    owner_pid: u32,
    strips: [Surface; 4],
    input: Surface,
    at: Option<Layout>,
    native: Option<Layout>,
    dirty: bool,
    buttons_dirty: bool,
    hovered: Option<TitleButton>,
    icon: Option<Arc<Icon>>,
    pressed: Option<TitleButton>,
    over_pressed: bool,
    physical_press: bool,
    last_caption_click: Option<(u32, i32, i32)>,
}
impl Frame {
    fn new(target: HWND) -> std::io::Result<Self> {
        let original = layout(target, None).ok_or_else(|| std::io::Error::other("incompatible native caption"))?;
        let frame = Self {
            profile: Profile::default(),
            target,
            owner_pid: pid(target),
            strips: [Surface::new()?, Surface::new()?, Surface::new()?, Surface::new()?],
            input: Surface::new()?,
            at: None,
            native: Some(original.clone()),
            dirty: true,
            buttons_dirty: false,
            hovered: None,
            icon: application_icon(target),
            pressed: None,
            over_pressed: false,
            physical_press: false,
            last_caption_click: None,
        };
        let property = wide("Bevel95.Target");
        // SAFETY: metadata belongs only to our strip windows, never the target.
        unsafe {
            for s in &frame.strips {
                SetPropW(s.hwnd, property.as_ptr(), target);
            }
            SetPropW(frame.input.hwnd, property.as_ptr(), target);
            SetPropW(frame.input.hwnd, wide("Bevel95.Input").as_ptr(), 1usize as HANDLE);
            let ex = GetWindowLongPtrW(frame.input.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(frame.input.hwnd, GWL_EXSTYLE, ex & !(WS_EX_TRANSPARENT as isize));
        }
        // Keep the target's native caption and non-client style intact. The
        // top strip is opaque, so it completely covers the system caption
        // visually, while its HTTRANSPARENT hit-test leaves Windows in charge
        // of native move, resize, maximize, minimize and Snap behavior. An
        // external process cannot safely replace WM_NCCALCSIZE/WM_NCHITTEST;
        // removing WS_CAPTION caused exactly the minimize/restore and cropped
        // header failures this mode is meant to avoid.
        Ok(frame)
    }
    fn alive(&self) -> bool {
        // SAFETY: read-only identity check also rejects common HWND reuse across processes.
        unsafe { IsWindow(self.target) != 0 && pid(self.target) == self.owner_pid }
    }
    fn hide(&mut self) {
        for s in &mut self.strips {
            s.hide();
        }
        self.input.hide();
        self.cancel_press();
    }
    fn cancel_press(&mut self) {
        if self.pressed.take().is_some() {
            self.buttons_dirty = true;
            // SAFETY: capture belongs only to our own caption-button surface.
            unsafe { ReleaseCapture() };
        }
        self.over_pressed = false;
        self.physical_press = false;
    }
    fn cursor_hit(&self) -> Option<TitleButton> {
        let at = self.at.as_ref()?;
        let mut p = POINT::default();
        // SAFETY: typed screen-coordinate output.
        if unsafe { GetCursorPos(&mut p) } == 0 {
            return None;
        }
        render::hit(at, p.x - at.x, p.y - at.y)
    }
    fn finish_press(&mut self, hit: Option<TitleButton>) {
        let action = self.pressed.filter(|button| Some(*button) == hit);
        self.cancel_press();
        if let Some(button) = action {
            let command = match button {
                TitleButton::Minimize => SC_MINIMIZE,
                TitleButton::Maximize if self.at.as_ref().is_some_and(|a| a.maximized) => SC_RESTORE,
                TitleButton::Maximize => SC_MAXIMIZE,
                TitleButton::Close => SC_CLOSE,
                TitleButton::Help => SC_CONTEXTHELP,
            };
            // SAFETY: asynchronous standard system command; target retains its own behavior.
            unsafe { PostMessageW(self.target, WM_SYSCOMMAND, command as usize, 0) };
        }
    }
    fn mouse(&mut self, msg: &MSG) {
        let Some(at) = self.at.as_ref() else {
            return;
        };
        let x = (msg.lParam as u16 as i16) as i32 + self.input.rect.x - at.x;
        let y = ((msg.lParam as usize >> 16) as u16 as i16) as i32 + self.input.rect.y - at.y;
        let hit = render::hit(at, x, y);
        match msg.message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if hit.is_some() => {
                self.pressed = hit;
                self.over_pressed = true;
                self.buttons_dirty = true;
                // SAFETY: activate only the actual application on a button click, never the overlay.
                unsafe {
                    SetForegroundWindow(self.target);
                    SetCapture(self.input.hwnd);
                    self.physical_press = GetAsyncKeyState(VK_LBUTTON as i32) < 0;
                }
            }
            WM_MOUSEMOVE => {
                if hit != self.hovered {
                    self.hovered = hit;
                    self.buttons_dirty = true;
                }
                if self.pressed.is_some() {
                    let over = hit == self.pressed;
                    self.buttons_dirty |= over != self.over_pressed;
                    self.over_pressed = over;
                }
            }
            WM_LBUTTONUP => self.finish_press(hit),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if !render::buttons(at).iter().any(|b| b.rect.contains(x, y)) => {
                // Only the remnant of the old native button area needs a bridge.
                // Queue it after painting; the original app owns the move loop.
                let double = self.last_caption_click.is_some_and(|(time, px, py)| {
                    // SAFETY: read-only system double-click interval.
                    msg.time.wrapping_sub(time) <= unsafe { GetDoubleClickTime() }
                        && (x + at.x - px).abs() <= 4
                        && (y + at.y - py).abs() <= 4
                });
                self.last_caption_click = Some((msg.time, x + at.x, y + at.y));
                let command =
                    if msg.message == WM_LBUTTONDBLCLK || double { WM_NCLBUTTONDBLCLK } else { WM_NCLBUTTONDOWN };
                let packed = packed_screen_point(POINT { x: x + at.x, y: y + at.y });
                // SAFETY: our own queue; no target callback while Frame is borrowed.
                unsafe { PostMessageW(self.input.hwnd, CAPTION_DRAG, command as usize, packed) };
            }
            CANCEL_PRESS => self.cancel_press(),
            _ => {}
        }
    }
    fn update(&mut self, appearance: Appearance) -> std::io::Result<()> {
        let total_started = Instant::now();
        let layout_started = Instant::now();
        let mut cloaked = 0u32;
        let hidden = unsafe {
            DwmGetWindowAttribute(self.target, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
            IsWindowVisible(self.target) == 0 || IsIconic(self.target) != 0 || cloaked != 0
        };
        if hidden {
            self.hide();
            return Ok(());
        }
        // Right after a minimize/restore transition Windows can briefly
        // return an incomplete non-client snapshot even though the target is
        // already visible again. Keep the last valid native layout for that
        // one tick so hidden overlays are shown immediately; the next timer or
        // WinEvent refresh replaces it with the current geometry.
        let candidate = layout(self.target, self.native.as_ref()).or_else(|| self.native.clone());
        let Some(mut native) = candidate else {
            // Transient metric failures during resize must not flash every surface off.
            // SAFETY: visibility queries with a correctly sized output buffer.
            let hidden = unsafe {
                DwmGetWindowAttribute(self.target, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
                IsWindowVisible(self.target) == 0 || IsIconic(self.target) != 0 || cloaked != 0
            };
            if hidden {
                self.hide();
            }
            return Ok(());
        };
        Profile::add(&mut self.profile.layout, layout_started);
        native.icon = self.icon.clone();
        let scale_changed =
            self.native.as_ref().is_none_or(|old| old.dpi != native.dpi || old.appearance != appearance);
        native.appearance = appearance;
        if scale_changed {
            let height =
                if native.maximized { native.visible.map_or(native.top, |r| native.top - r.y) } else { native.top };
            let logical = if appearance.seven {
                if native.maximized { 22 } else { 30 }
            } else if native.maximized {
                18
            } else {
                22
            };
            let fitted = bevel_core::scale::Scale::from_quarters((height * 4 / logical).clamp(4, 32));
            let desired = appearance.size.unwrap_or(fitted);
            native.caption_scale = bevel_core::scale::Scale::from_quarters(desired.quarters().min(fitted.quarters()))
                .with_way(appearance.way);
            self.dirty = true;
        }
        let era = appearance.era;
        let at = render::presentation(&native);
        self.native = Some(native);
        if self.pressed.is_some() && self.physical_press {
            let hit = self.cursor_hit();
            // SAFETY: read-only physical button state; polling covers capture limits across processes.
            unsafe {
                if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                    self.cancel_press();
                } else if GetAsyncKeyState(VK_LBUTTON as i32) >= 0 {
                    self.finish_press(hit);
                } else {
                    let over = hit == self.pressed;
                    self.buttons_dirty |= over != self.over_pressed;
                    self.over_pressed = over;
                }
            }
        }
        let pressed = self.pressed.filter(|_| self.over_pressed);
        let positions = render::parts(&at);
        let mut caption_pixels = None;
        if self.dirty || self.buttons_dirty || self.at.as_ref().is_none_or(|old| strip_changed(old, &at, 0)) {
            let metrics_property = wide("Bevel95.ButtonSize");
            let button_size =
                render::buttons(&at).first().map_or(0, |b| ((b.rect.w as usize) << 16) | (b.rect.h as usize));
            // SAFETY: diagnostic metadata on our own caption, not on the application.
            unsafe { SetPropW(self.strips[0].hwnd, metrics_property.as_ptr(), button_size as HANDLE) };
            // Exact presentation metadata for external visual/interaction regressions.
            // Tests read these rectangles instead of duplicating theme geometry.
            for button in render::buttons(&at) {
                let key = match button.button {
                    TitleButton::Minimize => "Minimize",
                    TitleButton::Maximize => "Maximize",
                    TitleButton::Close => "Close",
                    TitleButton::Help => "Help",
                };
                let xy = ((button.rect.x as u16 as usize) << 16) | (button.rect.y as u16 as usize);
                let wh = ((button.rect.w as usize) << 16) | (button.rect.h as usize);
                unsafe {
                    SetPropW(self.strips[0].hwnd, wide(&format!("Bevel95.{key}.XY")).as_ptr(), xy as HANDLE);
                    SetPropW(self.strips[0].hwnd, wide(&format!("Bevel95.{key}.WH")).as_ptr(), wh as HANDLE);
                }
            }
        }
        for (i, r) in positions.into_iter().enumerate() {
            if r.w <= 0 || r.h <= 0 {
                self.strips[i].hide();
                continue;
            }
            let repaint = self.dirty
                || (i == 0 && self.buttons_dirty)
                || self.at.as_ref().is_none_or(|old| strip_changed(old, &at, i));
            if repaint {
                let render_started = Instant::now();
                let pixels = render::paint(&at, era, pressed, i);
                Profile::add(&mut self.profile.render, render_started);
                let upload_started = Instant::now();
                self.strips[i].upload(r, &pixels)?;
                Profile::add(&mut self.profile.upload, upload_started);
                if i == 0 {
                    caption_pixels = Some(pixels);
                }
            }
        }
        let input_rect = render::input_rect(&at);
        if input_rect.w > 0 && input_rect.h > 0 {
            if self.dirty
                || self.buttons_dirty
                || self.at.as_ref().is_none_or(|old| strip_changed(old, &at, 0))
                || self.input.rect.w != input_rect.w
                || self.input.rect.h != input_rect.h
            {
                let caption = caption_pixels.get_or_insert_with(|| render::paint(&at, era, pressed, 0));
                let mut pixels = Framebuffer::new(input_rect.w, input_rect.h, 0);
                pixels.blit_part(caption, Rect::new(input_rect.x - at.x, 0, input_rect.w, input_rect.h), 0, 0);
                // Leave the original top/right sizing borders directly accessible.
                for y in 0..pixels.height {
                    for x in 0..pixels.width {
                        if y < at.left.max(2) || x + input_rect.x >= at.x + at.width - at.right {
                            pixels.pixels[(y * pixels.width + x) as usize] = 0;
                        }
                    }
                }
                self.input.upload(input_rect, &pixels)?;
            }
        } else {
            self.input.hide();
        }
        // Batch placement of all strips, retaining their size and pixels when unchanged.
        // SAFETY: all four belong to this process and share the desktop parent.
        unsafe {
            let visible: Vec<_> = std::iter::once((&self.input, input_rect))
                .chain(self.strips.iter().zip(positions))
                .filter(|(_, r)| r.w > 0 && r.h > 0)
                .collect();
            let mut before = GetWindow(self.target, GW_HWNDPREV);
            let mut ordered = true;
            for (s, _) in visible.iter().rev() {
                if before != s.hwnd {
                    ordered = false;
                    break;
                }
                before = GetWindow(before, GW_HWNDPREV);
            }
            let placed = visible.iter().all(|(s, r)| s.visible && s.rect == *r);
            if ordered && placed && !self.dirty {
                self.at = Some(at);
                self.buttons_dirty = false;
                Profile::add(&mut self.profile.total, total_started);
                return Ok(());
            }
            let mut after = GetWindow(self.target, GW_HWNDPREV);
            for _ in 0..8 {
                if self.strips.iter().chain(std::iter::once(&self.input)).any(|s| s.hwnd == after) {
                    after = GetWindow(after, GW_HWNDPREV);
                } else {
                    break;
                }
            }
            let topmost = GetWindowLongPtrW(self.target, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            if after.is_null() {
                after = if topmost { HWND_TOPMOST } else { HWND_TOP };
            }
            let mut batch = BeginDeferWindowPos(5);
            if batch.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            // Input surface must be above the decorative caption in this chain.
            for (s, r) in std::iter::once((&mut self.input, input_rect)).chain(self.strips.iter_mut().zip(positions)) {
                if r.w <= 0 || r.h <= 0 {
                    continue;
                }
                let current_topmost = GetWindowLongPtrW(s.hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
                if current_topmost != topmost {
                    SetWindowPos(
                        s.hwnd,
                        if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    );
                }
                let flags =
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOOWNERZORDER | if s.visible { 0 } else { SWP_SHOWWINDOW };
                batch = DeferWindowPos(batch, s.hwnd, after, r.x, r.y, 0, 0, flags);
                if batch.is_null() {
                    return Err(std::io::Error::last_os_error());
                }
                s.rect = r;
                s.visible = true;
                after = s.hwnd;
            }
            if EndDeferWindowPos(batch) == 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        self.at = Some(at);
        self.dirty = false;
        self.buttons_dirty = false;
        Profile::add(&mut self.profile.total, total_started);
        Ok(())
    }
}
fn strip_changed(a: &Layout, b: &Layout, i: usize) -> bool {
    let ar = render::parts(a)[i];
    let br = render::parts(b)[i];
    ar.w != br.w
        || ar.h != br.h
        || a.dpi != b.dpi
        || a.maximized != b.maximized
        || a.left != b.left
        || a.right != b.right
        || a.bottom != b.bottom
        || a.appearance != b.appearance
        || a.caption_scale != b.caption_scale
        || a.visible != b.visible
        || (i == 0
            && (a.title != b.title
                || a.active != b.active
                || a.style != b.style
                || a.top != b.top
                || a.controls != b.controls))
}

unsafe extern "system" fn events(_: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
    if event == EVENT_SYSTEM_MOVESIZESTART {
        MOVING.store(hwnd as isize, Ordering::Relaxed);
    }
    if event == EVENT_SYSTEM_MOVESIZEEND {
        MOVING.store(0, Ordering::Relaxed);
    }
    if event >= EVENT_OBJECT_CREATE && object != OBJID_WINDOW {
        return;
    }
    CHANGED.store(hwnd as isize, Ordering::Relaxed);
    if !DIRTY.swap(true, Ordering::Relaxed) {
        let control = CONTROL.load(Ordering::Relaxed) as HWND;
        // SAFETY: coalesced post to our control window; no blocking callback work.
        if !control.is_null() {
            unsafe { PostMessageW(control, REFRESH, 0, 0) };
        }
    }
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            // SAFETY: defer cancellation to our message loop, avoiding a borrowed Frame in callbacks.
            unsafe { PostMessageW(hwnd, CANCEL_PRESS, 0, 0) };
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_NCHITTEST => {
            // SAFETY: our private marker distinguishes only the compact-button surface.
            if unsafe { GetPropW(hwnd, wide("Bevel95.Input").as_ptr()) }.is_null() {
                HTTRANSPARENT as isize
            } else {
                HTCLIENT as isize
            }
        }
        _ => {
            // SAFETY: default handling of unchanged parameters.
            unsafe { DefWindowProcW(hwnd, msg, w, l) }
        }
    }
}
#[allow(dead_code)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_with(std::env::args().skip(1).collect())
}

pub fn run() {
    if let Err(e) = run_with(std::env::args().skip(1).collect()) {
        eprintln!("Custom window frames stopped: {e}");
    }
}

/// Load the artwork from the active Bevel95 copy rather than from the detached
/// companion's debug/build directory.
pub fn prepare_art() -> bool {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>().into_iter();
    let explicit = args.clone().position(|arg| arg == "--settings").and_then(|i| args.clone().nth(i + 1)).map(std::path::PathBuf::from);
    let settings = explicit.unwrap_or_else(|| {
        let mut args = std::env::args().skip(1);
        args
            .find(|arg| arg == "--window-frames")
            .and_then(|_| args.next())
            .and_then(|pid| pid.parse().ok())
            .map_or_else(|| settings::path(None), settings::path_for_pid)
    });
    let owner_pid=args
        .find(|arg| arg == "--window-frames")
        .and_then(|_| std::env::args().skip(1).skip_while(|arg| arg != "--window-frames").nth(1))
        .and_then(|pid|pid.parse().ok());
    let art_folder=owner_pid.and_then(settings::executable_folder_for_pid).or_else(||settings.parent().map(std::path::Path::to_path_buf));
    let loaded = if let Some(folder) = art_folder {
        bevel_winkit::art_file::load_either(&folder.join("bevel95.dat"))
    } else {
        bevel_winkit::art_file::load_at_start()
    };
    if loaded.is_ok() || bevel_core::art_file::available() {
        return true;
    }
    #[cfg(debug_assertions)]
    {
        let stamp=bevel_winkit::STAMP;
        let bytes=bevel_core::art_file::build(stamp);
        if let Ok(data)=bevel_core::art_file::install(Box::leak(bytes.into_boxed_slice())) {let _=data;return true;}
    }
    false
}

pub fn set_enabled_for(on: bool, owner_pid: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetPropW, PostMessageW};
    let epoch = FRAME_ENABLE_EPOCH.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    if !on {
        unsafe extern "system" fn stop(hwnd: HWND, data: LPARAM) -> i32 {
            let name = wide("Bevel95.WindowFrames");
            let owner_name = wide("Bevel95.OwnerPid");
            let owner = unsafe { GetPropW(hwnd, owner_name.as_ptr()) } as usize as u32;
            if owner == data as u32 && !unsafe { GetPropW(hwnd, name.as_ptr()) }.is_null() {
                // WM_HOTKEY is the companion's long-standing stop signal, so
                // this also shuts down a helper from an older portable copy.
                unsafe { PostMessageW(hwnd, WM_HOTKEY, 1, 0) };
            }
            1
        }
        unsafe { EnumWindows(Some(stop), owner_pid as LPARAM) };
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        // Resolve the settings source while the bar's real window is present
        // and pass it explicitly. This avoids a race where a portable bar's
        // detached child starts before FindWindowW can identify the bar and
        // consequently reads the installed settings instead of the portable
        // copy that enabled the checkbox.
        let settings = settings::path(None);
        let args = [
            "--window-frames".to_string(),
            owner_pid.to_string(),
            "--settings".to_string(),
            settings.to_string_lossy().into_owned(),
        ];
        std::thread::spawn(move || {
            unsafe extern "system" fn manager(hwnd: HWND, data: LPARAM) -> i32 {
                let name = wide("Bevel95.WindowFrames");
                let owner_name = wide("Bevel95.OwnerPid");
                let query = unsafe { &mut *(data as *mut (u32, u32, bool)) };
                let owner = unsafe { GetPropW(hwnd, owner_name.as_ptr()) } as usize as u32;
                if owner == query.0 && !unsafe { GetPropW(hwnd, name.as_ptr()) }.is_null() {
                    unsafe { GetWindowThreadProcessId(hwnd, &mut query.1) };
                    query.2 = true;
                    return 0;
                }
                1
            }
            let mut query = (owner_pid, 0u32, false);
            unsafe { EnumWindows(Some(manager), (&mut query as *mut (u32, u32, bool)) as LPARAM) };
            if query.2 {
                let process = unsafe {
                    windows_sys::Win32::System::Threading::OpenProcess(
                        windows_sys::Win32::System::Threading::PROCESS_SYNCHRONIZE,
                        0,
                        query.1,
                    )
                };
                if !process.is_null() {
                    unsafe {
                        windows_sys::Win32::System::Threading::WaitForSingleObject(process, u32::MAX);
                        CloseHandle(process);
                    }
                }
            }
            if FRAME_ENABLE_EPOCH.load(Ordering::SeqCst) == epoch {
                let _ = std::process::Command::new(exe).args(args).spawn();
            }
        });
    }
}

fn run_with(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    PROFILE.store(args.iter().any(|s| s == "--profile"), Ordering::Relaxed);
    let value = |key: &str| args.iter().position(|s| s == key).and_then(|i| args.get(i + 1));
    if args.is_empty() || args.iter().any(|s| s == "--help") {
        println!(
            "foreign_frame --all [--theme auto|win95|win98|win2000|win7]\nforeign_frame --pid PID [--theme auto]\nforeign_frame --launch FULL_EXE_PATH [--theme auto]\nDefault: follow Bevel95's saved theme and size. Optional --settings PATH for a read-only settings source.\nOptional --seconds N for tests. No default time limit. Ctrl+Shift+F10 exits."
        );
        return Ok(());
    }
    let settings_path = value("--settings").cloned().map(std::path::PathBuf::from).unwrap_or_else(|| {
        value("--window-frames").and_then(|pid| pid.parse().ok()).map_or_else(|| settings::path(None), settings::path_for_pid)
    });
    let mut appearance =
        settings::override_theme(value("--theme"), settings::load(&settings_path, Appearance::default()))?;
    println!(
        "Look source: {}{}",
        settings_path.display(),
        if value("--theme").is_some_and(|s| s != "auto") {
            " (explicit theme override)"
        } else {
            " (following Bevel95)"
        }
    );
    let seconds: Option<u64> = value("--seconds").map(|s| s.parse()).transpose()?;
    let companion = value("--window-frames").and_then(|x| x.parse::<u32>().ok());
    let all_arg = args.iter().any(|s| s == "--all");
    let selected_pid = value("--pid").and_then(|s| s.parse::<u32>().ok());
    let all = all_arg || (companion.is_some() && selected_pid.is_none());
    let modes = if companion.is_some() {
        usize::from(!all_arg && value("--launch").is_none())
    } else {
        usize::from(all_arg) + usize::from(value("--pid").is_some()) + usize::from(value("--launch").is_some())
    };
    if !args.iter().any(|s| s == "--list") && modes != 1 {
        return Err("Choose exactly one of --all, --pid or --launch".into());
    }
    if seconds.is_some_and(|s| s == 0) {
        return Err("--seconds must be positive".into());
    }
    // SAFETY: once, before creating windows or reading geometry.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if args.iter().any(|s| s == "--list") {
        for h in windows() {
            println!("pid={} hwnd=0x{h:X} {}", pid(h as HWND), title(h as HWND));
        }
        return Ok(());
    }
    let Some(_instance) = instance()? else {
        println!(
            "The frame prototype is already running. Use Ctrl+Shift+F10 to stop it before switching modes. No second instance was started."
        );
        return Ok(());
    };
    let target_pid = if companion.is_some() {
        selected_pid
    } else if all {
        None
    } else if let Some(exe) = value("--launch") {
        let path = std::path::Path::new(exe);
        if !path.is_absolute() || !path.is_file() {
            return Err("--launch needs an existing absolute path".into());
        }
        Some(std::process::Command::new(path).spawn()?.id())
    } else if let Some(p) = value("--pid") {
        Some(p.parse::<u32>()?)
    } else {
        return Err("Choose --all, --pid or --launch".into());
    };
    let owner_process = if let Some(owner) = companion {
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, owner) };
        if handle.is_null() {
            return Err("Could not watch Bevel95 process".into());
        }
        Some(handle)
    } else {
        None
    };
    let class = wide(CLASS);
    // SAFETY: register our own non-activating class.
    unsafe {
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    let control = Surface::new()?;
    let control_property = wide("Bevel95.Control");
    // SAFETY: private marker on our own control window.
    unsafe { SetPropW(control.hwnd, control_property.as_ptr(), 1usize as HANDLE) };
    if companion.is_some() {
        unsafe {
            SetPropW(control.hwnd, wide("Bevel95.WindowFrames").as_ptr(), 1usize as HANDLE);
            SetPropW(control.hwnd, wide("Bevel95.OwnerPid").as_ptr(), companion.unwrap() as usize as HANDLE);
        }
    }
    CONTROL.store(control.hwnd as isize, Ordering::Relaxed);
    // SAFETY: out-of-context accessibility callbacks run only in our process.
    let hooks = unsafe {
        [
            SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_NAMECHANGE,
                null_mut(),
                Some(events),
                target_pid.unwrap_or(0),
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            ),
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND,
                null_mut(),
                Some(events),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            ),
        ]
    };
    // SAFETY: our hidden control window; one stop shortcut and refresh timer.
    let (hotkey, timer) = unsafe {
        (
            RegisterHotKey(control.hwnd, 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x79),
            SetTimer(control.hwnd, 1, 16, None),
        )
    };
    if hotkey == 0 || timer == 0 {
        return Err("Could not register stop hotkey or timer; another prototype may be running".into());
    }
    if hooks.iter().any(|h| h.is_null()) {
        eprintln!("Some events unavailable; refresh timer remains active.");
    }
    let mut frames: Vec<Frame> = Vec::new();
    let mut discovery = Instant::now() - Duration::from_secs(1);
    let mut last = Instant::now() - Duration::from_secs(1);
    let started = Instant::now();
    let mut attached = false;
    println!(
        "Mode={}; theme={}; time limit={}. Ctrl+Shift+F10 exits.",
        if all { "all compatible Win32 windows" } else { "selected process" },
        if appearance.seven { "win7-basic" } else { appearance.era.setting() },
        seconds.map(|s| format!("{s}s")).unwrap_or_else(|| "none".into())
    );
    // SAFETY: seed the message loop with our refresh.
    unsafe { PostMessageW(control.hwnd, REFRESH, 0, 0) };
    let mut result = Ok(());
    let mut settings_checked = Instant::now();
    let mut msg = MSG::default();
    loop {
        // SAFETY: this GUI thread's message loop.
        let got = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if got <= 0 {
            if got < 0 {
                result = Err(std::io::Error::last_os_error());
            }
            break;
        }
        if msg.message == WM_HOTKEY || seconds.is_some_and(|s| started.elapsed().as_secs() >= s)
            || owner_process.is_some_and(|h| unsafe{windows_sys::Win32::System::Threading::WaitForSingleObject(h,0)}==windows_sys::Win32::Foundation::WAIT_OBJECT_0) {
            break;
        }
        if MOVING.load(Ordering::Relaxed) == 0 && settings_checked.elapsed() >= Duration::from_millis(250) {
            let next = settings::override_theme(value("--theme"), settings::load(&settings_path, appearance))?;
            if next != appearance {
                appearance = next;
                for frame in &mut frames {
                    frame.dirty = true;
                }
                DIRTY.store(true, Ordering::Relaxed);
            }
            settings_checked = Instant::now();
        }
        if let Some(frame) = frames.iter_mut().find(|f| f.input.hwnd == msg.hwnd) {
            if msg.message == CAPTION_DRAG {
                if msg.wParam as u32 == WM_NCLBUTTONDBLCLK {
                    if frame.at.as_ref().is_some_and(|at| at.style & WS_MAXIMIZEBOX != 0) {
                        let command =
                            if frame.at.as_ref().is_some_and(|at| at.maximized) { SC_RESTORE } else { SC_MAXIMIZE };
                        // SAFETY: the actual double click on the remnant caption area
                        // requests the same command as its native caption.
                        unsafe { PostMessageW(frame.target, WM_SYSCOMMAND, command as usize, 0) };
                    }
                    continue;
                }
                if CAPTION_BRIDGE_ACTIVE.swap(true, Ordering::AcqRel) {
                    continue;
                }
                // SAFETY: forward only the real caption gesture from the blank
                // former-button area, never compact-button clicks or border input.
                unsafe {
                    ReleaseCapture();
                    SetForegroundWindow(frame.target);
                    let target = frame.target as usize;
                    let owner = frame.owner_pid;
                    let command = msg.wParam as u32;
                    let queued_point = msg.lParam;
                    let overlay_thread = GetCurrentThreadId();
                    std::thread::spawn(move || {
                        let target = target as HWND;
                        let mut pending = MSG::default();
                        PeekMessageW(&mut pending, null_mut(), 0, 0, PM_NOREMOVE);
                        let own = GetCurrentThreadId();
                        let other = GetWindowThreadProcessId(target, null_mut());
                        let attached = AttachThreadInput(own, other, 1);
                        let overlay_attached = AttachThreadInput(own, overlay_thread, 1);
                        let mut cursor = POINT::default();
                        let current = (GetCursorPos(&mut cursor) != 0).then_some(cursor);
                        let point = caption_handoff_point(current, queued_point);
                        let forwarded = pid(target) == owner
                            && attached != 0
                            && overlay_attached != 0
                            && SendMessageW(target, command, HTCAPTION as usize, point) != 0;
                        while forwarded
                            && GetAsyncKeyState(VK_LBUTTON as i32) < 0
                            && IsWindow(target) != 0
                            && CONTROL.load(Ordering::Relaxed) != 0
                            && pid(target) == owner
                        {
                            std::thread::sleep(Duration::from_millis(8));
                        }
                        if overlay_attached != 0 {
                            AttachThreadInput(own, overlay_thread, 0);
                        }
                        if attached != 0 {
                            AttachThreadInput(own, other, 0);
                        }
                        CAPTION_BRIDGE_ACTIVE.store(false, Ordering::Release);
                    });
                }
                continue;
            }
            frame.mouse(&msg);
            if frame.dirty || frame.buttons_dirty {
                frame.update(appearance)?;
            }
        }
        let moving = MOVING.load(Ordering::Relaxed) != 0;
        if msg.message == REFRESH
            || msg.message == MOVE_FLUSH
            || (msg.message == WM_TIMER
                && (moving
                    || frames.iter().any(|f| f.pressed.is_some())
                    || DIRTY.load(Ordering::Relaxed)
                    || last.elapsed() >= Duration::from_millis(100)))
        {
            DIRTY.store(false, Ordering::Relaxed);
            let changed = CHANGED.swap(0, Ordering::Relaxed) as HWND;
            let active_move = MOVING.load(Ordering::Relaxed) as HWND;
            let full_refresh = last.elapsed() >= Duration::from_millis(100);
            // Do not let maintenance or another application delay the window
            // whose native move/size loop is currently following the pointer.
            if !active_move.is_null()
                && let Some(f) = frames.iter_mut().find(|f| f.target == active_move)
                && let Err(e) = f.update(appearance)
            {
                eprintln!("Moving frame refresh failed: {e}");
            }
            frames.retain(Frame::alive);
            // Discovery is unrelated to a live resize and may query slow apps.
            // Reconcile every tracked target first; discover when sizing ends.
            if active_move.is_null() && (discovery.elapsed() >= Duration::from_millis(250) || frames.is_empty()) {
                let candidates = windows();
                for h in candidates.into_iter().rev() {
                    let target = h as HWND;
                    if target_pid.is_some_and(|p| pid(target) != p)
                        || companion.is_some_and(|owner| pid(target) == owner)
                        || frames.iter().any(|f| f.target == target)
                        || layout(target, None).is_none()
                    {
                        continue;
                    }
                    match Frame::new(target) {
                        Ok(frame) => {
                            frames.push(frame);
                            attached = true;
                        }
                        Err(e) => {
                            eprintln!("A frame could not be created: {e}");
                        }
                    }
                }
                discovery = Instant::now();
            }
            if !all && frames.is_empty() && (attached || started.elapsed() > Duration::from_secs(10)) {
                if !attached {
                    result = Err(std::io::Error::other("No compatible window for selected process"));
                }
                break;
            }
            for f in &mut frames {
                if !active_move.is_null() && f.target == active_move {
                    continue;
                }
                if !full_refresh
                    && !f.dirty
                    && !f.buttons_dirty
                    && f.pressed.is_none()
                    && f.at.is_some()
                    && f.target != changed
                    && f.target != active_move
                {
                    continue;
                }
                if let Err(e) = f.update(appearance) {
                    eprintln!("A frame refresh failed: {e}");
                }
            }
            if full_refresh {
                last = Instant::now();
            }
        }
        // SAFETY: dispatch unchanged parameters.
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // SAFETY: only resources owned by this prototype; target windows untouched.
    unsafe {
        for hook in hooks {
            if !hook.is_null() {
                UnhookWinEvent(hook);
            }
        }
        UnregisterHotKey(control.hwnd, 1);
        KillTimer(control.hwnd, 1);
    }
    CONTROL.store(0, Ordering::Relaxed);
    drop(frames);
    if let Some(h) = owner_process {
        unsafe {
            CloseHandle(h);
        }
    }
    println!("All overlays removed; target applications remain open.");
    result.map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caption_handoff_uses_the_current_cursor_not_the_queued_mouse_point() {
        let queued = packed_screen_point(POINT { x: 440, y: 260 });
        let current = POINT { x: 712, y: 418 };
        assert_eq!(caption_handoff_point(Some(current), queued), packed_screen_point(current));
        assert_eq!(caption_handoff_point(None, queued), queued);
    }

    #[test]
    #[ignore = "launches and closes only its own scratch Character Map"]
    fn inspect_scratch_charmap() {
        // SAFETY: standalone ignored test process, before any windows are created.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let exe = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("System32/charmap.exe");
        let mut child = std::process::Command::new(exe).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let mut all = Vec::new();
        unsafe extern "system" fn collect(h: HWND, p: LPARAM) -> i32 {
            unsafe { (&mut *(p as *mut Vec<usize>)).push(h as usize) };
            1
        }
        // SAFETY: synchronous enumeration into a live local vector.
        unsafe { EnumWindows(Some(collect), &mut all as *mut Vec<usize> as isize) };
        let mut compatible = false;
        for h in all {
            let h = h as HWND;
            if pid(h) != child.id() {
                continue;
            }
            if standard(h) {
                if let Some(at) = layout(h, None) {
                    let mut changed_height = at.clone();
                    changed_height.height += 100;
                    assert_eq!(
                        render::buttons(&at).iter().map(|b| b.rect).collect::<Vec<_>>(),
                        render::buttons(&changed_height).iter().map(|b| b.rect).collect::<Vec<_>>()
                    );
                    compatible = true;
                }
            }
            // SAFETY: closes only the child application started by this test.
            unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
        }
        let _ = child.wait();
        assert!(compatible);
    }
    #[test]
    fn narrow_native_sizes_are_accepted() {
        for w in [30, 90, 120, 150, 160] {
            assert!(geometry_ok(w, 100, 38));
        }
        assert!(!geometry_ok(0, 100, 38));
        assert!(!geometry_ok(100, 100, 0));
    }
}
