#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case, dead_code, static_mut_refs)]

use std::{ffi::c_void, fs, mem::size_of, path::{Path, PathBuf}, ptr::{null, null_mut}};
#[cfg(windows)]
use std::{ffi::OsStr, os::windows::ffi::OsStrExt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalPos { pub line: usize, pub col: usize, pub char_count: usize }

pub fn accumulate_wheel(remainder: i32, delta: i32) -> (i32, i32) {
    let base = if remainder.signum() != 0 && delta.signum() != 0 && remainder.signum() != delta.signum() { 0 } else { remainder };
    let total = base.saturating_add(delta);
    (total / 120, total % 120)
}
pub fn clamp_scroll(position: i32, max_scroll: i32) -> i32 { position.clamp(0, max_scroll.max(0)) }
pub fn clamp_zoom(zoom: i32) -> i32 { zoom.clamp(50, 500) }
pub fn step_tab_scroll(current: usize, dir: i32, tab_count: usize, visible: usize) -> usize {
    let max_scroll = tab_count.saturating_sub(visible.max(1));
    let next = if dir < 0 { current.saturating_sub((-dir) as usize) } else { current.saturating_add(dir as usize) };
    next.min(max_scroll)
}
pub fn close_tab_indices(len: usize, active: usize, closing: usize) -> (usize, usize) {
    if len <= 1 { return (1, 0); }
    let new_len = len - 1;
    let next_active = if closing < active { active - 1 } else if closing == active { active.min(new_len - 1) } else { active.min(new_len - 1) };
    (new_len, next_active)
}

pub fn derive_tab_title(text: &str, path: Option<&Path>) -> String {
    if let Some(p) = path {
        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            if !name.is_empty() { return name.to_string(); }
        }
    }
    let first = text.lines().map(str::trim).find(|l| !l.is_empty());
    match first {
        Some(line) => line.chars().take(32).collect(),
        None => "Untitled".to_string(),
    }
}

pub fn detect_line_ending(text: &str) -> &'static str {
    if text.contains("\r\n") { "Windows (CRLF)" }
    else if text.contains('\n') { "Unix (LF)" }
    else if text.contains('\r') { "Macintosh (CR)" }
    else { "Windows (CRLF)" }
}

pub fn decode_file_bytes(bytes: &[u8]) -> (String, &'static str, &'static str) {
    let (text, encoding) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (String::from_utf8_lossy(&bytes[3..]).into_owned(), "UTF-8 with BOM")
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        (String::from_utf16_lossy(&u16s), "UTF-16 LE")
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        (String::from_utf16_lossy(&u16s), "UTF-16 BE")
    } else {
        (String::from_utf8_lossy(bytes).into_owned(), "UTF-8")
    };
    let eol = detect_line_ending(&text);
    (text, encoding, eol)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterListAction {
    None,
    Continue(&'static str),
    ExitList,
}

/// Decides what pressing Enter on the current line should do for Word-like list editing.
pub fn handle_list_enter(line: &str) -> EnterListAction {
    let s = line.trim_end_matches(&['\r', '\n'][..]);
    if let Some(rest) = s.strip_prefix("• ") {
        return if rest.trim().is_empty() { EnterListAction::ExitList } else { EnterListAction::Continue("\r\n• ") };
    }
    if let Some(rest) = s.strip_prefix("☐ ") {
        return if rest.trim().is_empty() { EnterListAction::ExitList } else { EnterListAction::Continue("\r\n☐ ") };
    }
    if let Some(rest) = s.strip_prefix("- [ ] ") {
        return if rest.trim().is_empty() { EnterListAction::ExitList } else { EnterListAction::Continue("\r\n☐ ") };
    }
    if let Some(rest) = s.strip_prefix("- ") {
        return if rest.trim().is_empty() { EnterListAction::ExitList } else { EnterListAction::Continue("\r\n• ") };
    }
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && s.as_bytes().get(digits) == Some(&b'.') && s.as_bytes().get(digits + 1) == Some(&b' ') {
        let rest = &s[digits + 2..];
        if rest.trim().is_empty() {
            return EnterListAction::ExitList;
        }
        return EnterListAction::Continue("\r\n");
    }
    EnterListAction::None
}

pub fn make_rtf_table(rows: usize, cols: usize) -> String {
    let r = rows.clamp(1, 10);
    let c = cols.clamp(1, 10);
    let col_w = 2400;
    let mut rtf = String::from("{\\rtf1\\ansi\\deff0{\\colortbl;\\red204\\green204\\blue204;\\red95\\green95\\blue95;}\\cf1 ");
    for row in 0..=r {
        rtf.push_str("\\trowd\\trgaph108\\trleft0");
        for col in 1..=c {
            rtf.push_str(&format!(
                "\\clbrdrt\\brdrs\\brdrw10\\brdrcf2\\clbrdrl\\brdrs\\brdrw10\\brdrcf2\\clbrdrb\\brdrs\\brdrw10\\brdrcf2\\clbrdrr\\brdrs\\brdrw10\\brdrcf2\\cellx{}",
                col * col_w
            ));
        }
        rtf.push_str("\\intbl\\cf1 ");
        for col in 1..=c {
            if row == 0 {
                rtf.push_str(&format!("\\b Col {col}\\b0\\cell "));
            } else {
                rtf.push_str(&format!("R{row}C{col}\\cell "));
            }
        }
        rtf.push_str("\\row ");
    }
    rtf.push_str("\\pard\\par}");
    rtf
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiRect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
impl UiRect { pub fn contains(self, x: i32, y: i32) -> bool { x >= self.left && x < self.right && y >= self.top && y < self.bottom } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    Minimize, Maximize, CloseWindow, NewTab, ScrollLeft, ScrollRight,
    TabClose(usize), Tab(usize),
    Menu,
    FmtHeading, FmtList, FmtBold, FmtItalic, FmtStrike, FmtLink, FmtTable, FmtClear,
    CaptionDrag, Client,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromeLayout {
    pub minimize: UiRect,
    pub maximize: UiRect,
    pub close_window: UiRect,
    pub new_tab: UiRect,
    pub scroll_left: UiRect,
    pub scroll_right: UiRect,
    pub show_scroll_arrows: bool,
    pub visible_count: usize,
    pub tabs: Vec<(usize, UiRect, UiRect)>,
    pub fmt_heading: UiRect,
    pub fmt_list: UiRect,
    pub fmt_bold: UiRect,
    pub fmt_italic: UiRect,
    pub fmt_strike: UiRect,
    pub fmt_link: UiRect,
    pub fmt_table: UiRect,
    pub fmt_clear: UiRect,
}
impl ChromeLayout {
    pub fn new(width: i32, tab_count: usize, scroll: usize) -> Self {
        Self::new_with_anim(width, tab_count, scroll, None)
    }
    pub fn new_with_anim(width: i32, tab_count: usize, scroll: usize, closing_anim: Option<(usize, i32)>) -> Self {
        let caption_x = width - 138;
        let max_tab_end = (caption_x - 56).max(65 + 78);
        let base_start = 43;
        let avail_no_arrows = (max_tab_end - base_start).max(78);
        let needs_scroll = tab_count >= 11 || (tab_count > 0 && (avail_no_arrows / tab_count as i32) < 78);
        let start = if needs_scroll { 65 } else { base_start };
        let avail = (max_tab_end - start).max(78);
        let tab_w = if tab_count == 0 {
            180
        } else if needs_scroll {
            (avail / tab_count as i32).clamp(78, 130)
        } else {
            (avail / tab_count as i32).clamp(78, 180)
        };
        let visible = (avail / tab_w).max(1) as usize;
        let clamped_scroll = scroll.min(tab_count.saturating_sub(visible));
        let mut x = start;
        let mut tabs = Vec::with_capacity(visible.min(tab_count));
        for i in clamped_scroll..tab_count.min(clamped_scroll + visible) {
            let w = match closing_anim {
                Some((ci, anim_w)) if ci == i => anim_w.max(0),
                _ => tab_w,
            };
            tabs.push((
                i,
                UiRect { left: x, top: 0, right: x + w, bottom: 38 },
                UiRect { left: x + (w - 24).max(0), top: 8, right: x + (w - 2).max(0), bottom: 30 },
            ));
            x += w;
        }
        let strip_right = x.min(max_tab_end);
        let (scroll_left, scroll_right, new_tab_x) = if needs_scroll {
            (
                UiRect { left: 43, top: 0, right: 65, bottom: 38 },
                UiRect { left: strip_right, top: 0, right: strip_right + 22, bottom: 38 },
                strip_right + 24,
            )
        } else {
            (
                UiRect { left: 0, top: 0, right: 0, bottom: 0 },
                UiRect { left: 0, top: 0, right: 0, bottom: 0 },
                strip_right + 4,
            )
        };

        let cx = (width / 2).max(340);
        let fmt_top = 38;
        let fmt_bot = 74;
        Self {
            minimize: UiRect { left: width - 138, top: 0, right: width - 92, bottom: 38 },
            maximize: UiRect { left: width - 92, top: 0, right: width - 46, bottom: 38 },
            close_window: UiRect { left: width - 46, top: 0, right: width, bottom: 38 },
            new_tab: UiRect { left: new_tab_x, top: 0, right: new_tab_x + 26, bottom: 38 },
            scroll_left,
            scroll_right,
            show_scroll_arrows: needs_scroll,
            visible_count: visible,
            tabs,
            fmt_heading: UiRect { left: cx - 160, top: fmt_top, right: cx - 116, bottom: fmt_bot },
            fmt_list:    UiRect { left: cx - 112, top: fmt_top, right: cx - 68,  bottom: fmt_bot },
            fmt_bold:    UiRect { left: cx - 62,  top: fmt_top, right: cx - 32,  bottom: fmt_bot },
            fmt_italic:  UiRect { left: cx - 30,  top: fmt_top, right: cx,       bottom: fmt_bot },
            fmt_strike:  UiRect { left: cx + 2,   top: fmt_top, right: cx + 32,  bottom: fmt_bot },
            fmt_link:    UiRect { left: cx + 36,  top: fmt_top, right: cx + 68,  bottom: fmt_bot },
            fmt_table:   UiRect { left: cx + 72,  top: fmt_top, right: cx + 112, bottom: fmt_bot },
            fmt_clear:   UiRect { left: cx + 116, top: fmt_top, right: cx + 152, bottom: fmt_bot },
        }
    }
    pub fn hit(&self, x: i32, y: i32) -> HitTarget {
        if self.minimize.contains(x, y) { return HitTarget::Minimize; }
        if self.maximize.contains(x, y) { return HitTarget::Maximize; }
        if self.close_window.contains(x, y) { return HitTarget::CloseWindow; }
        if self.new_tab.contains(x, y) { return HitTarget::NewTab; }
        if self.show_scroll_arrows {
            if self.scroll_left.contains(x, y) { return HitTarget::ScrollLeft; }
            if self.scroll_right.contains(x, y) { return HitTarget::ScrollRight; }
        }
        for (i, tab, close) in self.tabs.iter() {
            if close.contains(x, y) { return HitTarget::TabClose(*i); }
            if tab.contains(x, y) { return HitTarget::Tab(*i); }
        }
        if y < 38 { return HitTarget::CaptionDrag; }
        if y < 74 {
            if self.fmt_heading.contains(x, y) { return HitTarget::FmtHeading; }
            if self.fmt_list.contains(x, y) { return HitTarget::FmtList; }
            if self.fmt_bold.contains(x, y) { return HitTarget::FmtBold; }
            if self.fmt_italic.contains(x, y) { return HitTarget::FmtItalic; }
            if self.fmt_strike.contains(x, y) { return HitTarget::FmtStrike; }
            if self.fmt_link.contains(x, y) { return HitTarget::FmtLink; }
            if self.fmt_table.contains(x, y) { return HitTarget::FmtTable; }
            if self.fmt_clear.contains(x, y) { return HitTarget::FmtClear; }
            return HitTarget::Menu;
        }
        HitTarget::Client
    }
}
pub fn release_press(pressed: Option<HitTarget>, released: HitTarget, capture_lost: bool) -> Option<HitTarget> {
    if capture_lost { None } else { pressed.filter(|p| *p == released) }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction { NewTab, CloseTab, CloseWindow, Exit }
pub fn resolve_file_action(id: u32) -> Option<FileAction> {
    match id {
        1001 => Some(FileAction::NewTab),
        1011 => Some(FileAction::CloseTab),
        1012 => Some(FileAction::CloseWindow),
        1013 => Some(FileAction::Exit),
        _ => None,
    }
}
pub fn clamp_tab_scroll(scroll: i32, tab_count: usize, visible_tabs: usize, tab_width: i32) -> i32 {
    scroll.clamp(0, (tab_count.saturating_sub(visible_tabs) as i32 * tab_width).max(0))
}

pub fn compute_logical_pos(text: &str, caret_utf16_offset: usize) -> LogicalPos {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut end = caret_utf16_offset.min(units.len());
    if end > 0 && end < units.len() && (0xDC00..=0xDFFF).contains(&units[end]) && (0xD800..=0xDBFF).contains(&units[end - 1]) { end -= 1; }
    let prefix = String::from_utf16_lossy(&units[..end]);
    let mut line = 1; let mut col = 1; let mut chars = prefix.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') { chars.next(); }
            line += 1; col = 1;
        } else if c == '\n' {
            line += 1; col = 1;
        } else {
            col += 1;
        }
    }
    LogicalPos { line, col, char_count: text.chars().count() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn empty_and_short_text() { assert_eq!(compute_logical_pos("", 0), LogicalPos { line: 1, col: 1, char_count: 0 }); assert_eq!(compute_logical_pos("f d", 0), LogicalPos { line: 1, col: 1, char_count: 3 }); assert_eq!(compute_logical_pos("f d", 3), LogicalPos { line: 1, col: 4, char_count: 3 }); }
    #[test] fn long_line_and_typing() { assert_eq!(compute_logical_pos("ref wrvbe", 9), LogicalPos { line: 1, col: 10, char_count: 9 }); let s = "x".repeat(4921); assert_eq!(compute_logical_pos(&s, 621), LogicalPos { line: 1, col: 622, char_count: 4921 }); }
    #[test] fn newline_styles() { for (s, off, line, col) in [("abc\ndef\ng", 0, 1, 1), ("abc\ndef\ng", 3, 1, 4), ("abc\ndef\ng", 4, 2, 1), ("abc\ndef\ng", 8, 3, 1), ("abc\r\ndef", 3, 1, 4), ("abc\r\ndef", 5, 2, 1), ("abc\r\ndef", 8, 2, 4), ("abc\rdef", 4, 2, 1), ("abc\n", 4, 2, 1)] { let p = compute_logical_pos(s, off); assert_eq!((p.line, p.col), (line, col), "{s:?} at {off}"); } }
    #[test] fn utf16_surrogates_and_bounds() { let s = "aé😊b"; assert_eq!((compute_logical_pos(s, 0).line, compute_logical_pos(s, 0).col), (1, 1)); assert_eq!(compute_logical_pos(s, 1).col, 2); assert_eq!(compute_logical_pos(s, 2).col, 3); assert_eq!(compute_logical_pos(s, 3).col, 3); assert_eq!(compute_logical_pos(s, 4).col, 4); assert_eq!(compute_logical_pos("hi", 99999).col, 3); }
    #[test] fn list_enter_continues_and_exits() {
        assert_eq!(handle_list_enter("• item"), EnterListAction::Continue("\r\n• "));
        assert_eq!(handle_list_enter("• "), EnterListAction::ExitList);
        assert_eq!(handle_list_enter("☐ task"), EnterListAction::Continue("\r\n☐ "));
        assert_eq!(handle_list_enter("☐ "), EnterListAction::ExitList);
        assert_eq!(handle_list_enter("plain"), EnterListAction::None);
    }
    #[test] fn rtf_table_contains_rows_and_cells() {
        let rtf = make_rtf_table(2, 2);
        assert!(rtf.contains("\\trowd"));
        assert!(rtf.contains("\\cell"));
        assert!(rtf.contains("Col 1"));
        assert!(rtf.contains("R2C2"));
    }
    #[test] fn scroll_arrows_start_at_11_tabs() {
        assert!(!ChromeLayout::new(1280, 10, 0).show_scroll_arrows);
        assert!(ChromeLayout::new(1280, 11, 0).show_scroll_arrows);
    }
    #[test] fn step_tab_scroll_bounds_both_sides() {
        assert_eq!(step_tab_scroll(0, -1, 10, 4), 0);
        assert_eq!(step_tab_scroll(5, 3, 10, 4), 6);
        assert_eq!(step_tab_scroll(6, -1, 10, 4), 5);
        assert_eq!(step_tab_scroll(0, 10, 3, 5), 0);
    }
    #[test] fn tab_title_skips_blank_lines_and_uses_filename() {
        assert_eq!(derive_tab_title("\n   \n  Hello World\nSecond", None), "Hello World");
        assert_eq!(derive_tab_title("   \n\t\n", None), "Untitled");
        assert_eq!(derive_tab_title("anything", Some(Path::new("C:\\notes\\todo.txt"))), "todo.txt");
    }
    #[test] fn bom_and_eol_detection() {
        let (t, enc, eol) = decode_file_bytes(&[0xEF, 0xBB, 0xBF, b'a', b'\n', b'b']);
        assert_eq!((t.as_str(), enc, eol), ("a\nb", "UTF-8 with BOM", "Unix (LF)"));
        let (t2, enc2, eol2) = decode_file_bytes(&[0xFF, 0xFE, b'h', 0, b'i', 0]);
        assert_eq!((t2.as_str(), enc2, eol2), ("hi", "UTF-16 LE", "Windows (CRLF)"));
    }
    #[test] fn zoom_clamps_within_bounds() { assert_eq!(clamp_zoom(10), 50); assert_eq!(clamp_zoom(125), 125); assert_eq!(clamp_zoom(999), 500); }
}

