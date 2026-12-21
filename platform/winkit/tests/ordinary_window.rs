//! Display Properties is an ordinary window (2026-12-21, the person: it stayed above every other
//! window while they worked elsewhere; the originals' did not). A kit window of `Kind::Window` is
//! not above every window and has no task button (WS_EX_TOOLWINDOW, no owner, no WS_EX_APPWINDOW:
//! the bar's task list leaves such a window out, as the originals' Display Properties opened from
//! the desktop had no button); a dialog it owns stays above it only, never above every window;
//! `Kind::Tool` (the bar's other windows) is unchanged. The windows are made off the screen;
//! nothing is photographed.

use std::ptr::null_mut;

use bevel_core::scale::Scale;
use bevel_core::theme::{BarStyle, Depth, Era};
use bevel_core::welcome::{Answers, Part, Welcome, WelcomeWindow};
use bevel_winkit::kit::{self, Hosted, Kind};
use bevel_winkit::look;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

macro_rules! host {
    ($name:ident) => {
        struct $name {
            form: WelcomeWindow,
        }
        impl Hosted for $name {
            type F = WelcomeWindow;
            fn form(&self) -> &WelcomeWindow {
                &self.form
            }
            fn form_mut(&mut self) -> &mut WelcomeWindow {
                &mut self.form
            }
            fn activate(_part: Part) {}
        }
    };
}
host!(Ordinary);
host!(OwnDialog);
host!(Above);

fn pump() {
    let mut msg = MSG::default();
    // SAFETY: this thread's own queue.
    unsafe {
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn form() -> (WelcomeWindow, kit::Look) {
    let look = look::for_look_in(Era::Win98, Depth::TrueColor, Scale::ONE, BarStyle::Classic);
    let welcome = Welcome::new(Answers::default(), Scale::ONE);
    (WelcomeWindow::new(welcome, &look.regular), look)
}

fn ex_style(hwnd: windows_sys::Win32::Foundation::HWND) -> u32 {
    // SAFETY: a read-only query of our own window.
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 }
}

#[test]
fn an_ordinary_window_and_its_dialog_are_not_above_every_window() {
    let (f, look) = form();
    let window = kit::open_as(Kind::Window, Ordinary { form: f }, look, |_, _| (-6000, -6000)).expect("the window");
    pump();
    let ex = ex_style(window);
    assert_eq!(ex & WS_EX_TOPMOST, 0, "not above every window");
    assert!(!kit::above_every_window(window));
    assert_ne!(ex & WS_EX_TOOLWINDOW, 0, "no task button (the bar's list leaves a tool window out)");
    assert_eq!(ex & WS_EX_APPWINDOW, 0, "no task button");
    // SAFETY: a read-only query of our own window.
    assert!(unsafe { GetWindow(window, GW_OWNER) }.is_null(), "owned by nothing (an owner above every window would carry it up)");

    let (f, look) = form();
    let dialog = kit::open_as(Kind::Dialog { owner: window }, OwnDialog { form: f }, look, |_, _| (-6000, -6000)).expect("the dialog");
    pump();
    assert!(!kit::above_every_window(dialog), "a dialog of an ordinary window is above its owner only");
    // SAFETY: a read-only query of our own window.
    assert_eq!(unsafe { GetWindow(dialog, GW_OWNER) }, window, "owned by the ordinary window, so it stays in front of it");
    kit::close::<OwnDialog>();
    kit::close::<Ordinary>();
    pump();

    // The bar's other windows (`Kind::Tool`) stay above every window, as before.
    let (f, look) = form();
    let above = kit::open_as(Kind::Tool, Above { form: f }, look, |_, _| (-6000, -6000)).expect("the tool window");
    pump();
    assert!(kit::above_every_window(above));
    assert_ne!(ex_style(above) & WS_EX_TOOLWINDOW, 0);
    kit::close::<Above>();
    pump();
}

#[test]
fn the_styles_of_each_kind() {
    let (ex, _, owner) = kit::styles(&Kind::Window);
    assert_eq!((ex & WS_EX_TOPMOST, ex & WS_EX_TOOLWINDOW != 0, owner.is_null()), (0, true, true));
    let (ex, _, _) = kit::styles(&Kind::Tool);
    assert_ne!(ex & WS_EX_TOPMOST, 0);
}
