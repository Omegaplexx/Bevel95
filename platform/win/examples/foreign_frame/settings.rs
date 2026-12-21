//! Read-only link to Bevel95's saved look.
use super::render::Appearance;
use bevel_core::{
    config,
    scale::Way,
    theme::{BarStyle, Depth, Era},
};
use std::path::{Path, PathBuf};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId},
};
pub fn path(explicit: Option<&String>) -> PathBuf {
    if let Some(path) = explicit {
        return PathBuf::from(path);
    }
    // Query only the actual running bar's executable path, including portable copies.
    unsafe {
        let name = super::wide(bevel_core::taskbar_record::BAR_CLASS);
        let hwnd = FindWindowW(name.as_ptr(), std::ptr::null());
        let mut pid = 0;
        if !hwnd.is_null() {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !h.is_null() {
            let mut buffer = vec![0u16; 32768];
            let mut length = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut length) != 0;
            CloseHandle(h);
            if ok {
                let exe = PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize]));
                if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bevel95.exe"))
                    && let Some(dir) = exe.parent()
                {
                    let candidate = dir.join("settings.txt");
                    if bevel_winkit::log::is_own_settings(&candidate) {
                        return candidate;
                    }
                }
            }
        }
    }
    bevel_winkit::log::data_dir().join("settings.txt")
}

pub fn path_for_pid(pid: u32) -> PathBuf {
    executable_folder_for_pid(pid).map_or_else(||path(None),|dir| {
        let candidate=dir.join("settings.txt");
        if bevel_winkit::log::is_own_settings(&candidate){candidate}else{path(None)}
    })
}

pub fn executable_folder_for_pid(pid:u32)->Option<PathBuf>{
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !h.is_null() {
            let mut buffer = vec![0u16; 32768];
            let mut length = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut length) != 0;
            CloseHandle(h);
            if ok {
                let exe = PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize]));
                if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bevel95.exe"))
                    && let Some(dir) = exe.parent()
                {
                    return Some(dir.to_path_buf());
                }
            }
        }
    }
    None
}
pub fn from_text(text: &str) -> Appearance {
    let c = config::parse(text).0;
    let (era, depth) = c.bar_style.windows_look(c.era, c.colors);
    Appearance {
        era,
        seven: matches!(c.bar_style, BarStyle::Seven | BarStyle::Vista),
        depth,
        size: c.scale_of(c.bar_style),
        way: c.scaling,
    }
}
pub fn load(path: &Path, previous: Appearance) -> Appearance {
    if let Some(text) = bevel_winkit::preview::text() {
        return from_text(&text);
    }
    match bevel_winkit::state_file::read_at_most(path, 256 * 1024) {
        bevel_core::state_text::Read::Text(text) if !text.trim().is_empty() => from_text(&text),
        _ => previous,
    }
}
pub fn override_theme(name: Option<&String>, mut look: Appearance) -> Result<Appearance, &'static str> {
    match name.map(String::as_str) {
        None | Some("auto") => {}
        Some("win7" | "7" | "win7-basic") => {
            look.seven = true;
            look.era = Era::Win2000;
            look.depth = Depth::TrueColor;
            look.size = None;
            look.way = Way::Even;
        }
        Some("win95" | "win98" | "win2000") => {
            look.seven = false;
            look.era = match name.unwrap().as_str() {
                "win95" => Era::Win95,
                "win98" => Era::Win98,
                _ => Era::Win2000,
            };
            look.size = None;
        }
        _ => return Err("Unknown theme"),
    }
    Ok(look)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_style_and_size_select_the_shared_look() {
        let a = from_text("era = win98\nscale = 1.25\nbar_style = 7\nscale_7 = 1.25\n");
        assert!(a.seven);
        assert_eq!(a.size.unwrap().quarters(), 5);
        assert_eq!(a.era, Era::Win2000);
        let b = from_text("era = win95\nscale = 1.5\n");
        assert!(!b.seven);
        assert_eq!(b.era, Era::Win95);
    }
}