#[cfg(not(windows))]
fn main() { eprintln!("Custom Notepad currently targets Windows 11."); }

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ffi::CString;
    use std::os::windows::ffi::OsStringExt;

    type BOOL = i32; type UINT = u32; type DWORD = u32; type WORD = u16; type LONG = i32;
    type WPARAM = usize; type LPARAM = isize; type LRESULT = isize;
    type HWND = *mut c_void; type HINSTANCE = *mut c_void; type HICON = *mut c_void;
    type HCURSOR = *mut c_void; type HBRUSH = *mut c_void; type HDC = *mut c_void;
    type HMENU = *mut c_void; type HGDIOBJ = *mut c_void; type HFONT = *mut c_void;
    type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

    #[repr(C)] #[derive(Clone, Copy, Default)] struct POINT { x: LONG, y: LONG }
    #[repr(C)] #[derive(Clone, Copy, Default, PartialEq, Eq)] struct RECT { left: LONG, top: LONG, right: LONG, bottom: LONG }
    #[repr(C)] #[derive(Clone, Copy, Default)] struct MINMAXINFO { ptReserved: POINT, ptMaxSize: POINT, ptMaxPosition: POINT, ptMinTrackSize: POINT, ptMaxTrackSize: POINT }
    #[repr(C)] struct MONITORINFO { cbSize: DWORD, rcMonitor: RECT, rcWork: RECT, dwFlags: DWORD }
    #[repr(C)] struct SYSTEMTIME { wYear: WORD, wMonth: WORD, wDayOfWeek: WORD, wDay: WORD, wHour: WORD, wMinute: WORD, wSecond: WORD, wMilliseconds: WORD }
    #[repr(C)] struct TRACKMOUSEEVENT { cbSize: DWORD, dwFlags: DWORD, hwndTrack: HWND, dwHoverTime: DWORD }
    #[repr(C)] struct WNDCLASSW { style: UINT, lpfnWndProc: WNDPROC, cbClsExtra: i32, cbWndExtra: i32, hInstance: HINSTANCE, hIcon: HICON, hCursor: HCURSOR, hbrBackground: HBRUSH, lpszMenuName: *const u16, lpszClassName: *const u16 }
    #[repr(C)] struct MSG { hwnd: HWND, message: UINT, wParam: WPARAM, lParam: LPARAM, time: DWORD, pt: POINT, lPrivate: DWORD }
    #[repr(C)] struct PAINTSTRUCT { hdc: HDC, fErase: BOOL, rcPaint: RECT, fRestore: BOOL, fIncUpdate: BOOL, rgbReserved: [u8; 32] }
    #[repr(C)] struct OPENFILENAMEW {
        lStructSize: DWORD, hwndOwner: HWND, hInstance: HINSTANCE, lpstrFilter: *const u16,
        lpstrCustomFilter: *mut u16, nMaxCustFilter: DWORD, nFilterIndex: DWORD,
        lpstrFile: *mut u16, nMaxFile: DWORD, lpstrFileTitle: *mut u16, nMaxFileTitle: DWORD,
        lpstrInitialDir: *const u16, lpstrTitle: *const u16, Flags: DWORD, nFileOffset: WORD,
        nFileExtension: WORD, lpstrDefExt: *const u16, lCustData: LPARAM,
        lpfnHook: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> UINT>,
        lpTemplateName: *const u16, pvReserved: *mut c_void, dwReserved: DWORD, FlagsEx: DWORD,
    }
    #[repr(C)]
    struct CHARFORMAT2W {
        cbSize: UINT,
        dwMask: DWORD,
        dwEffects: DWORD,
        yHeight: LONG,
        yOffset: LONG,
        crTextColor: DWORD,
        bCharSet: u8,
        bPitchAndFamily: u8,
        szFaceName: [u16; 32],
        wWeight: WORD,
        sSpacing: i16,
        crBackColor: DWORD,
        lcid: DWORD,
        dwReserved: DWORD,
        sStyle: i16,
        wKerning: WORD,
        bUnderlineType: u8,
        bAnimation: u8,
        bRevAuthor: u8,
        bUnderlineColor: u8,
    }
    #[repr(C)]
    struct SETTEXTEX {
        flags: DWORD,
        codepage: UINT,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(c: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(ex: DWORD, class: *const u16, title: *const u16, style: DWORD, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: HMENU, inst: HINSTANCE, param: *mut c_void) -> HWND;
        fn DefWindowProcW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
        fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
        fn TranslateMessage(msg: *const MSG) -> BOOL;
        fn DispatchMessageW(msg: *const MSG) -> LRESULT;
        fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
        fn UpdateWindow(hwnd: HWND) -> BOOL;
        fn PostQuitMessage(code: i32);
        fn PostMessageW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> BOOL;
        fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
        fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> BOOL;
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
        fn ClientToScreen(hwnd: HWND, pt: *mut POINT) -> BOOL;
        fn ScreenToClient(hwnd: HWND, pt: *mut POINT) -> BOOL;
        fn GetCursorPos(pt: *mut POINT) -> BOOL;
        fn SetForegroundWindow(hwnd: HWND) -> BOOL;
        fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: UINT) -> BOOL;
        fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: UINT) -> i32;
        fn MoveWindow(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, repaint: BOOL) -> BOOL;
        fn SendMessageW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
        fn SetFocus(hwnd: HWND) -> HWND;
        fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
        fn DestroyWindow(hwnd: HWND) -> BOOL;
        fn GetWindowTextLengthW(hwnd: HWND) -> i32;
        fn GetWindowTextW(hwnd: HWND, text: *mut u16, max: i32) -> i32;
        fn SetWindowTextW(hwnd: HWND, text: *const u16) -> BOOL;
        fn CreateFontW(height: i32, width: i32, escapement: i32, orientation: i32, weight: i32, italic: DWORD, underline: DWORD, strike: DWORD, charset: DWORD, out_precision: DWORD, clip_precision: DWORD, quality: DWORD, pitch: DWORD, face: *const u16) -> HFONT;
        fn GetKeyState(key: i32) -> i16;
        fn SetProcessDpiAwarenessContext(context: *mut c_void) -> BOOL;
        fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
        fn CallWindowProcW(proc: isize, hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
        fn SetCapture(hwnd: HWND) -> HWND;
        fn ReleaseCapture() -> BOOL;
        fn MonitorFromWindow(hwnd: HWND, flags: DWORD) -> *mut c_void;
        fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MONITORINFO) -> BOOL;
        fn IsZoomed(hwnd: HWND) -> BOOL;
        fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> HCURSOR;
        fn SetCursor(cursor: HCURSOR) -> HCURSOR;
        fn TrackMouseEvent(tme: *mut TRACKMOUSEEVENT) -> BOOL;
        fn SetTimer(hwnd: HWND, id: usize, elapse: UINT, func: *const c_void) -> usize;
        fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
        fn SetLayeredWindowAttributes(hwnd: HWND, crKey: DWORD, bAlpha: u8, dwFlags: DWORD) -> BOOL;
        fn EnableWindow(hwnd: HWND, enable: BOOL) -> BOOL;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
        fn LoadLibraryW(name: *const u16) -> HINSTANCE;
        fn GetLastError() -> DWORD;
        fn SetLastError(error: DWORD);
        fn GetLocalTime(st: *mut SYSTEMTIME);
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: DWORD) -> HBRUSH;
        fn FillRect(dc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
        fn SetBkMode(dc: HDC, mode: i32) -> i32;
        fn SetBkColor(dc: HDC, color: DWORD) -> DWORD;
        fn SetTextColor(dc: HDC, color: DWORD) -> DWORD;
        fn DrawTextW(dc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: UINT) -> i32;
        fn CreatePen(style: i32, width: i32, color: DWORD) -> HGDIOBJ;
        fn SelectObject(dc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
        fn MoveToEx(dc: HDC, x: i32, y: i32, old: *mut POINT) -> BOOL;
        fn LineTo(dc: HDC, x: i32, y: i32) -> BOOL;
        fn Rectangle(dc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
        fn Ellipse(dc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
        fn GetStockObject(index: i32) -> HGDIOBJ;
        fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    }
    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL;
        fn GetSaveFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: HWND, attr: DWORD, value: *const c_void, size: DWORD) -> i32;
    }

    const CS_HREDRAW: UINT = 0x0002; const CS_VREDRAW: UINT = 0x0001; const CS_DBLCLKS: UINT = 0x0008;
    const WS_POPUP: DWORD = 0x80000000; const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF0000;
    const WS_THICKFRAME: DWORD = 0x00040000; const WS_MINIMIZEBOX: DWORD = 0x00020000;
    const WS_MAXIMIZEBOX: DWORD = 0x00010000; const WS_SYSMENU: DWORD = 0x00080000;
    const WS_EX_LAYERED: DWORD = 0x00080000; const WS_EX_TOPMOST: DWORD = 0x00000008;
    const WS_EX_TOOLWINDOW: DWORD = 0x00000080; const LWA_ALPHA: DWORD = 0x00000002;
    const WS_CHILD: DWORD = 0x40000000; const WS_VISIBLE: DWORD = 0x10000000; const WS_BORDER: DWORD = 0x00800000;
    const ES_MULTILINE: DWORD = 0x0004; const ES_AUTOVSCROLL: DWORD = 0x0040; const ES_AUTOHSCROLL: DWORD = 0x0080;
    const BS_DEFPUSHBUTTON: DWORD = 0x0001;
    const WM_NCCREATE: UINT = 0x0081; const WM_CREATE: UINT = 0x0001; const WM_SIZE: UINT = 0x0005;
    const WM_ACTIVATE: UINT = 0x0006; const WM_CLOSE: UINT = 0x0010; const WM_DESTROY: UINT = 0x0002;
    const WM_SYSCOMMAND: UINT = 0x0112; const WM_SYSKEYDOWN: UINT = 0x0104;
    const WM_PAINT: UINT = 0x000F; const WM_COMMAND: UINT = 0x0111; const WM_SETCURSOR: UINT = 0x0020;
    const WM_TIMER: UINT = 0x0113; const WM_MOUSELEAVE: UINT = 0x02A3; const WM_KILLFOCUS: UINT = 0x0008;
    const WM_LBUTTONUP: UINT = 0x0202; const WM_MBUTTONDOWN: UINT = 0x0207; const WM_MBUTTONUP: UINT = 0x0208;
    const WM_LBUTTONDOWN: UINT = 0x0201; const WM_MOUSEMOVE: UINT = 0x0200;
    const WM_MOUSEWHEEL: UINT = 0x020A; const WM_MOUSEHWHEEL: UINT = 0x020E;
    const WM_NCHITTEST: UINT = 0x0084; const WM_GETMINMAXINFO: UINT = 0x0024;
    const WM_CTLCOLOREDIT: UINT = 0x0133; const WM_KEYDOWN: UINT = 0x0100; const WM_CAPTURECHANGED: UINT = 0x0215;
    const WM_CUT: UINT = 0x0300; const WM_COPY: UINT = 0x0301; const WM_PASTE: UINT = 0x0302; const WM_CLEAR: UINT = 0x0303;
    const WM_SETFONT: UINT = 0x0030; const WM_APP: UINT = 0x8000; const WM_APP_INIT_EDITOR: UINT = WM_APP + 7;
    const EN_CHANGE: usize = 0x0300;
    const ENM_CHANGE: LPARAM = 0x00000001;
    const EM_GETSEL: UINT = 0x00B0; const EM_SETSEL: UINT = 0x00B1; const EM_SETRECT: UINT = 0x00B3;
    const EM_LINESCROLL: UINT = 0x00B6; const EM_GETLINECOUNT: UINT = 0x00BA; const EM_LINEINDEX: UINT = 0x00BB;
    const EM_REPLACESEL: UINT = 0x00C2; const EM_GETLINE: UINT = 0x00C4; const EM_SETLIMITTEXT: UINT = 0x00C5;
    const EM_UNDO: UINT = 0x00C7; const EM_LINEFROMCHAR: UINT = 0x00C9; const EM_GETFIRSTVISIBLELINE: UINT = 0x00CE;
    const EM_SETMARGINS: UINT = 0x00D3; const EC_LEFTMARGIN: WPARAM = 1; const EC_RIGHTMARGIN: WPARAM = 2;
    const EM_GETCHARFORMAT: UINT = 0x043A;
    const EM_SETBKGNDCOLOR: UINT = 0x0443;
    const EM_SETCHARFORMAT: UINT = 0x0444;
    const EM_SETEVENTMASK: UINT = 0x0445;
    const EM_SETUNDOLIMIT: UINT = 0x0452;
    const EM_REDO: UINT = 0x0454;
    const EM_SETTEXTMODE: UINT = 0x0459;
    const EM_SETTEXTEX: UINT = 0x0461;
    const EM_EXLIMITTEXT: UINT = 0x0435;
    const TM_RICHTEXT: WPARAM = 2;
    const TM_MULTILEVELUNDO: WPARAM = 8;
    const SCF_DEFAULT: WPARAM = 0x0000;
    const SCF_SELECTION: WPARAM = 0x0001;
    const SCF_ALL: WPARAM = 0x0004;
    const CFM_BOLD: DWORD = 0x00000001;
    const CFM_ITALIC: DWORD = 0x00000002;
    const CFM_UNDERLINE: DWORD = 0x00000004;
    const CFM_STRIKEOUT: DWORD = 0x00000008;
    const CFM_LINK: DWORD = 0x00000020;
    const CFM_FACE: DWORD = 0x20000000;
    const CFM_COLOR: DWORD = 0x40000000;
    const CFM_SIZE: DWORD = 0x80000000;
    const CFE_BOLD: DWORD = 0x0001;
    const CFE_ITALIC: DWORD = 0x0002;
    const CFE_UNDERLINE: DWORD = 0x0004;
    const CFE_STRIKEOUT: DWORD = 0x0008;
    const CFE_LINK: DWORD = 0x0020;
    const ST_SELECTION: DWORD = 2;
    const GWLP_WNDPROC: i32 = -4; const NULL_BRUSH: i32 = 5; const MONITOR_DEFAULTTONEAREST: DWORD = 2;
    const SW_SHOW: i32 = 5; const SW_MINIMIZE: i32 = 6; const SW_MAXIMIZE: i32 = 3; const SW_RESTORE: i32 = 9;
    const SWP_NOZORDER: UINT = 0x0004; const SWP_NOACTIVATE: UINT = 0x0010;
    const SC_CLOSE: WPARAM = 0xF060;
    const TME_LEAVE: DWORD = 0x00000002;
    const IDC_ARROW: *const u16 = 32512usize as *const u16;
    const IDC_IBEAM: *const u16 = 32513usize as *const u16;
    const VK_TAB: u32 = 0x09; const VK_RETURN: u32 = 0x0D; const VK_ESCAPE: i32 = 0x1B;
    const VK_UP: u32 = 0x26; const VK_DOWN: u32 = 0x28;
    const VK_F4: u32 = 0x73; const VK_F5: u32 = 0x74;
    const VK_ADD: u32 = 0x6B; const VK_SUBTRACT: u32 = 0x6D;
    const VK_OEM_PLUS: u32 = 0xBB; const VK_OEM_MINUS: u32 = 0xBD;
    const VK_0: u32 = 0x30; const VK_NUMPAD0: u32 = 0x60;
    const HTCLIENT: LRESULT = 1; const HTCAPTION: LRESULT = 2;
    const HTLEFT: LRESULT = 10; const HTRIGHT: LRESULT = 11; const HTTOP: LRESULT = 12;
    const HTTOPLEFT: LRESULT = 13; const HTTOPRIGHT: LRESULT = 14; const HTBOTTOM: LRESULT = 15;
    const HTBOTTOMLEFT: LRESULT = 16; const HTBOTTOMRIGHT: LRESULT = 17;
    const MB_YESNOCANCEL: UINT = 0x00000003; const MB_ICONQUESTION: UINT = 0x00000020;
    const IDYES: i32 = 6; const IDNO: i32 = 7;
    const OFN_FILEMUSTEXIST: DWORD = 0x1000; const OFN_PATHMUSTEXIST: DWORD = 0x0800; const OFN_OVERWRITEPROMPT: DWORD = 0x00000002;
    const COLOR_EDIT_BG: DWORD = 0x00272727; const COLOR_TEXT: DWORD = 0x00CCCCCC;
    const COLOR_LINK: DWORD = 0x00FFAA55; // BGR for soft sky blue
    const TITLE_H: i32 = 38; const TOOL_H: i32 = 36; const STATUS_H: i32 = 28; const EDIT_ID: usize = 100;
    const TIMER_ANIM: usize = 1;
    const MAX_TEXT_CHARS: usize = 0x7FFF_FFFE;
    const BASE_TWIPS: LONG = 220; // 11pt

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum WinAnim {
        None,
        Appearing { step: u8, target: RECT },
        Closing { step: u8, start: RECT },
        Minimizing { step: u8, start: RECT },
        MaximizeToggle { step: u8, to_max: bool, start: RECT, end: RECT },
    }

    #[derive(Clone)]
    struct MenuEntry { id: u32, label: &'static str, shortcut: &'static str, checked: bool, separator: bool, submenu: bool }
    struct MenuPopupState { owner: HWND, hwnd: HWND, items: Vec<MenuEntry>, hover: Option<usize>, item_h: i32, sep_h: i32, width: i32 }
    static mut MENU_POPUP: Option<MenuPopupState> = None;

    struct LinkDialogState { owner: HWND, hwnd: HWND, text_edit: HWND, url_edit: HWND }
    static mut LINK_DIALOG: Option<LinkDialogState> = None;

    fn file_menu_entries() -> Vec<MenuEntry> {
        vec![
            MenuEntry { id: 1001, label: "New tab", shortcut: "Ctrl+N", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1002, label: "New window", shortcut: "Ctrl+Shift+N", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1003, label: "New Markdown tab", shortcut: "", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1004, label: "Open", shortcut: "Ctrl+O", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1005, label: "Recent", shortcut: "", checked: false, separator: false, submenu: true },
            MenuEntry { id: 1006, label: "Save", shortcut: "Ctrl+S", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1007, label: "Save as", shortcut: "Ctrl+Shift+S", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1008, label: "Save all", shortcut: "Ctrl+Alt+S", checked: false, separator: false, submenu: false },
            MenuEntry { id: 0, label: "", shortcut: "", checked: false, separator: true, submenu: false },
            MenuEntry { id: 1009, label: "Page setup", shortcut: "", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1010, label: "Print", shortcut: "Ctrl+P", checked: false, separator: false, submenu: false },
            MenuEntry { id: 0, label: "", shortcut: "", checked: false, separator: true, submenu: false },
            MenuEntry { id: 1011, label: "Close tab", shortcut: "Ctrl+W", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1012, label: "Close window", shortcut: "Ctrl+Shift+W", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1013, label: "Exit", shortcut: "", checked: false, separator: false, submenu: false },
        ]
    }
    fn edit_menu_entries() -> Vec<MenuEntry> {
        vec![
            MenuEntry { id: 1101, label: "Undo", shortcut: "Ctrl+Z", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1115, label: "Redo", shortcut: "Ctrl+Y", checked: false, separator: false, submenu: false },
            MenuEntry { id: 0, label: "", shortcut: "", checked: false, separator: true, submenu: false },
            MenuEntry { id: 1102, label: "Cut", shortcut: "Ctrl+X", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1103, label: "Copy", shortcut: "Ctrl+C", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1104, label: "Paste", shortcut: "Ctrl+V", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1105, label: "Delete", shortcut: "Del", checked: false, separator: false, submenu: false },
            MenuEntry { id: 0, label: "", shortcut: "", checked: false, separator: true, submenu: false },
            MenuEntry { id: 1113, label: "Select all", shortcut: "Ctrl+A", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1114, label: "Time/Date", shortcut: "F5", checked: false, separator: false, submenu: false },
            MenuEntry { id: 0, label: "", shortcut: "", checked: false, separator: true, submenu: false },
            MenuEntry { id: 1310, label: "Clear formatting", shortcut: "", checked: false, separator: false, submenu: false },
        ]
    }
    unsafe fn view_menu_entries() -> Vec<MenuEntry> {
        let show_status = APP.as_ref().map(|a| a.show_status).unwrap_or(true);
        let word_wrap = APP.as_ref().map(|a| a.word_wrap).unwrap_or(true);
        vec![
            MenuEntry { id: 1205, label: "Zoom in", shortcut: "Ctrl++", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1206, label: "Zoom out", shortcut: "Ctrl+-", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1207, label: "Restore default zoom", shortcut: "Ctrl+0", checked: false, separator: false, submenu: false },
            MenuEntry { id: 0, label: "", shortcut: "", checked: false, separator: true, submenu: false },
            MenuEntry { id: 1202, label: "Status bar", shortcut: "", checked: show_status, separator: false, submenu: false },
            MenuEntry { id: 1203, label: "Word wrap", shortcut: "", checked: word_wrap, separator: false, submenu: false },
        ]
    }
    fn heading_menu_entries() -> Vec<MenuEntry> {
        vec![
            MenuEntry { id: 1320, label: "Title / Heading 1", shortcut: "20pt", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1321, label: "Heading 2", shortcut: "16pt", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1322, label: "Heading 3", shortcut: "13pt", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1323, label: "Heading 4", shortcut: "12pt", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1324, label: "Body (normal)", shortcut: "11pt", checked: false, separator: false, submenu: false },
        ]
    }
    fn list_menu_entries() -> Vec<MenuEntry> {
        vec![
            MenuEntry { id: 1330, label: "Bulleted list", shortcut: "• ", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1331, label: "Numbered list", shortcut: "1. ", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1332, label: "Checklist", shortcut: "☐ ", checked: false, separator: false, submenu: false },
        ]
    }
    fn table_menu_entries() -> Vec<MenuEntry> {
        vec![
            MenuEntry { id: 1340, label: "Insert 2 × 2 table", shortcut: "", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1341, label: "Insert 3 × 3 table", shortcut: "", checked: false, separator: false, submenu: false },
            MenuEntry { id: 1342, label: "Insert 4 × 4 table", shortcut: "", checked: false, separator: false, submenu: false },
        ]
    }

    fn wide(s: &str) -> Vec<u16> { OsStr::new(s).encode_wide().chain(Some(0)).collect() }
    fn set_face(cf: &mut CHARFORMAT2W, name: &str) {
        cf.szFaceName = [0; 32];
        for (i, ch) in name.encode_utf16().take(31).enumerate() { cf.szFaceName[i] = ch; }
    }
    fn zero_cf() -> CHARFORMAT2W {
        unsafe {
            let mut cf: CHARFORMAT2W = std::mem::zeroed();
            cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
            cf
        }
    }

    unsafe fn apply_default_rich_style(editor: HWND, zoom: i32) {
        let mut cf = zero_cf();
        cf.dwMask = CFM_FACE | CFM_SIZE | CFM_COLOR | CFM_BOLD | CFM_ITALIC | CFM_STRIKEOUT | CFM_UNDERLINE;
        cf.dwEffects = 0;
        cf.yHeight = (BASE_TWIPS * zoom) / 100;
        cf.crTextColor = COLOR_TEXT;
        set_face(&mut cf, "Consolas");
        SendMessageW(editor, EM_SETCHARFORMAT, SCF_DEFAULT, &cf as *const _ as isize);
        SendMessageW(editor, EM_SETBKGNDCOLOR, 0, COLOR_EDIT_BG as isize);
    }

    unsafe fn toggle_cf_effect(editor: HWND, mask: DWORD, effect: DWORD) {
        if editor.is_null() { return; }
        let mut cur = zero_cf();
        cur.dwMask = mask;
        SendMessageW(editor, EM_GETCHARFORMAT, SCF_SELECTION, &mut cur as *mut _ as isize);
        let is_on = (cur.dwEffects & effect) != 0;
        let mut next = zero_cf();
        next.dwMask = mask;
        next.dwEffects = if is_on { 0 } else { effect };
        SendMessageW(editor, EM_SETCHARFORMAT, SCF_SELECTION, &next as *const _ as isize);
        SetFocus(editor);
    }

    unsafe fn apply_heading_style(editor: HWND, y_height_twips: LONG, bold: bool) {
        if editor.is_null() { return; }
        let mut cf = zero_cf();
        cf.dwMask = CFM_SIZE | CFM_BOLD | CFM_COLOR;
        cf.yHeight = y_height_twips;
        cf.dwEffects = if bold { CFE_BOLD } else { 0 };
        cf.crTextColor = if bold { 0x00FFFFFF } else { COLOR_TEXT };
        SendMessageW(editor, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);
        SetFocus(editor);
    }

    unsafe fn apply_clear_selection_formatting(editor: HWND, zoom: i32) {
        if editor.is_null() { return; }
        let mut cf = zero_cf();
        cf.dwMask = CFM_BOLD | CFM_ITALIC | CFM_UNDERLINE | CFM_STRIKEOUT | CFM_LINK | CFM_SIZE | CFM_COLOR | CFM_FACE;
        cf.dwEffects = 0;
        cf.yHeight = (BASE_TWIPS * zoom) / 100;
        cf.crTextColor = COLOR_TEXT;
        set_face(&mut cf, "Consolas");
        SendMessageW(editor, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);
        SetFocus(editor);
    }

    unsafe fn insert_formatted_link(editor: HWND, text: &str, url: &str) {
        if editor.is_null() { return; }
        let label = if text.trim().is_empty() { url } else { text };
        let w = wide(label);
        let mut s: usize = 0; let mut e: usize = 0;
        SendMessageW(editor, EM_GETSEL, &mut s as *mut usize as usize, &mut e as *mut usize as isize);
        SendMessageW(editor, EM_REPLACESEL, 1, w.as_ptr() as isize);
        let end = s + label.encode_utf16().count();
        SendMessageW(editor, EM_SETSEL, s, end as isize);
        let mut cf = zero_cf();
        cf.dwMask = CFM_UNDERLINE | CFM_COLOR | CFM_LINK;
        cf.dwEffects = CFE_UNDERLINE | CFE_LINK;
        cf.crTextColor = COLOR_LINK;
        SendMessageW(editor, EM_SETCHARFORMAT, SCF_SELECTION, &cf as *const _ as isize);
        // Move caret past link and reset formatting so following text isn't stuck blue/underlined
        SendMessageW(editor, EM_SETSEL, end, end as isize);
        let mut reset = zero_cf();
        reset.dwMask = CFM_UNDERLINE | CFM_COLOR | CFM_LINK;
        reset.dwEffects = 0;
        reset.crTextColor = COLOR_TEXT;
        SendMessageW(editor, EM_SETCHARFORMAT, SCF_SELECTION, &reset as *const _ as isize);
        SetFocus(editor);
    }

    unsafe fn insert_rtf_table(editor: HWND, rows: usize, cols: usize) {
        if editor.is_null() { return; }
        let rtf = make_rtf_table(rows, cols);
        if let Ok(cstr) = CString::new(rtf) {
            let st = SETTEXTEX { flags: ST_SELECTION, codepage: 1200 };
            let _ = st;
            // For RTF in ANSI codepage (default), codepage = 0 with ST_SELECTION inserts RTF directly at caret
            let st_ansi = SETTEXTEX { flags: ST_SELECTION, codepage: 0 };
            SendMessageW(editor, EM_SETTEXTEX, &st_ansi as *const _ as usize, cstr.as_ptr() as isize);
        }
        SetFocus(editor);
    }

    unsafe fn get_selection_text(editor: HWND) -> (usize, usize, String) {
        if editor.is_null() { return (0, 0, String::new()); }
        let mut s: usize = 0; let mut e: usize = 0;
        SendMessageW(editor, EM_GETSEL, &mut s as *mut usize as usize, &mut e as *mut usize as isize);
        if s >= e { return (s, e, String::new()); }
        let len = GetWindowTextLengthW(editor).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        GetWindowTextW(editor, buf.as_mut_ptr(), (len + 1) as i32);
        let start = s.min(len);
        let end = e.min(len);
        (start, end, String::from_utf16_lossy(&buf[start..end]))
    }
    unsafe fn replace_selection_with(editor: HWND, text: &str) {
        if editor.is_null() { return; }
        let w = wide(text);
        SendMessageW(editor, EM_REPLACESEL, 1, w.as_ptr() as isize);
        SetFocus(editor);
    }
    unsafe fn read_line_text(editor: HWND, line_idx: usize) -> String {
        let mut buf = [0u16; 258];
        buf[0] = 256;
        let copied = SendMessageW(editor, EM_GETLINE, line_idx, buf.as_mut_ptr() as isize).max(0) as usize;
        String::from_utf16_lossy(&buf[..copied.min(256)])
    }
    unsafe fn handle_auto_list_tab(editor: HWND) -> bool {
        let (s, e, _) = get_selection_text(editor);
        if s != e { return false; }
        let line_idx = SendMessageW(editor, EM_LINEFROMCHAR, s, 0).max(0) as usize;
        let line_str = read_line_text(editor, line_idx);
        if line_str.trim() == "-" {
            let line_start = SendMessageW(editor, EM_LINEINDEX, line_idx, 0).max(0) as usize;
            SendMessageW(editor, EM_SETSEL, line_start, (line_start + line_str.encode_utf16().count()) as isize);
            replace_selection_with(editor, "• ");
            return true;
        }
        false
    }
    unsafe fn handle_list_enter_key(editor: HWND) -> bool {
        let (s, e, _) = get_selection_text(editor);
        if s != e { return false; }
        let line_idx = SendMessageW(editor, EM_LINEFROMCHAR, s, 0).max(0) as usize;
        let line_str = read_line_text(editor, line_idx);
        match handle_list_enter(&line_str) {
            EnterListAction::Continue(prefix) => {
                replace_selection_with(editor, prefix);
                true
            }
            EnterListAction::ExitList => {
                let line_start = SendMessageW(editor, EM_LINEINDEX, line_idx, 0).max(0) as usize;
                let line_len = line_str.trim_end_matches(&['\r', '\n'][..]).encode_utf16().count();
                SendMessageW(editor, EM_SETSEL, line_start, (line_start + line_len) as isize);
                replace_selection_with(editor, "");
                true
            }
            EnterListAction::None => false,
        }
    }

    // Link insertion modal dialog (zero-dep pure Win32)
    unsafe fn close_link_dialog() {
        if let Some(d) = LINK_DIALOG.take() {
            EnableWindow(d.owner, 1);
            if !d.hwnd.is_null() { DestroyWindow(d.hwnd); }
            SetForegroundWindow(d.owner);
            SetFocus(a_editor());
        }
    }
    unsafe extern "system" fn link_dlg_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT { hdc: null_mut(), fErase: 0, rcPaint: RECT::default(), fRestore: 0, fIncUpdate: 0, rgbReserved: [0; 32] };
                let dc = BeginPaint(hwnd, &mut ps);
                SetBkMode(dc, 1);
                let mut r = RECT::default();
                GetClientRect(hwnd, &mut r);
                fill(dc, 0, 0, r.right, r.bottom, rgb(43, 43, 43));
                draw_text(dc, "Display text:", 16, 16, 200, 18, rgb(220, 220, 220), 12, false);
                draw_text(dc, "URL / Link:", 16, 70, 200, 18, rgb(220, 220, 220), 12, false);
                EndPaint(hwnd, &ps);
                0
            }
            WM_COMMAND => {
                let id = (wp & 0xFFFF) as u32;
                if id == 1 {
                    let (t, u) = if let Some(d) = LINK_DIALOG.as_ref() {
                        (read_editor_text(d.text_edit), read_editor_text(d.url_edit))
                    } else { (String::new(), String::new()) };
                    close_link_dialog();
                    if !u.trim().is_empty() {
                        insert_formatted_link(a_editor(), &t, u.trim());
                    }
                } else if id == 2 {
                    close_link_dialog();
                }
                0
            }
            WM_CLOSE => { close_link_dialog(); 0 }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    unsafe fn show_link_dialog(owner: HWND) {
        close_link_dialog();
        let (_, _, prefill) = get_selection_text(a_editor());
        let inst = GetModuleHandleW(null());
        let cls = wide("CustomNotepadLinkDlg");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(link_dlg_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
        };
        RegisterClassW(&wc);
        let mut wr = RECT::default();
        GetWindowRect(owner, &mut wr);
        let w = 380; let h = 210;
        let x = wr.left + ((wr.right - wr.left - w) / 2).max(20);
        let y = wr.top + ((wr.bottom - wr.top - h) / 2).max(20);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            wide("Insert link").as_ptr(),
            WS_POPUP | WS_SYSMENU | WS_VISIBLE,
            x, y, w, h,
            owner, null_mut(), inst, null_mut(),
        );
        if hwnd.is_null() { return; }
        let dark: i32 = 1;
        DwmSetWindowAttribute(hwnd, 20, &dark as *const _ as *const c_void, size_of::<i32>() as u32);
        let rounded: i32 = 2;
        DwmSetWindowAttribute(hwnd, 33, &rounded as *const _ as *const c_void, size_of::<i32>() as u32);

        let text_edit = CreateWindowExW(0, wide("EDIT").as_ptr(), wide(&prefill).as_ptr(), WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL, 16, 38, w - 32, 24, hwnd, 10 as HMENU, inst, null_mut());
        let url_edit = CreateWindowExW(0, wide("EDIT").as_ptr(), wide("https://").as_ptr(), WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL, 16, 92, w - 32, 24, hwnd, 11 as HMENU, inst, null_mut());
        CreateWindowExW(0, wide("BUTTON").as_ptr(), wide("Insert").as_ptr(), WS_CHILD | WS_VISIBLE | BS_DEFPUSHBUTTON, w - 180, 140, 76, 28, hwnd, 1 as HMENU, inst, null_mut());
        CreateWindowExW(0, wide("BUTTON").as_ptr(), wide("Cancel").as_ptr(), WS_CHILD | WS_VISIBLE, w - 92, 140, 76, 28, hwnd, 2 as HMENU, inst, null_mut());

        EnableWindow(owner, 0);
        LINK_DIALOG = Some(LinkDialogState { owner, hwnd, text_edit, url_edit });
        SetFocus(if prefill.is_empty() { text_edit } else { url_edit });
    }

    fn error_log(message: &str) {
        use std::io::Write;
        let path = std::env::temp_dir().join("custom-notepad-error.log");
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{message}");
        }
    }
    fn rgb(r: u8, g: u8, b: u8) -> DWORD { (r as DWORD) | ((g as DWORD) << 8) | ((b as DWORD) << 16) }
    fn draw_text(dc: HDC, s: &str, x: i32, y: i32, w: i32, h: i32, color: DWORD, size: i32, bold: bool) {
        unsafe {
            SetTextColor(dc, color);
            let face = wide("Segoe UI");
            let font = CreateFontW(-size, 0, 0, 0, if bold { 600 } else { 400 }, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
            let old = SelectObject(dc, font);
            let mut r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let t = wide(s);
            DrawTextW(dc, t.as_ptr(), -1, &mut r, 0x00000020 | 0x00000004 | 0x00008000);
            SelectObject(dc, old);
            DeleteObject(font);
        }
    }
    fn draw_text_italic(dc: HDC, s: &str, x: i32, y: i32, w: i32, h: i32, color: DWORD, size: i32) {
        unsafe {
            SetTextColor(dc, color);
            let face = wide("Segoe UI");
            let font = CreateFontW(-size, 0, 0, 0, 400, 1, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
            let old = SelectObject(dc, font);
            let mut r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let t = wide(s);
            DrawTextW(dc, t.as_ptr(), -1, &mut r, 0x00000001 | 0x00000020 | 0x00000004);
            SelectObject(dc, old);
            DeleteObject(font);
        }
    }
    fn draw_text_right(dc: HDC, s: &str, x: i32, y: i32, w: i32, h: i32, color: DWORD, size: i32) {
        unsafe {
            SetTextColor(dc, color);
            let face = wide("Segoe UI");
            let font = CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
            let old = SelectObject(dc, font);
            let mut r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let t = wide(s);
            DrawTextW(dc, t.as_ptr(), -1, &mut r, 0x00000002 | 0x00000020 | 0x00000004);
            SelectObject(dc, old);
            DeleteObject(font);
        }
    }
    fn fill(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: DWORD) {
        unsafe { let r = RECT { left: x, top: y, right: x + w, bottom: y + h }; let b = CreateSolidBrush(color); FillRect(dc, &r, b); DeleteObject(b); }
    }
    fn line(dc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: DWORD, width: i32) {
        unsafe { let p = CreatePen(0, width, color); let old = SelectObject(dc, p); MoveToEx(dc, x1, y1, null_mut()); LineTo(dc, x2, y2); SelectObject(dc, old); DeleteObject(p); }
    }
    fn box_rect(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: DWORD) {
        unsafe { let p = CreatePen(0, 1, color); let old = SelectObject(dc, p); Rectangle(dc, x, y, x + w, y + h); SelectObject(dc, old); DeleteObject(p); }
    }
    fn dot(dc: HDC, cx: i32, cy: i32, r: i32, color: DWORD) {
        unsafe {
            let b = CreateSolidBrush(color);
            let p = CreatePen(0, 1, color);
            let old_b = SelectObject(dc, b);
            let old_p = SelectObject(dc, p);
            Ellipse(dc, cx - r, cy - r, cx + r, cy + r);
            SelectObject(dc, old_b);
            SelectObject(dc, old_p);
            DeleteObject(b);
            DeleteObject(p);
        }
    }

    fn menu_hit_index(state: &MenuPopupState, y: i32) -> Option<usize> {
        let mut cy = 4;
        for (idx, item) in state.items.iter().enumerate() {
            let h = if item.separator { state.sep_h } else { state.item_h };
            if y >= cy && y < cy + h && !item.separator { return Some(idx); }
            cy += h;
        }
        None
    }
    unsafe fn close_menu_popup() {
        if let Some(m) = MENU_POPUP.take() {
            if !m.hwnd.is_null() { DestroyWindow(m.hwnd); }
        }
    }
    unsafe extern "system" fn menu_wndproc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT { hdc: null_mut(), fErase: 0, rcPaint: RECT::default(), fRestore: 0, fIncUpdate: 0, rgbReserved: [0; 32] };
                let dc = BeginPaint(hwnd, &mut ps);
                let orig_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
                SetBkMode(dc, 1);
                let mut r = RECT::default();
                GetClientRect(hwnd, &mut r);
                fill(dc, 0, 0, r.right, r.bottom, rgb(43, 43, 43));
                box_rect(dc, 0, 0, r.right, r.bottom, rgb(62, 62, 62));
                if let Some(m) = MENU_POPUP.as_ref() {
                    let mut cy = 4;
                    for (idx, item) in m.items.iter().enumerate() {
                        if item.separator {
                            line(dc, 8, cy + m.sep_h / 2, m.width - 8, cy + m.sep_h / 2, rgb(62, 62, 62), 1);
                            cy += m.sep_h;
                        } else {
                            if m.hover == Some(idx) { fill(dc, 4, cy + 1, m.width - 8, m.item_h - 2, rgb(62, 62, 62)); }
                            if item.checked { draw_text(dc, "✓", 10, cy + 7, 16, 18, rgb(235, 235, 235), 12, false); }
                            draw_text(dc, item.label, 28, cy + 7, m.width - 118, 18, rgb(240, 240, 240), 13, false);
                            if item.submenu {
                                line(dc, m.width - 20, cy + 11, m.width - 15, cy + 16, rgb(185, 185, 185), 1);
                                line(dc, m.width - 15, cy + 16, m.width - 20, cy + 21, rgb(185, 185, 185), 1);
                            } else if !item.shortcut.is_empty() {
                                draw_text_right(dc, item.shortcut, m.width - 110, cy + 8, 94, 18, rgb(170, 170, 170), 12);
                            }
                            cy += m.item_h;
                        }
                    }
                }
                SelectObject(dc, orig_brush);
                EndPaint(hwnd, &ps);
                0
            }
            WM_MOUSEMOVE => {
                let y = ((lp >> 16) as u16 as i16) as i32;
                let mut changed = false;
                if let Some(m) = MENU_POPUP.as_mut() {
                    let next = menu_hit_index(m, y);
                    if m.hover != next { m.hover = next; changed = true; }
                }
                if changed { InvalidateRect(hwnd, null(), 0); }
                0
            }
            WM_LBUTTONUP => {
                let y = ((lp >> 16) as u16 as i16) as i32;
                let mut selected: Option<(HWND, u32)> = None;
                if let Some(m) = MENU_POPUP.as_ref() {
                    if let Some(idx) = menu_hit_index(m, y) {
                        let id = m.items[idx].id;
                        if id != 0 { selected = Some((m.owner, id)); }
                    }
                }
                close_menu_popup();
                if let Some((owner, id)) = selected { PostMessageW(owner, WM_COMMAND, id as usize, 0); }
                0
            }
            WM_KEYDOWN => {
                if wp as i32 == VK_ESCAPE {
                    let owner = MENU_POPUP.as_ref().map(|m| m.owner).unwrap_or(null_mut());
                    close_menu_popup();
                    if !owner.is_null() { SetFocus(owner); }
                }
                0
            }
            WM_KILLFOCUS => { close_menu_popup(); 0 }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    unsafe fn show_dark_menu(owner: HWND, anchor_x: i32, items: Vec<MenuEntry>) {
        close_menu_popup();
        let inst = GetModuleHandleW(null());
        let cls = wide("CustomNotepadDarkMenu");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(menu_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
        };
        RegisterClassW(&wc);
        let item_h = 32; let sep_h = 9; let width = 260;
        let total_h = 8 + items.iter().map(|i| if i.separator { sep_h } else { item_h }).sum::<i32>();
        let mut pt = POINT { x: anchor_x, y: TITLE_H + TOOL_H };
        ClientToScreen(owner, &mut pt);
        let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, cls.as_ptr(), wide("").as_ptr(), WS_POPUP | WS_VISIBLE, pt.x, pt.y, width, total_h, owner, null_mut(), inst, null_mut());
        if hwnd.is_null() { return; }
        let rounded: i32 = 2;
        DwmSetWindowAttribute(hwnd, 33, &rounded as *const _ as *const c_void, size_of::<i32>() as u32);
        MENU_POPUP = Some(MenuPopupState { owner, hwnd, items, hover: None, item_h, sep_h, width });
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
    }

    #[derive(Clone)]
    struct Doc {
        id: u64,
        title: String,
        text: String,
        text_stale: bool,
        path: Option<PathBuf>,
        dirty: bool,
        sel_start: usize,
        sel_end: usize,
        scroll_y: i32,
        encoding: String,
        line_ending: String,
    }
    static mut NEXT_TAB_ID: u64 = 1;
    fn new_doc(title: String, text: String, path: Option<PathBuf>, dirty: bool, encoding: &str, eol: &str) -> Doc {
        unsafe {
            let id = NEXT_TAB_ID;
            NEXT_TAB_ID = NEXT_TAB_ID.wrapping_add(1).max(1);
            Doc { id, title, text, text_stale: false, path, dirty, sel_start: 0, sel_end: 0, scroll_y: 0, encoding: encoding.into(), line_ending: eol.into() }
        }
    }
    struct App {
        hwnd: HWND,
        editor: HWND,
        is_richedit: bool,
        edit_font: HFONT,
        edit_brush: HBRUSH,
        old_edit_proc: isize,
        dragging_scroll: bool,
        drag_offset: i32,
        wheel_remainder: i32,
        tab_wheel_remainder: i32,
        tabs: Vec<Doc>,
        active: usize,
        status: String,
        show_status: bool,
        word_wrap: bool,
        zoom: i32,
        scroll: usize,
        loading: bool,
        pressed: Option<HitTarget>,
        middle_pressed_tab: Option<usize>,
        cursor_armed: bool,
        tracking_leave: bool,
        win_anim: WinAnim,
        restore_rect: RECT,
        closing_tab_anim: Option<(usize, i32)>,
        anim_timer_active: bool,
    }
    static mut APP: Option<App> = None;

    fn lerp_rect(a: RECT, b: RECT, t: f32) -> RECT {
        let ease = 1.0 - (1.0 - t).powi(3);
        RECT {
            left: (a.left as f32 + (b.left - a.left) as f32 * ease) as i32,
            top: (a.top as f32 + (b.top - a.top) as f32 * ease) as i32,
            right: (a.right as f32 + (b.right - a.right) as f32 * ease) as i32,
            bottom: (a.bottom as f32 + (b.bottom - a.bottom) as f32 * ease) as i32,
        }
    }
    fn scaled_center_rect(r: RECT, scale: f32) -> RECT {
        let cx = (r.left + r.right) / 2;
        let cy = (r.top + r.bottom) / 2;
        let hw = (((r.right - r.left) as f32 * scale) / 2.0) as i32;
        let hh = (((r.bottom - r.top) as f32 * scale) / 2.0) as i32;
        RECT { left: cx - hw, top: cy - hh, right: cx + hw, bottom: cy + hh }
    }

    unsafe fn start_anim_timer(hwnd: HWND) {
        if let Some(a) = APP.as_mut() {
            if !a.anim_timer_active { SetTimer(hwnd, TIMER_ANIM, 16, null()); a.anim_timer_active = true; }
        }
    }
    unsafe fn stop_anim_timer_if_idle(hwnd: HWND) {
        if let Some(a) = APP.as_mut() {
            if a.anim_timer_active && a.win_anim == WinAnim::None && a.closing_tab_anim.is_none() {
                KillTimer(hwnd, TIMER_ANIM);
                a.anim_timer_active = false;
            }
        }
    }
    unsafe fn invalidate_chrome(hwnd: HWND) {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let top = RECT { left: 0, top: 0, right: r.right, bottom: TITLE_H };
        InvalidateRect(hwnd, &top, 0);
    }
    unsafe fn invalidate_status(hwnd: HWND) {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let bot = RECT { left: 0, top: (r.bottom - STATUS_H).max(0), right: r.right, bottom: r.bottom };
        InvalidateRect(hwnd, &bot, 0);
    }
    unsafe fn scroll_tabs_by(hwnd: HWND, dir: i32) {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        if let Some(a) = APP.as_mut() {
            let layout = ChromeLayout::new(r.right, a.tabs.len(), a.scroll);
            if !layout.show_scroll_arrows { return; }
            let next = step_tab_scroll(a.scroll, dir, a.tabs.len(), layout.visible_count);
            if next != a.scroll { a.scroll = next; invalidate_chrome(hwnd); }
        }
    }
    unsafe fn handle_tab_wheel(hwnd: HWND, msg: UINT, delta: i32) {
        let (n, rem) = {
            let a = APP.as_mut().unwrap();
            let base = if a.tab_wheel_remainder.signum() != 0 && delta.signum() != 0 && a.tab_wheel_remainder.signum() != delta.signum() { 0 } else { a.tab_wheel_remainder };
            let total = base.saturating_add(delta);
            (total / 60, total % 60)
        };
        if let Some(a) = APP.as_mut() { a.tab_wheel_remainder = rem; }
        if n != 0 {
            let dir = if msg == WM_MOUSEHWHEEL { n } else { -n };
            scroll_tabs_by(hwnd, dir);
        }
    }

    unsafe fn read_editor_text(editor: HWND) -> String {
        if editor.is_null() { return String::new(); }
        let len = GetWindowTextLengthW(editor).max(0);
        let mut b = vec![0u16; (len + 1) as usize];
        GetWindowTextW(editor, b.as_mut_ptr(), len + 1);
        String::from_utf16_lossy(&b[..len as usize])
    }
    unsafe fn read_first_title_from_editor(editor: HWND) -> String {
        if editor.is_null() { return "Untitled".into(); }
        let lines = SendMessageW(editor, EM_GETLINECOUNT, 0, 0).max(1) as usize;
        for i in 0..lines.min(16) {
            let s = read_line_text(editor, i);
            let trimmed = s.trim();
            if !trimmed.is_empty() { return trimmed.chars().take(32).collect(); }
        }
        "Untitled".into()
    }
    unsafe fn flush_active_text() {
        if let Some(a) = APP.as_mut() {
            if a.editor.is_null() || a.tabs.is_empty() { return; }
            if a.tabs[a.active].text_stale {
                let val = read_editor_text(a.editor);
                let doc = &mut a.tabs[a.active];
                doc.text = val;
                doc.line_ending = detect_line_ending(&doc.text).to_string();
                doc.text_stale = false;
            }
        }
    }
    fn mark_active_dirty_fast(hwnd: HWND) {
        unsafe {
            if let Some(a) = APP.as_mut() {
                if a.editor.is_null() || a.tabs.is_empty() || a.loading { return; }
                let doc = &mut a.tabs[a.active];
                let was_dirty = doc.dirty;
                doc.dirty = true;
                doc.text_stale = true;
                a.status.clear();
                if doc.path.is_none() {
                    let old_title = doc.title.clone();
                    doc.title = read_first_title_from_editor(a.editor);
                    if doc.title != old_title || !was_dirty { invalidate_chrome(hwnd); }
                } else if !was_dirty { invalidate_chrome(hwnd); }
            }
            invalidate_status(hwnd);
        }
    }

    unsafe fn set_zoom(hwnd: HWND, next_zoom: i32) {
        if let Some(a) = APP.as_mut() {
            a.zoom = clamp_zoom(next_zoom);
            if a.is_richedit {
                let mut cf = zero_cf();
                cf.dwMask = CFM_SIZE;
                cf.yHeight = (BASE_TWIPS * a.zoom) / 100;
                SendMessageW(a.editor, EM_SETCHARFORMAT, SCF_ALL, &cf as *const _ as isize);
            } else {
                let px = -((15 * a.zoom) / 100).max(8);
                let new_font = CreateFontW(px, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Consolas").as_ptr());
                if !new_font.is_null() {
                    SendMessageW(a.editor, WM_SETFONT, new_font as usize, 1);
                    if !a.edit_font.is_null() { DeleteObject(a.edit_font); }
                    a.edit_font = new_font;
                }
            }
            a.status = format!("Zoom {}%", a.zoom);
        }
        invalidate_status(hwnd);
    }
    unsafe fn insert_time_date(editor: HWND) {
        if editor.is_null() { return; }
        let mut st = SYSTEMTIME { wYear: 0, wMonth: 0, wDayOfWeek: 0, wDay: 0, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 };
        GetLocalTime(&mut st);
        replace_selection_with(editor, &format!("{:02}:{:02} {:04}-{:02}-{:02}", st.wHour, st.wMinute, st.wYear, st.wMonth, st.wDay));
    }

    unsafe fn snapshot_active() {
        flush_active_text();
        if let Some(a) = APP.as_mut() {
            if a.editor.is_null() || a.tabs.is_empty() { return; }
            let mut s = 0usize; let mut e = 0usize;
            SendMessageW(a.editor, EM_GETSEL, &mut s as *mut usize as usize, &mut e as *mut usize as isize);
            a.tabs[a.active].sel_start = s;
            a.tabs[a.active].sel_end = e;
            a.tabs[a.active].scroll_y = SendMessageW(a.editor, EM_GETFIRSTVISIBLELINE, 0, 0) as i32;
        }
    }
    unsafe fn ensure_active_visible(hwnd: HWND) {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        if let Some(a) = APP.as_mut() {
            let chrome = ChromeLayout::new(r.right, a.tabs.len(), 0);
            let visible = chrome.visible_count.max(1);
            if a.tabs.len() <= visible { a.scroll = 0; }
            else if a.active < a.scroll { a.scroll = a.active; }
            else if a.active >= a.scroll + visible { a.scroll = a.active - visible + 1; }
            else { a.scroll = a.scroll.min(a.tabs.len() - visible); }
        }
    }
    unsafe fn show_tab(hwnd: HWND, index: usize) {
        let (editor, text, s, e, scroll) = {
            let a = APP.as_mut().unwrap();
            if index >= a.tabs.len() { return; }
            a.active = index;
            let d = &a.tabs[index];
            (a.editor, d.text.clone(), d.sel_start, d.sel_end, d.scroll_y)
        };
        if let Some(a) = APP.as_mut() { a.loading = true; }
        SetWindowTextW(editor, wide(&text).as_ptr());
        SendMessageW(editor, EM_SETSEL, s, e as isize);
        SendMessageW(editor, EM_LINESCROLL, 0, scroll as isize);
        if let Some(a) = APP.as_mut() { a.loading = false; }
        ensure_active_visible(hwnd);
        SetFocus(editor);
        InvalidateRect(hwnd, null(), 0);
    }
    unsafe fn activate_tab(hwnd: HWND, index: usize) { snapshot_active(); show_tab(hwnd, index); }
    unsafe fn create_tab(hwnd: HWND) {
        snapshot_active();
        let index = {
            let a = APP.as_mut().unwrap();
            a.tabs.push(new_doc("Untitled".into(), String::new(), None, false, "UTF-8", "Windows (CRLF)"));
            a.tabs.len() - 1
        };
        show_tab(hwnd, index);
    }
    unsafe fn cycle_tab(hwnd: HWND, forward: bool) {
        let (len, active) = APP.as_ref().map(|a| (a.tabs.len(), a.active)).unwrap_or((1, 0));
        if len <= 1 { return; }
        activate_tab(hwnd, if forward { (active + 1) % len } else { (active + len - 1) % len });
    }
    unsafe fn request_exit(hwnd: HWND) { SendMessageW(hwnd, WM_CLOSE, 0, 0); }

    unsafe fn begin_close_tab(hwnd: HWND, index: usize) {
        snapshot_active();
        let (dirty, title, len) = match APP.as_ref() {
            Some(a) if index < a.tabs.len() => (a.tabs[index].dirty, a.tabs[index].title.clone(), a.tabs.len()),
            _ => return,
        };
        if dirty {
            let prompt = format!("Do you want to save changes to \"{title}\"?");
            let answer = MessageBoxW(hwnd, wide(&prompt).as_ptr(), wide("Custom Notepad").as_ptr(), MB_YESNOCANCEL | MB_ICONQUESTION);
            if answer == IDYES { if !save_index(hwnd, index, false) { return; } }
            else if answer != IDNO { return; }
        }
        if len == 1 { finish_close_tab(hwnd, index); return; }
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let initial_w = APP.as_ref()
            .and_then(|a| ChromeLayout::new(r.right, a.tabs.len(), a.scroll).tabs.into_iter().find(|(i, _, _)| *i == index))
            .map(|(_, rect, _)| rect.right - rect.left)
            .unwrap_or(78);
        if let Some(a) = APP.as_mut() { a.closing_tab_anim = Some((index, initial_w)); }
        start_anim_timer(hwnd);
    }
    unsafe fn finish_close_tab(hwnd: HWND, index: usize) {
        let (len, active) = match APP.as_ref() {
            Some(a) if index < a.tabs.len() => (a.tabs.len(), a.active),
            _ => return,
        };
        let next = close_tab_indices(len, active, index).1;
        if let Some(a) = APP.as_mut() {
            if len == 1 {
                a.tabs[0].text.clear();
                a.tabs[0].text.shrink_to_fit();
                a.tabs[0] = new_doc("Untitled".into(), String::new(), None, false, "UTF-8", "Windows (CRLF)");
                a.active = 0;
            } else {
                let mut removed = a.tabs.remove(index);
                removed.text.clear();
                removed.text.shrink_to_fit();
                drop(removed);
                a.tabs.shrink_to_fit();
                a.active = next.min(a.tabs.len() - 1);
            }
        }
        show_tab(hwnd, APP.as_ref().unwrap().active);
    }

    fn layout(hwnd: HWND) {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            ensure_active_visible(hwnd);
            if let Some(a) = APP.as_mut() {
                if !a.editor.is_null() {
                    let status_h = if a.show_status { STATUS_H } else { 0 };
                    MoveWindow(a.editor, 0, TITLE_H + TOOL_H, r.right, (r.bottom - TITLE_H - TOOL_H - status_h).max(0), 1);
                    SendMessageW(a.editor, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, ((18u32 << 16) | 18) as isize);
                    let mut inset = RECT { left: 18, top: 14, right: (r.right - 18).max(18), bottom: (r.bottom - TITLE_H - TOOL_H - status_h - 10).max(14) };
                    SendMessageW(a.editor, EM_SETRECT, 0, &mut inset as *mut RECT as isize);
                }
            }
        }
    }

    unsafe fn paint(hwnd: HWND) {
        let mut ps = PAINTSTRUCT { hdc: null_mut(), fErase: 0, rcPaint: RECT::default(), fRestore: 0, fIncUpdate: 0, rgbReserved: [0; 32] };
        let dc = BeginPaint(hwnd, &mut ps);
        let original_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let width = r.right;
        let (tab_count, tab_scroll, closing_anim) = APP.as_ref().map(|a| (a.tabs.len(), a.scroll, a.closing_tab_anim)).unwrap_or((0, 0, None));
        let chrome = ChromeLayout::new_with_anim(width, tab_count, tab_scroll, closing_anim);

        SetBkMode(dc, 1);
        fill(dc, 0, 0, width, TITLE_H, rgb(28, 28, 28));
        fill(dc, 0, TITLE_H, width, TOOL_H, rgb(39, 39, 39));
        line(dc, 0, TITLE_H + TOOL_H - 1, width, TITLE_H + TOOL_H - 1, rgb(52, 52, 52), 1);

        box_rect(dc, 13, 10, 13, 16, rgb(70, 190, 220));
        line(dc, 16, 15, 23, 15, rgb(70, 190, 220), 1);
        line(dc, 16, 19, 23, 19, rgb(70, 190, 220), 1);

        if let Some(a) = APP.as_ref() {
            for (i, tab_rect, close_rect) in chrome.tabs.iter() {
                let tw = tab_rect.right - tab_rect.left;
                if tw < 6 { continue; }
                if let Some(d) = a.tabs.get(*i) {
                    let is_active = *i == a.active;
                    if is_active { fill(dc, tab_rect.left, 4, tw, TITLE_H - 4, rgb(39, 39, 39)); }
                    if tw >= 44 {
                        let fg = if is_active { rgb(245, 245, 245) } else { rgb(165, 165, 165) };
                        draw_text(dc, &d.title, tab_rect.left + 10, 9, (tw - 36).max(8), 20, fg, 12, false);
                        let cx = (close_rect.left + close_rect.right) / 2;
                        let cy = (close_rect.top + close_rect.bottom) / 2;
                        if d.dirty { dot(dc, cx, cy, 3, if is_active { rgb(225, 225, 225) } else { rgb(160, 160, 160) }); }
                        else {
                            let x_col = if is_active { rgb(225, 225, 225) } else { rgb(140, 140, 140) };
                            line(dc, cx - 3, cy - 3, cx + 4, cy + 4, x_col, 1);
                            line(dc, cx + 3, cy - 3, cx - 4, cy + 4, x_col, 1);
                        }
                    }
                    line(dc, tab_rect.right - 1, 9, tab_rect.right - 1, 27, rgb(55, 55, 55), 1);
                }
            }
        }

        if chrome.show_scroll_arrows {
            line(dc, chrome.scroll_left.left + 12, 13, chrome.scroll_left.left + 7, 18, rgb(195, 195, 195), 1);
            line(dc, chrome.scroll_left.left + 7, 18, chrome.scroll_left.left + 12, 23, rgb(195, 195, 195), 1);
            line(dc, chrome.scroll_right.left + 9, 13, chrome.scroll_right.left + 14, 18, rgb(195, 195, 195), 1);
            line(dc, chrome.scroll_right.left + 14, 18, chrome.scroll_right.left + 9, 23, rgb(195, 195, 195), 1);
        }
        let px = chrome.new_tab.left;
        line(dc, px + 7, 18, px + 19, 18, rgb(220, 220, 220), 1);
        line(dc, px + 13, 12, px + 13, 24, rgb(220, 220, 220), 1);

        line(dc, chrome.minimize.left + 17, 18, chrome.minimize.left + 29, 18, rgb(220, 220, 220), 1);
        if IsZoomed(hwnd) != 0 {
            box_rect(dc, chrome.maximize.left + 19, 10, 9, 9, rgb(220, 220, 220));
            box_rect(dc, chrome.maximize.left + 15, 14, 9, 9, rgb(220, 220, 220));
        } else {
            box_rect(dc, chrome.maximize.left + 17, 12, 11, 11, rgb(220, 220, 220));
        }
        line(dc, chrome.close_window.left + 18, 13, chrome.close_window.left + 28, 23, rgb(220, 220, 220), 1);
        line(dc, chrome.close_window.left + 28, 13, chrome.close_window.left + 18, 23, rgb(220, 220, 220), 1);

        draw_text(dc, "File", 12, TITLE_H + 8, 35, 20, rgb(238, 238, 238), 13, false);
        draw_text(dc, "Edit", 56, TITLE_H + 8, 35, 20, rgb(238, 238, 238), 13, false);
        draw_text(dc, "View", 100, TITLE_H + 8, 42, 20, rgb(238, 238, 238), 13, false);

        let ic = rgb(228, 228, 228);
        let fh = chrome.fmt_heading;
        draw_text(dc, "H1", fh.left + 8, TITLE_H + 8, 24, 20, ic, 13, false);
        line(dc, fh.left + 32, TITLE_H + 16, fh.left + 36, TITLE_H + 20, rgb(185, 185, 185), 1);
        line(dc, fh.left + 36, TITLE_H + 20, fh.left + 40, TITLE_H + 16, rgb(185, 185, 185), 1);

        let fl = chrome.fmt_list;
        for dy in [12, 18, 24] {
            line(dc, fl.left + 6, TITLE_H + dy, fl.left + 8, TITLE_H + dy, ic, 2);
            line(dc, fl.left + 12, TITLE_H + dy, fl.left + 26, TITLE_H + dy, ic, 1);
        }
        line(dc, fl.left + 32, TITLE_H + 16, fl.left + 36, TITLE_H + 20, rgb(185, 185, 185), 1);
        line(dc, fl.left + 36, TITLE_H + 20, fl.left + 40, TITLE_H + 16, rgb(185, 185, 185), 1);

        draw_text(dc, "B", chrome.fmt_bold.left + 9, TITLE_H + 6, 16, 22, rgb(245, 245, 245), 15, true);
        draw_text_italic(dc, "I", chrome.fmt_italic.left + 6, TITLE_H + 6, 18, 22, rgb(240, 240, 240), 15);
        draw_text(dc, "S", chrome.fmt_strike.left + 10, TITLE_H + 6, 16, 22, rgb(240, 240, 240), 15, false);
        line(dc, chrome.fmt_strike.left + 7, TITLE_H + 18, chrome.fmt_strike.left + 23, TITLE_H + 18, ic, 1);

        let fk = chrome.fmt_link;
        box_rect(dc, fk.left + 6, TITLE_H + 13, 11, 8, ic);
        box_rect(dc, fk.left + 14, TITLE_H + 16, 11, 8, ic);

        let ft = chrome.fmt_table;
        for n in 0..4 {
            line(dc, ft.left + 8 + n * 5, TITLE_H + 11, ft.left + 8 + n * 5, TITLE_H + 26, ic, 1);
            line(dc, ft.left + 8, TITLE_H + 11 + n * 5, ft.left + 23, TITLE_H + 11 + n * 5, ic, 1);
        }
        line(dc, ft.left + 28, TITLE_H + 16, ft.left + 32, TITLE_H + 20, rgb(185, 185, 185), 1);
        line(dc, ft.left + 32, TITLE_H + 20, ft.left + 36, TITLE_H + 16, rgb(185, 185, 185), 1);

        let fc = chrome.fmt_clear;
        draw_text(dc, "A", fc.left + 6, TITLE_H + 8, 12, 18, ic, 13, false);
        draw_text(dc, "b", fc.left + 17, TITLE_H + 11, 12, 16, ic, 11, false);
        line(dc, fc.left + 5, TITLE_H + 26, fc.left + 27, TITLE_H + 8, ic, 1);

        if let Some(a) = APP.as_ref() {
            if a.show_status {
                let y = r.bottom - STATUS_H;
                fill(dc, 0, y, width, STATUS_H, rgb(36, 36, 36));
                line(dc, 0, y, width, y, rgb(55, 55, 55), 1);
                let (ln, col) = caret_fast(a.editor);
                let chars = GetWindowTextLengthW(a.editor).max(0);
                let doc = &a.tabs[a.active];
                let left_info = if !a.status.is_empty() { a.status.clone() } else { format!("Ln {ln}, Col {col}   |   {chars} characters") };
                draw_text(dc, &left_info, 16, y + 6, (width - 360).max(160), 18, rgb(197, 197, 197), 12, false);

                let right = width - 16;
                draw_text(dc, &doc.encoding, right - 104, y + 6, 104, 18, rgb(197, 197, 197), 12, false);
                line(dc, right - 114, y + 7, right - 114, y + 21, rgb(61, 61, 61), 1);
                draw_text(dc, &doc.line_ending, right - 226, y + 6, 104, 18, rgb(197, 197, 197), 12, false);
                line(dc, right - 236, y + 7, right - 236, y + 21, rgb(61, 61, 61), 1);
                draw_text(dc, &format!("{}%", a.zoom), right - 290, y + 6, 46, 18, rgb(197, 197, 197), 12, false);
                line(dc, right - 300, y + 7, right - 300, y + 21, rgb(61, 61, 61), 1);
                draw_text(dc, if a.is_richedit { "Formatted" } else { "Plain text" }, right - 372, y + 6, 66, 18, rgb(197, 197, 197), 12, false);
            }
            let top = TITLE_H + TOOL_H;
            let bottom = r.bottom - if a.show_status { STATUS_H } else { 0 };
            let total = SendMessageW(a.editor, EM_GETLINECOUNT, 0, 0).max(1) as i32;
            let visible = ((bottom - top) / 18).max(1);
            if total > visible {
                let track_h = (bottom - top).max(1);
                let thumb_h = (track_h * visible / total).clamp(24, track_h);
                let first = SendMessageW(a.editor, EM_GETFIRSTVISIBLELINE, 0, 0) as i32;
                let y = top + (track_h - thumb_h) * first / (total - visible).max(1);
                fill(dc, r.right - 6, y + 3, 4, (thumb_h - 6).max(8), rgb(96, 96, 96));
            }
        }
        SelectObject(dc, original_brush);
        EndPaint(hwnd, &ps);
    }

    unsafe fn caret_fast(editor: HWND) -> (i32, i32) {
        if editor.is_null() { return (1, 1); }
        let mut start: usize = 0; let mut end: usize = 0;
        SendMessageW(editor, EM_GETSEL, &mut start as *mut usize as usize, &mut end as *mut usize as isize);
        let line_idx = SendMessageW(editor, EM_LINEFROMCHAR, start, 0).max(0);
        let line_start = SendMessageW(editor, EM_LINEINDEX, line_idx as usize, 0).max(0) as usize;
        let col = start.saturating_sub(line_start) + 1;
        ((line_idx + 1) as i32, col as i32)
    }

    unsafe fn choose_file(hwnd: HWND, save: bool) -> Option<PathBuf> {
        let filter = wide("Text files (*.txt)\0*.txt\0Markdown (*.md)\0*.md\0All files (*.*)\0*.*\0\0");
        let mut path = vec![0u16; 32768];
        let mut title = wide("");
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = hwnd;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = path.as_mut_ptr();
        ofn.nMaxFile = path.len() as u32;
        ofn.lpstrFileTitle = title.as_mut_ptr();
        ofn.nMaxFileTitle = title.len() as u32;
        ofn.Flags = OFN_PATHMUSTEXIST | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
        let ok = if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) };
        if ok == 0 { None } else {
            let n = path.iter().position(|x| *x == 0).unwrap_or(path.len());
            Some(PathBuf::from(std::ffi::OsString::from_wide(&path[..n])))
        }
    }

    unsafe fn save_index(hwnd: HWND, index: usize, save_as: bool) -> bool {
        if let Some(a) = APP.as_ref() {
            if a.active == index && a.tabs[index].text_stale { flush_active_text(); }
        }
        let existing = APP.as_ref().and_then(|a| a.tabs.get(index)).and_then(|d| d.path.clone());
        let path = if save_as || existing.is_none() { choose_file(hwnd, true) } else { existing };
        let Some(path) = path else { return false; };
        let data = APP.as_ref().unwrap().tabs[index].text.clone();
        match fs::write(&path, data) {
            Ok(()) => {
                if let Some(a) = APP.as_mut() {
                    let doc = &mut a.tabs[index];
                    doc.title = derive_tab_title(&doc.text, Some(&path));
                    doc.path = Some(path);
                    doc.dirty = false;
                    a.status = "File saved".into();
                }
                invalidate_chrome(hwnd);
                invalidate_status(hwnd);
                true
            }
            Err(e) => {
                if let Some(a) = APP.as_mut() { a.status = format!("Could not save: {e}"); }
                invalidate_status(hwnd);
                false
            }
        }
    }
    unsafe fn save_active(hwnd: HWND, save_as: bool) {
        let active = APP.as_ref().unwrap().active;
        save_index(hwnd, active, save_as);
    }
    unsafe fn open_file(hwnd: HWND) {
        snapshot_active();
        if let Some(path) = choose_file(hwnd, false) {
            match fs::read(&path) {
                Ok(bytes) => {
                    let (value, enc, eol) = decode_file_bytes(&bytes);
                    let title = derive_tab_title(&value, Some(&path));
                    let index = {
                        let a = APP.as_mut().unwrap();
                        a.tabs.push(new_doc(title, value, Some(path), false, enc, eol));
                        a.status = "File opened".into();
                        a.tabs.len() - 1
                    };
                    show_tab(hwnd, index);
                }
                Err(e) => {
                    if let Some(a) = APP.as_mut() { a.status = format!("Could not open: {e}"); }
                    invalidate_status(hwnd);
                }
            }
        }
    }

    unsafe fn chrome_hit(hwnd: HWND, x: i32, y: i32) -> HitTarget {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let a = APP.as_ref().unwrap();
        ChromeLayout::new_with_anim(r.right, a.tabs.len(), a.scroll, a.closing_tab_anim).hit(x, y)
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_NCCREATE => { let res = DefWindowProcW(hwnd, msg, wp, lp); if res == 0 { 1 } else { res } }
            WM_GETMINMAXINFO => {
                let info = &mut *(lp as *mut MINMAXINFO);
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, rcMonitor: RECT::default(), rcWork: RECT::default(), dwFlags: 0 };
                if !monitor.is_null() && GetMonitorInfoW(monitor, &mut mi) != 0 {
                    info.ptMaxPosition = POINT { x: mi.rcWork.left - mi.rcMonitor.left, y: mi.rcWork.top - mi.rcMonitor.top };
                    info.ptMaxSize = POINT { x: mi.rcWork.right - mi.rcWork.left, y: mi.rcWork.bottom - mi.rcWork.top };
                }
                0
            }
            WM_CREATE => {
                if let Some(a) = APP.as_mut() { a.hwnd = hwnd; }
                let dark: i32 = 1; DwmSetWindowAttribute(hwnd, 20, &dark as *const _ as *const c_void, size_of::<i32>() as u32);
                let rounded: i32 = 2; DwmSetWindowAttribute(hwnd, 33, &rounded as *const _ as *const c_void, size_of::<i32>() as u32);
                let td: i32 = 0; DwmSetWindowAttribute(hwnd, 3, &td as *const _ as *const c_void, size_of::<i32>() as u32);
                SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
                layout(hwnd);
                0
            }
            WM_ACTIVATE => {
                if (wp & 0xFFFF) != 0 && matches!(APP.as_ref().map(|a| a.win_anim), Some(WinAnim::None)) {
                    SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_APP_INIT_EDITOR => {
                let inst = GetModuleHandleW(null());
                let rich_ok = !LoadLibraryW(wide("Msftedit.dll").as_ptr()).is_null();
                let mut is_richedit = false;
                let mut editor = null_mut();
                if rich_ok {
                    editor = CreateWindowExW(0, wide("RICHEDIT50W").as_ptr(), wide("").as_ptr(), WS_CHILD | ES_MULTILINE | ES_AUTOVSCROLL, 0, TITLE_H + TOOL_H, 800, 500, hwnd, EDIT_ID as HMENU, inst, null_mut());
                    is_richedit = !editor.is_null();
                }
                if editor.is_null() {
                    editor = CreateWindowExW(0, wide("EDIT").as_ptr(), wide("").as_ptr(), WS_CHILD | ES_MULTILINE | ES_AUTOVSCROLL, 0, TITLE_H + TOOL_H, 800, 500, hwnd, EDIT_ID as HMENU, inst, null_mut());
                }
                if editor.is_null() {
                    let e = GetLastError();
                    error_log(&format!("Editor creation failed ({e})"));
                    MessageBoxW(hwnd, wide(&format!("Editor control failed (Win32 error {e}).")).as_ptr(), wide("Startup error").as_ptr(), 0x10);
                    return 0;
                }
                if is_richedit {
                    SendMessageW(editor, EM_SETTEXTMODE, TM_RICHTEXT | TM_MULTILEVELUNDO, 0);
                    SendMessageW(editor, EM_SETUNDOLIMIT, 100, 0);
                    SendMessageW(editor, EM_EXLIMITTEXT, 0, MAX_TEXT_CHARS as isize);
                    SendMessageW(editor, EM_SETEVENTMASK, 0, ENM_CHANGE);
                    apply_default_rich_style(editor, 100);
                } else {
                    SendMessageW(editor, EM_SETLIMITTEXT, MAX_TEXT_CHARS, 0);
                    let font = CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Consolas").as_ptr());
                    SendMessageW(editor, WM_SETFONT, font as usize, 1);
                    if let Some(a) = APP.as_mut() { a.edit_font = font; }
                }
                ShowWindow(editor, SW_SHOW);
                if let Some(a) = APP.as_mut() {
                    a.editor = editor;
                    a.is_richedit = is_richedit;
                    a.edit_brush = CreateSolidBrush(COLOR_EDIT_BG);
                }
                let old = SetWindowLongPtrW(editor, GWLP_WNDPROC, editor_proc as *const () as isize);
                if let Some(a) = APP.as_mut() { a.old_edit_proc = old; }
                layout(hwnd);
                SetFocus(editor);
                InvalidateRect(hwnd, null(), 0);
                let target = APP.as_ref().map(|a| a.restore_rect).unwrap_or(RECT { left: 100, top: 100, right: 1380, bottom: 860 });
                let start = scaled_center_rect(target, 0.88);
                SetWindowPos(hwnd, null_mut(), start.left, start.top, start.right - start.left, start.bottom - start.top, SWP_NOZORDER | SWP_NOACTIVATE);
                if let Some(a) = APP.as_mut() { a.win_anim = WinAnim::Appearing { step: 0, target }; }
                start_anim_timer(hwnd);
                0
            }
            WM_TIMER => {
                if wp == TIMER_ANIM {
                    let mut finished_tab: Option<usize> = None;
                    if let Some(a) = APP.as_mut() {
                        if let Some((idx, w)) = a.closing_tab_anim {
                            let next_w = (w - 22).max(0);
                            if next_w == 0 { a.closing_tab_anim = None; finished_tab = Some(idx); }
                            else { a.closing_tab_anim = Some((idx, next_w)); }
                            invalidate_chrome(hwnd);
                        }
                    }
                    if let Some(idx) = finished_tab { finish_close_tab(hwnd, idx); }
                    let mut do_destroy = false;
                    let mut do_minimize: Option<RECT> = None;
                    if let Some(a) = APP.as_mut() {
                        const STEPS: u8 = 7;
                        match a.win_anim {
                            WinAnim::Appearing { step, target } => {
                                let ns = step + 1;
                                let t = (ns as f32 / STEPS as f32).min(1.0);
                                let cur = lerp_rect(scaled_center_rect(target, 0.88), target, t);
                                SetWindowPos(hwnd, null_mut(), cur.left, cur.top, (cur.right - cur.left).max(1), (cur.bottom - cur.top).max(1), SWP_NOZORDER | SWP_NOACTIVATE);
                                SetLayeredWindowAttributes(hwnd, 0, (t * 255.0).clamp(0.0, 255.0) as u8, LWA_ALPHA);
                                a.win_anim = if ns >= STEPS { WinAnim::None } else { WinAnim::Appearing { step: ns, target } };
                            }
                            WinAnim::Closing { step, start } => {
                                let ns = step + 1;
                                let t = (ns as f32 / STEPS as f32).min(1.0);
                                let cur = lerp_rect(start, scaled_center_rect(start, 0.86), t);
                                SetWindowPos(hwnd, null_mut(), cur.left, cur.top, (cur.right - cur.left).max(1), (cur.bottom - cur.top).max(1), SWP_NOZORDER | SWP_NOACTIVATE);
                                SetLayeredWindowAttributes(hwnd, 0, ((1.0 - t) * 255.0).clamp(0.0, 255.0) as u8, LWA_ALPHA);
                                if ns >= STEPS { a.win_anim = WinAnim::None; do_destroy = true; }
                                else { a.win_anim = WinAnim::Closing { step: ns, start }; }
                            }
                            WinAnim::Minimizing { step, start } => {
                                let ns = step + 1;
                                let t = (ns as f32 / STEPS as f32).min(1.0);
                                let end = RECT { left: (start.left + start.right) / 2 - 80, top: start.bottom - 20, right: (start.left + start.right) / 2 + 80, bottom: start.bottom };
                                let cur = lerp_rect(start, end, t);
                                SetWindowPos(hwnd, null_mut(), cur.left, cur.top, (cur.right - cur.left).max(1), (cur.bottom - cur.top).max(1), SWP_NOZORDER | SWP_NOACTIVATE);
                                SetLayeredWindowAttributes(hwnd, 0, ((1.0 - t) * 255.0).clamp(0.0, 255.0) as u8, LWA_ALPHA);
                                if ns >= STEPS { a.win_anim = WinAnim::None; do_minimize = Some(start); }
                                else { a.win_anim = WinAnim::Minimizing { step: ns, start }; }
                            }
                            WinAnim::MaximizeToggle { step, to_max, start, end } => {
                                let ns = step + 1;
                                let t = (ns as f32 / STEPS as f32).min(1.0);
                                let cur = lerp_rect(start, end, t);
                                SetWindowPos(hwnd, null_mut(), cur.left, cur.top, (cur.right - cur.left).max(1), (cur.bottom - cur.top).max(1), SWP_NOZORDER | SWP_NOACTIVATE);
                                if ns >= STEPS { a.win_anim = WinAnim::None; if to_max { ShowWindow(hwnd, SW_MAXIMIZE); } }
                                else { a.win_anim = WinAnim::MaximizeToggle { step: ns, to_max, start, end }; }
                            }
                            WinAnim::None => {}
                        }
                    }
                    if let Some(orig) = do_minimize {
                        ShowWindow(hwnd, SW_MINIMIZE);
                        SetWindowPos(hwnd, null_mut(), orig.left, orig.top, (orig.right - orig.left).max(1), (orig.bottom - orig.top).max(1), SWP_NOZORDER | SWP_NOACTIVATE);
                        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                    }
                    if do_destroy { DestroyWindow(hwnd); }
                    stop_anim_timer_if_idle(hwnd);
                }
                0
            }
            WM_SETCURSOR => {
                let hit = (lp & 0xFFFF) as i16 as LRESULT;
                if hit == HTCLIENT {
                    if let Some(a) = APP.as_mut() { a.cursor_armed = false; }
                    SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
                    1
                } else {
                    if let Some(a) = APP.as_mut() { a.cursor_armed = false; }
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            WM_SIZE => { layout(hwnd); InvalidateRect(hwnd, null(), 0); 0 }
            WM_PAINT => { paint(hwnd); 0 }
            WM_CTLCOLOREDIT => {
                SetTextColor(wp as HDC, COLOR_TEXT);
                SetBkColor(wp as HDC, COLOR_EDIT_BG);
                APP.as_ref().map(|a| a.edit_brush).unwrap_or(null_mut()) as LRESULT
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let mut p = POINT::default();
                GetCursorPos(&mut p);
                ScreenToClient(hwnd, &mut p);
                let delta = ((wp >> 16) as u16) as i16 as i32;
                let shift = (wp & 4) != 0;
                let ctrl = (wp & 8) != 0;
                if ctrl && msg == WM_MOUSEWHEEL {
                    let (n, _) = accumulate_wheel(0, delta);
                    if n != 0 { set_zoom(hwnd, APP.as_ref().map(|a| a.zoom).unwrap_or(100) + n * 10); }
                    0
                } else if p.y < TITLE_H || (msg == WM_MOUSEHWHEEL && p.y < TITLE_H + TOOL_H) {
                    handle_tab_wheel(hwnd, msg, delta);
                    0
                } else if !ctrl && msg == WM_MOUSEWHEEL && !shift {
                    let (n, rem) = accumulate_wheel(APP.as_ref().unwrap().wheel_remainder, delta);
                    APP.as_mut().unwrap().wheel_remainder = rem;
                    if n != 0 { SendMessageW(a_editor(), EM_LINESCROLL, 0, (-n * 3) as isize); invalidate_status(hwnd); }
                    0
                } else { 0 }
            }
            WM_COMMAND => {
                let id = (wp & 0xffff) as u32;
                let code = ((wp >> 16) & 0xffff) as usize;
                if id as usize == EDIT_ID && code == EN_CHANGE { mark_active_dirty_fast(hwnd); return 0; }
                if let Some(action) = resolve_file_action(id) {
                    match action {
                        FileAction::NewTab => create_tab(hwnd),
                        FileAction::CloseTab => begin_close_tab(hwnd, APP.as_ref().unwrap().active),
                        FileAction::CloseWindow | FileAction::Exit => request_exit(hwnd),
                    }
                    return 0;
                }
                let ed = a_editor();
                let zoom = APP.as_ref().map(|a| a.zoom).unwrap_or(100);
                match id {
                    1004 => open_file(hwnd),
                    1006 => save_active(hwnd, false),
                    1007 => save_active(hwnd, true),
                    1101 => { SendMessageW(ed, EM_UNDO, 0, 0); }
                    1115 => { SendMessageW(ed, EM_REDO, 0, 0); }
                    1102 => { SendMessageW(ed, WM_CUT, 0, 0); }
                    1103 => { SendMessageW(ed, WM_COPY, 0, 0); }
                    1104 => { SendMessageW(ed, WM_PASTE, 0, 0); }
                    1105 => { SendMessageW(ed, WM_CLEAR, 0, 0); }
                    1113 => { SendMessageW(ed, EM_SETSEL, 0, -1); }
                    1114 => { insert_time_date(ed); }
                    1202 => { let a = APP.as_mut().unwrap(); a.show_status = !a.show_status; layout(hwnd); InvalidateRect(hwnd, null(), 0); }
                    1203 => { let a = APP.as_mut().unwrap(); a.word_wrap = !a.word_wrap; layout(hwnd); invalidate_status(hwnd); }
                    1205 => set_zoom(hwnd, zoom + 10),
                    1206 => set_zoom(hwnd, zoom - 10),
                    1207 => set_zoom(hwnd, 100),
                    1301 => toggle_cf_effect(ed, CFM_BOLD, CFE_BOLD),
                    1302 => toggle_cf_effect(ed, CFM_ITALIC, CFE_ITALIC),
                    1303 => toggle_cf_effect(ed, CFM_STRIKEOUT, CFE_STRIKEOUT),
                    1304 => show_link_dialog(hwnd),
                    1310 => apply_clear_selection_formatting(ed, zoom),
                    1320 => apply_heading_style(ed, 400, true),
                    1321 => apply_heading_style(ed, 320, true),
                    1322 => apply_heading_style(ed, 260, true),
                    1323 => apply_heading_style(ed, 240, true),
                    1324 => apply_heading_style(ed, (BASE_TWIPS * zoom) / 100, false),
                    1330 => replace_selection_with(ed, "• "),
                    1331 => replace_selection_with(ed, "1. "),
                    1332 => replace_selection_with(ed, "☐ "),
                    1340 => insert_rtf_table(ed, 2, 2),
                    1341 => insert_rtf_table(ed, 3, 3),
                    1342 => insert_rtf_table(ed, 4, 4),
                    _ => {
                        if let Some(a) = APP.as_mut() { a.status = "Coming in next stage".into(); }
                        invalidate_status(hwnd);
                    }
                }
                0
            }
            WM_MBUTTONDOWN => {
                let x = (lp as u16 as i16) as i32; let y = ((lp >> 16) as u16 as i16) as i32;
                if let HitTarget::Tab(i) | HitTarget::TabClose(i) = chrome_hit(hwnd, x, y) { APP.as_mut().unwrap().middle_pressed_tab = Some(i); }
                0
            }
            WM_MBUTTONUP => {
                let x = (lp as u16 as i16) as i32; let y = ((lp >> 16) as u16 as i16) as i32;
                let target = chrome_hit(hwnd, x, y);
                let pressed = APP.as_mut().unwrap().middle_pressed_tab.take();
                if let (Some(i), HitTarget::Tab(j) | HitTarget::TabClose(j)) = (pressed, target) {
                    if i == j { begin_close_tab(hwnd, i); }
                }
                0
            }
            WM_LBUTTONDOWN => {
                close_menu_popup();
                let x = (lp as u16 as i16) as i32; let y = ((lp >> 16) as u16 as i16) as i32;
                let target = chrome_hit(hwnd, x, y);
                match target {
                    HitTarget::CaptionDrag | HitTarget::Client => {}
                    _ => { APP.as_mut().unwrap().pressed = Some(target); SetCapture(hwnd); }
                }
                0
            }
            WM_CAPTURECHANGED => {
                if let Some(a) = APP.as_mut() { a.pressed = None; a.middle_pressed_tab = None; }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_LBUTTONUP => {
                let x = (lp as u16 as i16) as i32; let y = ((lp >> 16) as u16 as i16) as i32;
                let released = chrome_hit(hwnd, x, y);
                let pressed = APP.as_mut().unwrap().pressed.take();
                ReleaseCapture();
                if let Some(action) = release_press(pressed, released, false) {
                    let mut r = RECT::default();
                    GetClientRect(hwnd, &mut r);
                    let chrome = {
                        let a = APP.as_ref().unwrap();
                        ChromeLayout::new_with_anim(r.right, a.tabs.len(), a.scroll, a.closing_tab_anim)
                    };
                    let ed = a_editor();
                    let zoom = APP.as_ref().map(|a| a.zoom).unwrap_or(100);
                    match action {
                        HitTarget::Minimize => {
                            let mut wr = RECT::default(); GetWindowRect(hwnd, &mut wr);
                            if let Some(a) = APP.as_mut() { a.win_anim = WinAnim::Minimizing { step: 0, start: wr }; }
                            start_anim_timer(hwnd);
                        }
                        HitTarget::Maximize => {
                            let mut wr = RECT::default(); GetWindowRect(hwnd, &mut wr);
                            let to_max = IsZoomed(hwnd) == 0;
                            if to_max {
                                if let Some(a) = APP.as_mut() { a.restore_rect = wr; }
                                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                                let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, rcMonitor: RECT::default(), rcWork: RECT::default(), dwFlags: 0 };
                                let end = if !monitor.is_null() && GetMonitorInfoW(monitor, &mut mi) != 0 { mi.rcWork } else { wr };
                                if let Some(a) = APP.as_mut() { a.win_anim = WinAnim::MaximizeToggle { step: 0, to_max: true, start: wr, end }; }
                            } else {
                                ShowWindow(hwnd, SW_RESTORE);
                                let end = APP.as_ref().map(|a| a.restore_rect).unwrap_or(wr);
                                if let Some(a) = APP.as_mut() { a.win_anim = WinAnim::MaximizeToggle { step: 0, to_max: false, start: wr, end }; }
                            }
                            start_anim_timer(hwnd);
                        }
                        HitTarget::CloseWindow => request_exit(hwnd),
                        HitTarget::NewTab => create_tab(hwnd),
                        HitTarget::ScrollLeft => scroll_tabs_by(hwnd, -1),
                        HitTarget::ScrollRight => scroll_tabs_by(hwnd, 1),
                        HitTarget::TabClose(i) => begin_close_tab(hwnd, i),
                        HitTarget::Tab(i) => activate_tab(hwnd, i),
                        HitTarget::FmtHeading => show_dark_menu(hwnd, chrome.fmt_heading.left, heading_menu_entries()),
                        HitTarget::FmtList => show_dark_menu(hwnd, chrome.fmt_list.left, list_menu_entries()),
                        HitTarget::FmtBold => toggle_cf_effect(ed, CFM_BOLD, CFE_BOLD),
                        HitTarget::FmtItalic => toggle_cf_effect(ed, CFM_ITALIC, CFE_ITALIC),
                        HitTarget::FmtStrike => toggle_cf_effect(ed, CFM_STRIKEOUT, CFE_STRIKEOUT),
                        HitTarget::FmtLink => show_link_dialog(hwnd),
                        HitTarget::FmtTable => show_dark_menu(hwnd, chrome.fmt_table.left, table_menu_entries()),
                        HitTarget::FmtClear => apply_clear_selection_formatting(ed, zoom),
                        HitTarget::Menu => {
                            if x < 48 { show_dark_menu(hwnd, 4, file_menu_entries()); }
                            else if x < 92 { show_dark_menu(hwnd, 48, edit_menu_entries()); }
                            else if x < 145 { show_dark_menu(hwnd, 92, view_menu_entries()); }
                        }
                        _ => {}
                    }
                }
                0
            }
            WM_KEYDOWN => { if handle_shortcut(hwnd, wp as u32, lp) { return 0; } DefWindowProcW(hwnd, msg, wp, lp) }
            WM_NCHITTEST => {
                let sx = (lp & 0xFFFF) as i16 as i32; let sy = ((lp >> 16) & 0xFFFF) as i16 as i32;
                let mut p = POINT { x: sx, y: sy }; ScreenToClient(hwnd, &mut p);
                let target = chrome_hit(hwnd, p.x, p.y);
                if !matches!(target, HitTarget::CaptionDrag | HitTarget::Client) { return HTCLIENT; }
                let mut r = RECT::default(); GetClientRect(hwnd, &mut r);
                let e = 6;
                if IsZoomed(hwnd) == 0 {
                    if p.x < e && p.y < e { return HTTOPLEFT; }
                    if p.x >= r.right - e && p.y < e { return HTTOPRIGHT; }
                    if p.x < e && p.y >= r.bottom - e { return HTBOTTOMLEFT; }
                    if p.x >= r.right - e && p.y >= r.bottom - e { return HTBOTTOMRIGHT; }
                    if p.y < e { return HTTOP; }
                    if p.y >= r.bottom - e { return HTBOTTOM; }
                    if p.x < e { return HTLEFT; }
                    if p.x >= r.right - e { return HTRIGHT; }
                }
                if target == HitTarget::CaptionDrag { HTCAPTION } else { HTCLIENT }
            }
            WM_SYSCOMMAND => { if wp & 0xFFF0 == SC_CLOSE { request_exit(hwnd); 0 } else { DefWindowProcW(hwnd, msg, wp, lp) } }
            WM_SYSKEYDOWN => { if wp as u32 == VK_F4 { request_exit(hwnd); 0 } else { DefWindowProcW(hwnd, msg, wp, lp) } }
            WM_CLOSE => {
                close_menu_popup();
                close_link_dialog();
                if matches!(APP.as_ref().map(|a| a.win_anim), Some(WinAnim::Closing { .. })) { return 0; }
                snapshot_active();
                let dirty_indices: Vec<usize> = APP.as_ref().map(|a| a.tabs.iter().enumerate().filter(|(_, d)| d.dirty).map(|(i, _)| i).collect()).unwrap_or_default();
                for i in dirty_indices {
                    let title = APP.as_ref().unwrap().tabs[i].title.clone();
                    let answer = MessageBoxW(hwnd, wide(&format!("Do you want to save changes to \"{title}\"?")).as_ptr(), wide("Exit Custom Notepad").as_ptr(), MB_YESNOCANCEL | MB_ICONQUESTION);
                    if answer == IDYES { if !save_index(hwnd, i, false) { return 0; } }
                    else if answer != IDNO { return 0; }
                }
                let mut wr = RECT::default(); GetWindowRect(hwnd, &mut wr);
                if let Some(a) = APP.as_mut() { a.win_anim = WinAnim::Closing { step: 0, start: wr }; }
                start_anim_timer(hwnd);
                0
            }
            WM_DESTROY => {
                close_menu_popup();
                close_link_dialog();
                if let Some(mut a) = APP.take() {
                    if a.anim_timer_active { KillTimer(hwnd, TIMER_ANIM); }
                    if !a.editor.is_null() && a.old_edit_proc != 0 { SetWindowLongPtrW(a.editor, GWLP_WNDPROC, a.old_edit_proc); }
                    if !a.edit_font.is_null() { DeleteObject(a.edit_font); }
                    if !a.edit_brush.is_null() { DeleteObject(a.edit_brush); }
                    a.tabs.clear(); a.tabs.shrink_to_fit();
                    a.status.clear(); a.status.shrink_to_fit();
                }
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    unsafe fn handle_shortcut(hwnd: HWND, key: u32, lp: LPARAM) -> bool {
        if key as i32 == VK_ESCAPE {
            close_menu_popup();
            close_link_dialog();
            if let Some(a) = APP.as_mut() { a.pressed = None; }
            ReleaseCapture();
            return true;
        }
        let ctrl = ((GetKeyState(0x11) as u16) & 0x8000) != 0;
        let shift = ((GetKeyState(0x10) as u16) & 0x8000) != 0;
        let repeat = (lp & 0x4000_0000) != 0;
        if key == VK_F5 && !repeat { insert_time_date(a_editor()); return true; }
        if !ctrl { return false; }
        let ed = a_editor();
        match key {
            VK_TAB => { cycle_tab(hwnd, !shift); true }
            0x41 => { SendMessageW(ed, EM_SETSEL, 0, -1); true } // Ctrl+A
            0x42 if !repeat => { toggle_cf_effect(ed, CFM_BOLD, CFE_BOLD); true } // Ctrl+B
            0x43 => { SendMessageW(ed, WM_COPY, 0, 0); true } // Ctrl+C
            0x49 if !repeat => { toggle_cf_effect(ed, CFM_ITALIC, CFE_ITALIC); true } // Ctrl+I
            0x4E if !repeat => { PostMessageW(hwnd, WM_COMMAND, 1001, 0); true } // Ctrl+N
            0x4F if !repeat => { PostMessageW(hwnd, WM_COMMAND, 1004, 0); true } // Ctrl+O
            0x53 if shift && !repeat => { PostMessageW(hwnd, WM_COMMAND, 1007, 0); true } // Ctrl+Shift+S
            0x53 if !repeat => { PostMessageW(hwnd, WM_COMMAND, 1006, 0); true } // Ctrl+S
            0x56 => { SendMessageW(ed, WM_PASTE, 0, 0); true } // Ctrl+V
            0x57 if shift && !repeat => { request_exit(hwnd); true } // Ctrl+Shift+W
            0x57 if !repeat => { PostMessageW(hwnd, WM_COMMAND, 1011, 0); true } // Ctrl+W
            0x58 if shift && !repeat => { toggle_cf_effect(ed, CFM_STRIKEOUT, CFE_STRIKEOUT); true } // Ctrl+Shift+X
            0x58 => { SendMessageW(ed, WM_CUT, 0, 0); true } // Ctrl+X
            0x59 => { SendMessageW(ed, EM_REDO, 0, 0); true } // Ctrl+Y
            0x5A => { SendMessageW(ed, EM_UNDO, 0, 0); true } // Ctrl+Z
            VK_OEM_PLUS | VK_ADD if !repeat => { PostMessageW(hwnd, WM_COMMAND, 1205, 0); true }
            VK_OEM_MINUS | VK_SUBTRACT if !repeat => { PostMessageW(hwnd, WM_COMMAND, 1206, 0); true }
            VK_0 | VK_NUMPAD0 if !repeat => { PostMessageW(hwnd, WM_COMMAND, 1207, 0); true }
            _ => false,
        }
    }

    unsafe extern "system" fn editor_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let (parent, old) = APP.as_ref().map(|a| (a.hwnd, a.old_edit_proc)).unwrap_or((null_mut(), 0));
        let (r, _total, visible, max_scroll, track, thumb, thumb_top) = if matches!(msg, WM_LBUTTONDOWN | WM_MOUSEMOVE) {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let total = SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0).max(1) as i32;
            let visible = ((r.bottom - r.top) / 18).max(1);
            let max_scroll = (total - visible).max(0);
            let track = (r.bottom - r.top).max(1);
            let thumb = ((track * visible / total).max(24)).min(track);
            let first = SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0) as i32;
            let thumb_top = if max_scroll == 0 { 0 } else { first * (track - thumb) / max_scroll };
            (r, total, visible, max_scroll, track, thumb, thumb_top)
        } else {
            (RECT::default(), 1, 1, 0, 1, 1, 0)
        };
        match msg {
            WM_SETCURSOR => {
                let armed = APP.as_ref().map(|a| a.cursor_armed).unwrap_or(false);
                SetCursor(LoadCursorW(null_mut(), if armed { IDC_IBEAM } else { IDC_ARROW }));
                1
            }
            WM_MOUSELEAVE => {
                if let Some(a) = APP.as_mut() { a.cursor_armed = false; a.tracking_leave = false; }
                SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
                0
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let delta = ((wp >> 16) as u16) as i16 as i32;
                let ctrl = (wp & 0x0008) != 0;
                let mut cursor = POINT::default();
                GetCursorPos(&mut cursor);
                ScreenToClient(parent, &mut cursor);
                if ctrl && msg == WM_MOUSEWHEEL {
                    let (n, _) = accumulate_wheel(0, delta);
                    if n != 0 { set_zoom(parent, APP.as_ref().map(|a| a.zoom).unwrap_or(100) + n * 10); }
                    0
                } else if cursor.y < TITLE_H || (msg == WM_MOUSEHWHEEL && cursor.y < TITLE_H + TOOL_H) {
                    handle_tab_wheel(parent, msg, delta);
                    0
                } else {
                    let a = APP.as_mut().unwrap();
                    let (n, rem) = accumulate_wheel(a.wheel_remainder, delta);
                    a.wheel_remainder = rem;
                    if n != 0 { SendMessageW(hwnd, EM_LINESCROLL, 0, (-n * 3) as isize); invalidate_status(parent); }
                    0
                }
            }
            WM_LBUTTONDOWN => {
                close_menu_popup();
                let x = (lp as u16 as i16) as i32; let y = ((lp >> 16) as u16 as i16) as i32;
                if x >= r.right - 15 && max_scroll > 0 {
                    let a = APP.as_mut().unwrap();
                    a.cursor_armed = false;
                    SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
                    if y >= thumb_top && y <= thumb_top + thumb { a.dragging_scroll = true; a.drag_offset = y - thumb_top; SetCapture(hwnd); }
                    else { let page = (visible - 1).max(1); SendMessageW(hwnd, EM_LINESCROLL, 0, if y < thumb_top { -(page as isize) } else { page as isize }); invalidate_status(parent); }
                    0
                } else {
                    if let Some(a) = APP.as_mut() { a.cursor_armed = true; }
                    SetCursor(LoadCursorW(null_mut(), IDC_IBEAM));
                    CallWindowProcW(old, hwnd, msg, wp, lp)
                }
            }
            WM_MOUSEMOVE => {
                if let Some(a) = APP.as_mut() {
                    if !a.tracking_leave {
                        let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        TrackMouseEvent(&mut tme);
                        a.tracking_leave = true;
                    }
                }
                if APP.as_ref().map(|a| a.dragging_scroll).unwrap_or(false) {
                    let y = ((lp >> 16) as u16 as i16) as i32;
                    let offset = APP.as_ref().unwrap().drag_offset;
                    let top = (y - offset).clamp(0, (track - thumb).max(0));
                    let target = if track == thumb { 0 } else { top * max_scroll / (track - thumb) };
                    let now = SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0) as i32;
                    SendMessageW(hwnd, EM_LINESCROLL, 0, (target - now) as isize);
                    invalidate_status(parent);
                    0
                } else { CallWindowProcW(old, hwnd, msg, wp, lp) }
            }
            WM_LBUTTONUP => {
                if APP.as_ref().map(|a| a.dragging_scroll).unwrap_or(false) {
                    APP.as_mut().unwrap().dragging_scroll = false;
                    ReleaseCapture();
                    invalidate_status(parent);
                    0
                } else {
                    let res = CallWindowProcW(old, hwnd, msg, wp, lp);
                    invalidate_status(parent);
                    res
                }
            }
            WM_CAPTURECHANGED => {
                if let Some(a) = APP.as_mut() { a.dragging_scroll = false; }
                CallWindowProcW(old, hwnd, msg, wp, lp)
            }
            WM_SYSKEYDOWN => { if wp as u32 == VK_F4 { request_exit(parent); 0 } else { CallWindowProcW(old, hwnd, msg, wp, lp) } }
            WM_KEYDOWN => {
                let key = wp as u32;
                let ctrl = ((GetKeyState(0x11) as u16) & 0x8000) != 0;
                // Up on top row -> go to start (0); Down on last row -> go to end of text
                if !ctrl && key == VK_UP {
                    let mut s: usize = 0; let mut e: usize = 0;
                    SendMessageW(hwnd, EM_GETSEL, &mut s as *mut usize as usize, &mut e as *mut usize as isize);
                    if SendMessageW(hwnd, EM_LINEFROMCHAR, s, 0) == 0 {
                        SendMessageW(hwnd, EM_SETSEL, 0, 0);
                        invalidate_status(parent);
                        return 0;
                    }
                } else if !ctrl && key == VK_DOWN {
                    let mut s: usize = 0; let mut e: usize = 0;
                    SendMessageW(hwnd, EM_GETSEL, &mut s as *mut usize as usize, &mut e as *mut usize as isize);
                    let cur_line = SendMessageW(hwnd, EM_LINEFROMCHAR, e, 0);
                    let last_line = SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0).max(1) - 1;
                    if cur_line >= last_line {
                        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
                        SendMessageW(hwnd, EM_SETSEL, len, len as isize);
                        invalidate_status(parent);
                        return 0;
                    }
                } else if !ctrl && key == VK_TAB && handle_auto_list_tab(hwnd) {
                    return 0;
                } else if !ctrl && key == VK_RETURN && handle_list_enter_key(hwnd) {
                    return 0;
                }
                if handle_shortcut(parent, key, lp) { return 0; }
                if let Some(a) = APP.as_mut() { a.cursor_armed = true; }
                let result = CallWindowProcW(old, hwnd, msg, wp, lp);
                invalidate_status(parent);
                result
            }
            _ => CallWindowProcW(old, hwnd, msg, wp, lp),
        }
    }

    unsafe fn a_editor() -> HWND { APP.as_ref().map(|a| a.editor).unwrap_or(null_mut()) }

    pub fn run() {
        unsafe {
            SetProcessDpiAwarenessContext((-4isize) as *mut c_void);
            let inst = GetModuleHandleW(null());
            let class = wide("CustomNotepadNativeWindow");
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: inst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
            };
            if RegisterClassW(&wc) == 0 {
                let e = GetLastError();
                MessageBoxW(null_mut(), wide(&format!("Could not register window (Win32 error {e}).")).as_ptr(), wide("Startup error").as_ptr(), 0x10);
                return;
            }
            let init_rect = RECT { left: 100, top: 100, right: 1380, bottom: 860 };
            let tabs = vec![new_doc("Untitled".into(), String::new(), None, false, "UTF-8", "Windows (CRLF)")];
            APP = Some(App {
                hwnd: null_mut(),
                editor: null_mut(),
                is_richedit: false,
                edit_font: null_mut(),
                edit_brush: null_mut(),
                old_edit_proc: 0,
                dragging_scroll: false,
                drag_offset: 0,
                wheel_remainder: 0,
                tab_wheel_remainder: 0,
                tabs,
                active: 0,
                status: String::new(),
                show_status: true,
                word_wrap: true,
                zoom: 100,
                scroll: 0,
                loading: false,
                pressed: None,
                middle_pressed_tab: None,
                cursor_armed: false,
                tracking_leave: false,
                win_anim: WinAnim::None,
                restore_rect: init_rect,
                closing_tab_anim: None,
                anim_timer_active: false,
            });
            SetLastError(0);
            let mut hwnd = CreateWindowExW(
                WS_EX_LAYERED,
                class.as_ptr(),
                wide("Custom Notepad").as_ptr(),
                WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_VISIBLE,
                init_rect.left, init_rect.top, init_rect.right - init_rect.left, init_rect.bottom - init_rect.top,
                null_mut(), null_mut(), inst, null_mut(),
            );
            if hwnd.is_null() {
                hwnd = CreateWindowExW(
                    WS_EX_LAYERED,
                    class.as_ptr(),
                    wide("Custom Notepad").as_ptr(),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    init_rect.left, init_rect.top, init_rect.right - init_rect.left, init_rect.bottom - init_rect.top,
                    null_mut(), null_mut(), inst, null_mut(),
                );
                if hwnd.is_null() { return; }
            }
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            PostMessageW(hwnd, WM_APP_INIT_EDITOR, 0, 0);
            let mut msg = MSG { hwnd: null_mut(), message: 0, wParam: 0, lParam: 0, time: 0, pt: POINT::default(), lPrivate: 0 };
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            close_menu_popup();
            close_link_dialog();
            APP = None;
        }
    }
}

#[cfg(windows)]
fn main() { win32::run(); }
