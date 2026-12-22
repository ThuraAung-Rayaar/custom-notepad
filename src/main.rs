#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case, dead_code, static_mut_refs)]

use std::{ffi::c_void, fs, mem::size_of, path::PathBuf, ptr::{null, null_mut}};
#[cfg(windows)]
use std::{ffi::OsStr, os::windows::ffi::OsStrExt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalPos { pub line: usize, pub col: usize, pub char_count: usize }

/// `text` must be the same UTF-16 representation returned by the edit control.
/// CRLF occupies two UTF-16 units and contributes two characters to char_count,
/// but is treated as one logical line break. Offsets inside a surrogate pair snap backward.
pub fn accumulate_wheel(remainder: i32, delta: i32) -> (i32, i32) {
    let base = if remainder.signum() != 0 && delta.signum() != 0 && remainder.signum() != delta.signum() { 0 } else { remainder };
    let total = base.saturating_add(delta);
    (total / 120, total % 120)
}
pub fn clamp_scroll(position: i32, max_scroll: i32) -> i32 { position.clamp(0, max_scroll.max(0)) }
pub fn close_tab_indices(len: usize, active: usize, closing: usize) -> (usize, usize) {
    if len <= 1 { return (1, 0); }
    let new_len = len - 1;
    let next_active = if closing < active { active - 1 } else if closing == active { active.min(new_len - 1) } else { active.min(new_len - 1) };
    (new_len, next_active)
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct UiRect { pub left:i32,pub top:i32,pub right:i32,pub bottom:i32 }
impl UiRect { pub fn contains(self,x:i32,y:i32)->bool{x>=self.left&&x<self.right&&y>=self.top&&y<self.bottom} }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum HitTarget { Minimize,Maximize,CloseWindow,NewTab,ScrollLeft,ScrollRight,TabClose(usize),Tab(usize),Menu,CaptionDrag,Client }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ChromeLayout { pub minimize:UiRect,pub maximize:UiRect,pub close_window:UiRect,pub new_tab:UiRect,pub scroll_left:UiRect,pub scroll_right:UiRect,pub tabs:Vec<(usize,UiRect,UiRect)> }
impl ChromeLayout {
 pub fn new(width:i32,tab_count:usize,scroll:usize)->Self{let c=width-138;let end=c-52;let start=65;let visible=((end-start)/78).max(1) as usize;let tabs=(scroll..tab_count.min(scroll+visible)).map(|i|{let x=start+(i-scroll) as i32*78;(i,UiRect{left:x,top:0,right:x+78,bottom:38},UiRect{left:x+56,top:8,right:x+78,bottom:30})}).collect();Self{minimize:UiRect{left:width-138,top:0,right:width-92,bottom:38},maximize:UiRect{left:width-92,top:0,right:width-46,bottom:38},close_window:UiRect{left:width-46,top:0,right:width,bottom:38},new_tab:UiRect{left:end+24,top:0,right:end+48,bottom:38},scroll_left:UiRect{left:43,top:0,right:65,bottom:38},scroll_right:UiRect{left:end,top:0,right:end+24,bottom:38},tabs}}
 pub fn hit(&self,x:i32,y:i32)->HitTarget{if self.minimize.contains(x,y){return HitTarget::Minimize}if self.maximize.contains(x,y){return HitTarget::Maximize}if self.close_window.contains(x,y){return HitTarget::CloseWindow}if self.new_tab.contains(x,y){return HitTarget::NewTab}if self.scroll_left.contains(x,y){return HitTarget::ScrollLeft}if self.scroll_right.contains(x,y){return HitTarget::ScrollRight}for (i,tab,close) in self.tabs.iter(){if close.contains(x,y){return HitTarget::TabClose(*i)}if tab.contains(x,y){return HitTarget::Tab(*i)}}if y<38{HitTarget::CaptionDrag}else if y<78{HitTarget::Menu}else{HitTarget::Client}}
}
pub fn release_press(pressed:Option<HitTarget>,released:HitTarget,capture_lost:bool)->Option<HitTarget>{if capture_lost{None}else{pressed.filter(|p|*p==released)}}
#[derive(Debug,Clone,Copy,PartialEq,Eq)] pub enum FileAction{NewTab,CloseTab,CloseWindow,Exit}
pub fn resolve_file_action(id:u32)->Option<FileAction>{match id{1001=>Some(FileAction::NewTab),1011=>Some(FileAction::CloseTab),1012=>Some(FileAction::CloseWindow),1013=>Some(FileAction::Exit),_=>None}}
pub fn clamp_tab_scroll(scroll: i32, tab_count: usize, visible_tabs: usize, tab_width: i32) -> i32 {
    scroll.clamp(0, (tab_count.saturating_sub(visible_tabs) as i32 * tab_width).max(0))
}

pub fn compute_logical_pos(text: &str, caret_utf16_offset: usize) -> LogicalPos {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut end = caret_utf16_offset.min(units.len());
    if end > 0 && end < units.len() && (0xDC00..=0xDFFF).contains(&units[end]) && (0xD800..=0xDBFF).contains(&units[end-1]) { end -= 1; }
    let prefix = String::from_utf16_lossy(&units[..end]);
    let mut line = 1; let mut col = 1; let mut chars = prefix.chars().peekable();
    while let Some(c) = chars.next() { if c == '\r' { if chars.peek() == Some(&'\n') { chars.next(); } line += 1; col = 1; } else if c == '\n' { line += 1; col = 1; } else { col += 1; } }
    LogicalPos { line, col, char_count: text.chars().count() }
}

#[cfg(test)]
mod logical_position_tests {
    use super::*;
    #[test] fn empty_and_short_text() { assert_eq!(compute_logical_pos("",0), LogicalPos{line:1,col:1,char_count:0}); assert_eq!(compute_logical_pos("f d",0), LogicalPos{line:1,col:1,char_count:3}); assert_eq!(compute_logical_pos("f d",3), LogicalPos{line:1,col:4,char_count:3}); }
    #[test] fn long_line_and_typing() { assert_eq!(compute_logical_pos("ref wrvbe",9),LogicalPos{line:1,col:10,char_count:9}); let s="x".repeat(4921); assert_eq!(compute_logical_pos(&s,621),LogicalPos{line:1,col:622,char_count:4921}); }
    #[test] fn newline_styles() { for (s,off,line,col) in [("abc\ndef\ng",0,1,1),("abc\ndef\ng",3,1,4),("abc\ndef\ng",4,2,1),("abc\ndef\ng",8,3,1),("abc\r\ndef",3,1,4),("abc\r\ndef",5,2,1),("abc\r\ndef",8,2,4),("abc\rdef",4,2,1),("abc\n",4,2,1)] { let p=compute_logical_pos(s,off); assert_eq!((p.line,p.col),(line,col),"{s:?} at {off}"); } }
    #[test] fn utf16_surrogates_and_bounds() { let s="aé😊b"; assert_eq!((compute_logical_pos(s,0).line,compute_logical_pos(s,0).col),(1,1)); assert_eq!(compute_logical_pos(s,1).col,2); assert_eq!(compute_logical_pos(s,2).col,3); assert_eq!(compute_logical_pos(s,3).col,3); assert_eq!(compute_logical_pos(s,4).col,4); assert_eq!(compute_logical_pos("hi",99999).col,3); }
    #[test] fn touchpad_wheel_accumulates_and_reverses(){let mut r=0;for d in [20,20,20,60]{let(n,next)=accumulate_wheel(r,d);r=next;if d==60{assert_eq!(n,1);}else{assert_eq!(n,0);}}let(_,r)=accumulate_wheel(35,-8);assert_eq!(r,-8);}
    #[test] fn scroll_clamps_after_resize(){assert_eq!(clamp_scroll(40,0),0);assert_eq!(clamp_scroll(-2,8),0);assert_eq!(clamp_scroll(40,8),8);}
    #[test] fn tab_close_index_rules(){assert_eq!(close_tab_indices(5,3,1),(4,2));assert_eq!(close_tab_indices(5,2,4),(4,2));assert_eq!(close_tab_indices(5,2,2),(4,2));assert_eq!(close_tab_indices(5,4,4),(4,3));assert_eq!(close_tab_indices(1,0,0),(1,0));}
    #[test] fn tab_scroll_clamps_after_deletion(){assert_eq!(clamp_tab_scroll(500,3,4,78),0);assert_eq!(clamp_tab_scroll(500,12,4,78),500);}
    #[test] fn caption_and_tab_close_hit_priority(){let l=ChromeLayout::new(1280,16,0);for (r,t) in [(l.minimize,HitTarget::Minimize),(l.maximize,HitTarget::Maximize),(l.close_window,HitTarget::CloseWindow)]{assert_eq!(l.hit(r.left,0),t);assert_eq!(l.hit(r.right-1,1),t);}assert_eq!(l.hit(l.tabs[0].2.left,10),HitTarget::TabClose(0));}
    #[test] fn press_release_requires_same_target(){assert_eq!(release_press(Some(HitTarget::Minimize),HitTarget::CloseWindow,false),None);assert_eq!(release_press(Some(HitTarget::Minimize),HitTarget::Minimize,false),Some(HitTarget::Minimize));assert_eq!(release_press(Some(HitTarget::Minimize),HitTarget::Minimize,true),None);}
    #[test] fn close_menu_actions_are_distinct(){assert_eq!(resolve_file_action(1011),Some(FileAction::CloseTab));assert_eq!(resolve_file_action(1012),Some(FileAction::CloseWindow));assert_eq!(resolve_file_action(1013),Some(FileAction::Exit));}
}

#[cfg(not(windows))]
fn main() { eprintln!("Custom Notepad currently targets Windows 11."); }

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::os::windows::ffi::OsStringExt;

    type BOOL = i32; type UINT = u32; type DWORD = u32; type WORD = u16; type LONG = i32;
    type WPARAM = usize; type LPARAM = isize; type LRESULT = isize;
    type HWND = *mut c_void; type HINSTANCE = *mut c_void; type HICON = *mut c_void;
    type HCURSOR = *mut c_void; type HBRUSH = *mut c_void; type HDC = *mut c_void;
    type HMENU = *mut c_void; type HGDIOBJ = *mut c_void; type HFONT = *mut c_void;
    type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

    #[repr(C)] #[derive(Clone, Copy, Default)] struct POINT { x: LONG, y: LONG }
    #[repr(C)] #[derive(Clone, Copy, Default)] struct RECT { left: LONG, top: LONG, right: LONG, bottom: LONG }
    #[repr(C)] #[derive(Clone, Copy, Default)] struct CHARRANGE { cpMin: LONG, cpMax: LONG }
    #[repr(C)] #[derive(Clone, Copy, Default)] struct MINMAXINFO { ptReserved: POINT, ptMaxSize: POINT, ptMaxPosition: POINT, ptMinTrackSize: POINT, ptMaxTrackSize: POINT }
    #[repr(C)] struct MONITORINFO { cbSize: DWORD, rcMonitor: RECT, rcWork: RECT, dwFlags: DWORD }
    #[repr(C)] struct SCROLLINFO { cbSize: UINT, fMask: UINT, nMin: i32, nMax: i32, nPage: UINT, nPos: i32, nTrackPos: i32 }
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

    #[link(name="user32")]
    extern "system" {
        fn RegisterClassW(c: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(ex: DWORD, class: *const u16, title: *const u16, style: DWORD, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: HMENU, inst: HINSTANCE, param: *mut c_void) -> HWND;
        fn DefWindowProcW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
        fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
        fn TranslateMessage(msg: *const MSG) -> BOOL; fn DispatchMessageW(msg: *const MSG) -> LRESULT;
        fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL; fn UpdateWindow(hwnd: HWND) -> BOOL;
        fn PostQuitMessage(code: i32); fn PostMessageW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> BOOL;
        fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC; fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> BOOL;
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL; fn ScreenToClient(hwnd: HWND, pt: *mut POINT) -> BOOL;
        fn GetCursorPos(pt: *mut POINT) -> BOOL; fn SetForegroundWindow(hwnd: HWND) -> BOOL;
        fn CreatePopupMenu() -> HMENU; fn AppendMenuW(menu: HMENU, flags: UINT, id: usize, text: *const u16) -> BOOL;
        fn TrackPopupMenu(menu: HMENU, flags: UINT, x: i32, y: i32, reserved: i32, hwnd: HWND, rect: *const RECT) -> UINT;
        fn DestroyMenu(menu: HMENU) -> BOOL; fn ShowWindowAsync(hwnd: HWND, cmd: i32) -> BOOL;
        fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: UINT) -> i32;
        fn MoveWindow(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, repaint: BOOL) -> BOOL;
        fn SendMessageW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
        fn SetFocus(hwnd: HWND) -> HWND; fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL; fn DestroyWindow(hwnd: HWND) -> BOOL;
        fn GetWindowTextLengthW(hwnd: HWND) -> i32; fn GetWindowTextW(hwnd: HWND, text: *mut u16, max: i32) -> i32;
        fn SetWindowTextW(hwnd: HWND, text: *const u16) -> BOOL;
        fn CreateFontW(height: i32, width: i32, escapement: i32, orientation: i32, weight: i32, italic: DWORD, underline: DWORD, strike: DWORD, charset: DWORD, out_precision: DWORD, clip_precision: DWORD, quality: DWORD, pitch: DWORD, face: *const u16) -> HFONT;
        fn GetKeyState(key: i32) -> i16;
        fn SetProcessDpiAwarenessContext(context: *mut c_void) -> BOOL;
        fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
        fn CallWindowProcW(proc: isize, hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
        fn SetCapture(hwnd: HWND) -> HWND; fn ReleaseCapture() -> BOOL; fn GetParent(hwnd: HWND) -> HWND;
        fn MonitorFromWindow(hwnd: HWND, flags: DWORD) -> *mut c_void;
        fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MONITORINFO) -> BOOL;
        fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> HCURSOR;
        fn GetScrollInfo(hwnd: HWND, bar: i32, info: *mut SCROLLINFO) -> BOOL;
    }
    #[link(name="kernel32")] extern "system" { fn GetModuleHandleW(name: *const u16) -> HINSTANCE; fn LoadLibraryW(name: *const u16) -> HINSTANCE; fn GetLastError() -> DWORD; fn SetLastError(error:DWORD); }
    #[link(name="gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: DWORD) -> HBRUSH; fn FillRect(dc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
        fn SetBkMode(dc: HDC, mode: i32) -> i32; fn SetBkColor(dc: HDC, color: DWORD) -> DWORD; fn SetTextColor(dc: HDC, color: DWORD) -> DWORD;
        fn DrawTextW(dc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: UINT) -> i32;
        fn CreatePen(style: i32, width: i32, color: DWORD) -> HGDIOBJ; fn SelectObject(dc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
        fn MoveToEx(dc: HDC, x: i32, y: i32, old: *mut POINT) -> BOOL; fn LineTo(dc: HDC, x: i32, y: i32) -> BOOL;
        fn Rectangle(dc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL; fn Ellipse(dc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
        fn RoundRect(dc: HDC, l: i32, t: i32, r: i32, b: i32, ew: i32, eh: i32) -> BOOL;
        fn GetStockObject(index: i32) -> HGDIOBJ;
        fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    }
    #[link(name="comdlg32")] extern "system" { fn GetOpenFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL; fn GetSaveFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL; }
    #[link(name="dwmapi")] extern "system" { fn DwmSetWindowAttribute(hwnd: HWND, attr: DWORD, value: *const c_void, size: DWORD) -> i32; }

    const CS_HREDRAW: UINT=0x0002; const CS_VREDRAW: UINT=0x0001; const CS_DBLCLKS:UINT=0x0008; const WS_POPUP: DWORD=0x80000000;
    const WS_OVERLAPPEDWINDOW:DWORD=0x00CF0000; const WS_THICKFRAME: DWORD=0x00040000; const WS_MINIMIZEBOX: DWORD=0x00020000; const WS_MAXIMIZEBOX: DWORD=0x00010000; const WS_SYSMENU: DWORD=0x00080000;
    const WS_CHILD: DWORD=0x40000000; const WS_VISIBLE: DWORD=0x10000000; const WS_VSCROLL: DWORD=0x00200000; const WS_HSCROLL: DWORD=0x00100000;
    const ES_MULTILINE: DWORD=0x0004; const ES_AUTOVSCROLL: DWORD=0x0040; const ES_AUTOHSCROLL: DWORD=0x0080;
    const WM_NCCREATE:UINT=0x0081; const WM_CREATE: UINT=0x0001; const WM_SIZE: UINT=0x0005; const WM_SETFOCUS: UINT=0x0007; const WM_CLOSE: UINT=0x0010; const WM_DESTROY: UINT=0x0002; const WM_SYSCOMMAND:UINT=0x0112; const WM_SYSKEYDOWN:UINT=0x0104;
    const WM_PAINT: UINT=0x000F; const WM_COMMAND: UINT=0x0111; const WM_LBUTTONUP: UINT=0x0202; const WM_MBUTTONUP:UINT=0x0208; const WM_LBUTTONDOWN: UINT=0x0201; const WM_MOUSEMOVE: UINT=0x0200; const WM_MOUSEWHEEL: UINT=0x020A; const WM_NCHITTEST: UINT=0x0084; const WM_GETMINMAXINFO: UINT=0x0024; const WM_CTLCOLOREDIT: UINT=0x0133;
    const WM_KEYDOWN: UINT=0x0100; const WM_KEYUP: UINT=0x0101; const WM_CAPTURECHANGED: UINT=0x0215; const EN_CHANGE: usize=0x0300; const EM_GETSEL: UINT=0x00B0; const EM_EXGETSEL: UINT=0x0434; const EM_LINEFROMCHAR: UINT=0x00C9; const EM_LINEINDEX: UINT=0x00BB; const EM_SETSEL: UINT=0x00B1; const WM_SETFONT: UINT=0x0030;
    const EM_SETRECT: UINT=0x00B3; const EM_LINESCROLL: UINT=0x00B6; const EM_SETTARGETDEVICE: UINT=0x0448; const EM_GETLINECOUNT: UINT=0x00BA; const EM_GETFIRSTVISIBLELINE: UINT=0x00CE; const EM_SETBKGNDCOLOR: UINT=0x0443; const EM_SETTEXTMODE: UINT=0x0459; const TM_PLAINTEXT: WPARAM=1;
    const WM_APP:UINT=0x8000; const WM_APP_INIT_EDITOR:UINT=WM_APP+7;
    const WM_USER: UINT=0x0400; const EM_GETSCROLLPOS: UINT=WM_USER+221; const EM_SETSCROLLPOS: UINT=WM_USER+222;
    const GWLP_WNDPROC:i32=-4; const NULL_BRUSH:i32=5; const MONITOR_DEFAULTTONEAREST:DWORD=2; const VK_PRIOR:u32=0x21; const VK_NEXT:u32=0x22; const SB_VERT:i32=1;
    const MIIMAX:u32=0x0002|0x0001; const SIF_ALL:UINT=0x17; const EM_SETMARGINS:UINT=0x00D3; const EC_LEFTMARGIN:WPARAM=1; const EC_RIGHTMARGIN:WPARAM=2;
    const SW_SHOW: i32=5; const SW_MINIMIZE: i32=6; const SW_MAXIMIZE: i32=3; const SW_RESTORE: i32=9; const SC_CLOSE:WPARAM=0xF060; const VK_F4:u32=0x73;
    const HTCLIENT: LRESULT=1; const HTCAPTION: LRESULT=2; const HTLEFT: LRESULT=10; const HTRIGHT: LRESULT=11; const HTTOP: LRESULT=12; const HTTOPLEFT: LRESULT=13; const HTTOPRIGHT: LRESULT=14; const HTBOTTOM: LRESULT=15; const HTBOTTOMLEFT: LRESULT=16; const HTBOTTOMRIGHT: LRESULT=17;
    const MF_STRING: UINT=0; const MF_SEPARATOR: UINT=0x0800; const TPM_RETURNCMD: UINT=0x0100; const TPM_LEFTALIGN: UINT=0;
    const MB_YESNO: UINT=0x00000004; const MB_ICONQUESTION: UINT=0x00000020; const IDYES: i32=6;
    const OFN_FILEMUSTEXIST: DWORD=0x1000; const OFN_PATHMUSTEXIST: DWORD=0x0800; const OFN_OVERWRITEPROMPT: DWORD=0x00000002;
    const GWLP_USERDATA: i32=-21; const COLOR_EDIT_BG: DWORD=0x00272727; const COLOR_TEXT: DWORD=0x00CCCCCC;
    const TITLE_H: i32=38; const TOOL_H: i32=40; const STATUS_H: i32=28; const APP_ID: u16=1; const EDIT_ID: usize=100;

    fn wide(s: &str) -> Vec<u16> { OsStr::new(s).encode_wide().chain(Some(0)).collect() }
    fn startup_trace(message:&str){use std::io::Write;let path=std::env::temp_dir().join("custom-notepad-startup.log");if let Ok(mut f)=fs::OpenOptions::new().create(true).append(true).open(path){let _=writeln!(f,"{message}");}}
    fn rgb(r:u8,g:u8,b:u8)->DWORD { (r as DWORD)|((g as DWORD)<<8)|((b as DWORD)<<16) }
    fn text(dc:HDC,s:&str,x:i32,y:i32,w:i32,h:i32,color:DWORD,size:i32,bold:bool) {
        unsafe { SetTextColor(dc,color); let face=wide("Segoe UI"); let font=CreateFontW(-size,0,0,0,if bold {600}else{400},0,0,0,1,0,0,5,0,face.as_ptr()); let old=SelectObject(dc,font); let mut r=RECT{left:x,top:y,right:x+w,bottom:y+h}; let t=wide(s); DrawTextW(dc,t.as_ptr(),-1,&mut r,0x00000020|0x00000004); SelectObject(dc,old); DeleteObject(font); }
    }
    fn fill(dc:HDC,x:i32,y:i32,w:i32,h:i32,color:DWORD) { unsafe { let r=RECT{left:x,top:y,right:x+w,bottom:y+h}; let b=CreateSolidBrush(color); FillRect(dc,&r,b); DeleteObject(b); } }
    fn line(dc:HDC,x1:i32,y1:i32,x2:i32,y2:i32,color:DWORD,width:i32) { unsafe { let p=CreatePen(0,width,color); let old=SelectObject(dc,p); MoveToEx(dc,x1,y1,null_mut()); LineTo(dc,x2,y2); SelectObject(dc,old); DeleteObject(p); } }
    fn box_rect(dc:HDC,x:i32,y:i32,w:i32,h:i32,color:DWORD) { unsafe { let p=CreatePen(0,1,color);let old=SelectObject(dc,p);Rectangle(dc,x,y,x+w,y+h);SelectObject(dc,old);DeleteObject(p); } }

    #[derive(Clone)] struct Doc { id:u64, title:String, text:String, path:Option<PathBuf>, dirty:bool, markdown:bool, sel_start:usize, sel_end:usize, scroll_x:i32, scroll_y:i32, encoding:String, line_ending:String }
    static mut NEXT_TAB_ID:u64=1;
    fn new_doc(title:String,text:String,path:Option<PathBuf>,dirty:bool)->Doc{unsafe{let id=NEXT_TAB_ID;NEXT_TAB_ID=NEXT_TAB_ID.wrapping_add(1).max(1);Doc{id,title,text,path,dirty,markdown:false,sel_start:0,sel_end:0,scroll_x:0,scroll_y:0,encoding:"UTF-8".into(),line_ending:"Windows (CRLF)".into()}}}
    struct App { hwnd:HWND, editor:HWND, scrollbar:HWND, edit_font:HFONT, edit_brush:HBRUSH, old_edit_proc:isize, dragging_scroll:bool, drag_offset:i32, wheel_remainder:i32, tab_wheel_remainder:i32, tabs:Vec<Doc>, active:usize, status:String, show_status:bool, word_wrap:bool, formatted:bool, scroll:usize, loading:bool, pressed:Option<HitTarget>, middle_pressed_tab:Option<usize> }
    static mut APP: Option<App> = None;

    fn initial_docs() -> Vec<Doc> {
        let labels=["-datab",".NET tr","AI Skil","promp","Most c","google","need t","the FR","FDR fo","DEC-0'","check","1 know","after e","Your c"];
        let mut v=labels.iter().map(|s| new_doc((*s).into(),String::new(),None,false)).collect::<Vec<_>>();
        v.push(new_doc("Untitled".into(),String::new(),None,false));v
    }
    fn update_document(mark_dirty:bool) {
        unsafe {
            if let Some(a)=APP.as_mut() { if a.editor.is_null(){return;} let len=GetWindowTextLengthW(a.editor);let mut b=vec![0u16;(len+1) as usize];GetWindowTextW(a.editor,b.as_mut_ptr(),len+1);let value=String::from_utf16_lossy(&b[..len as usize]);let doc=&mut a.tabs[a.active];doc.text=value;if mark_dirty&&!a.loading{doc.dirty=true;}if doc.path.is_none(){let line=doc.text.lines().next().unwrap_or("Untitled");doc.title=line.chars().take(6).collect();} }
        }
    }
    unsafe fn snapshot_active(){if let Some(a)=APP.as_mut(){if a.editor.is_null()||a.tabs.is_empty(){return;}let mut s=0usize;let mut e=0usize;SendMessageW(a.editor,EM_GETSEL,&mut s as *mut usize as usize,&mut e as *mut usize as isize);a.tabs[a.active].sel_start=s;a.tabs[a.active].sel_end=e;a.tabs[a.active].scroll_y=SendMessageW(a.editor,EM_GETFIRSTVISIBLELINE,0,0) as i32;}}
    unsafe fn show_tab(hwnd:HWND,index:usize){let (editor,text,s,e,scroll,markdown)={let a=APP.as_mut().unwrap();if index>=a.tabs.len(){return;}a.active=index;let d=&a.tabs[index];(a.editor,d.text.clone(),d.sel_start,d.sel_end,d.scroll_y,d.markdown)};if let Some(a)=APP.as_mut(){a.loading=true;a.formatted=markdown;}SetWindowTextW(editor,wide(&text).as_ptr());SendMessageW(editor,EM_SETSEL,s,e as isize);SendMessageW(editor,EM_LINESCROLL,0,scroll as isize);if let Some(a)=APP.as_mut(){a.loading=false;}SetFocus(editor);InvalidateRect(hwnd,null(),1);}
    unsafe fn activate_tab(hwnd:HWND,index:usize){snapshot_active();show_tab(hwnd,index);}
    unsafe fn create_tab(hwnd:HWND){snapshot_active();let index={let a=APP.as_mut().unwrap();a.tabs.push(new_doc("Untitled".into(),String::new(),None,false));a.tabs.len()-1};let mut r=RECT::default();GetClientRect(hwnd,&mut r);let visible=((r.right-65-(r.right-138-52))/78).max(1) as usize;if let Some(a)=APP.as_mut(){a.scroll=index.saturating_sub(visible-1);}activate_tab(hwnd,index);}
    unsafe fn request_exit(hwnd:HWND){SendMessageW(hwnd,WM_CLOSE,0,0);}
    unsafe fn close_tab(hwnd:HWND,index:usize){update_document(false);snapshot_active();let (dirty,len,active)=match APP.as_ref(){Some(a) if index<a.tabs.len()=>(a.tabs[index].dirty,a.tabs.len(),a.active),_=>return};if dirty{let answer=MessageBoxW(hwnd,wide("This tab has unsaved edits. Save is not available yet. Discard edits and close this tab?").as_ptr(),wide("Close tab").as_ptr(),MB_YESNO|MB_ICONQUESTION);if answer!=IDYES{return;}}snapshot_active();let next=close_tab_indices(len,active,index).1;if let Some(a)=APP.as_mut(){if len==1{a.tabs[0]=new_doc("Untitled".into(),String::new(),None,false);a.active=0;}else{a.tabs.remove(index);a.active=next.min(a.tabs.len()-1);}a.scroll=a.scroll.min(a.tabs.len().saturating_sub(1));}show_tab(hwnd,APP.as_ref().unwrap().active);}

    fn layout(hwnd:HWND) {
        unsafe { let mut r=RECT::default();GetClientRect(hwnd,&mut r);if let Some(a)=APP.as_mut(){let visible=((r.right-65-(r.right-138-52))/78).max(1) as usize;if a.tabs.len()<=visible{a.scroll=0;}else{a.scroll=a.scroll.min(a.tabs.len()-visible);if a.active<a.scroll{a.scroll=a.active;}else if a.active>=a.scroll+visible{a.scroll=a.active-visible+1;}}if !a.editor.is_null(){MoveWindow(a.editor,0,TITLE_H+TOOL_H,r.right,r.bottom-TITLE_H-TOOL_H-if a.show_status{28}else{0},1);SendMessageW(a.editor,EM_SETMARGINS,EC_LEFTMARGIN|EC_RIGHTMARGIN,((18u32<<16)|18) as isize);let mut inset=RECT{left:18,top:16,right:(r.right-18).max(18),bottom:(r.bottom-(if a.show_status{28}else{0})-12).max(16)};SendMessageW(a.editor,EM_SETRECT,0,&mut inset as *mut RECT as isize);}} }
    }
    unsafe fn paint(hwnd:HWND) {
        let mut ps=PAINTSTRUCT{hdc:null_mut(),fErase:0,rcPaint:RECT::default(),fRestore:0,fIncUpdate:0,rgbReserved:[0;32]}; let dc=BeginPaint(hwnd,&mut ps);let original_brush=SelectObject(dc,GetStockObject(NULL_BRUSH));let mut r=RECT::default();GetClientRect(hwnd,&mut r);let width=r.right;let (tab_count,tab_scroll)=APP.as_ref().map(|a|(a.tabs.len(),a.scroll)).unwrap_or((0,0));let chrome=ChromeLayout::new(width,tab_count,tab_scroll);
        SetBkMode(dc,1); fill(dc,0,0,width,r.bottom,rgb(39,39,39)); fill(dc,0,0,width,TITLE_H,rgb(28,28,28)); fill(dc,0,TITLE_H,width,TOOL_H,rgb(39,39,39));
        // App page icon, tab scroll controls, and a titlebar tab for each open document.
        box_rect(dc,13,10,13,16,rgb(70,190,220));line(dc,16,15,23,15,rgb(70,190,220),1);line(dc,16,19,23,19,rgb(70,190,220),1);
        let start_x=65; let caption_x=width-138; let tab_end=caption_x-52; let tab_width=78; let visible=((tab_end-start_x)/tab_width).max(1) as usize;
        if let Some(a)=APP.as_ref(){
            for (i,d) in a.tabs.iter().enumerate().skip(a.scroll).take(visible){let x=chrome.tabs.iter().find(|(index,_,_)|*index==i).map(|(_,rect,_)|rect.left).unwrap_or(start_x+(i-a.scroll) as i32*tab_width);if i==a.active{fill(dc,x,2,tab_width,TITLE_H-2,rgb(39,39,39));}
                text(dc,&d.title,x+7,7,52,21,if i==a.active{rgb(245,245,245)}else{rgb(160,160,160)},12,false);
                line(dc,x+61,15,x+67,21,if i==a.active{rgb(235,235,235)}else{rgb(150,150,150)},1);line(dc,x+67,15,x+61,21,if i==a.active{rgb(235,235,235)}else{rgb(150,150,150)},1);
                line(dc,x+tab_width-1,9,x+tab_width-1,27,rgb(55,55,55),1);
            }
        }
        // Tab scrolling/new-tab controls and native window commands share the tab row.
        line(dc,chrome.scroll_left.left+6,13,chrome.scroll_left.left+1,18,rgb(205,205,205),1);line(dc,chrome.scroll_left.left+1,18,chrome.scroll_left.left+6,23,rgb(205,205,205),1);
        line(dc,chrome.scroll_right.left+7,13,chrome.scroll_right.left+12,18,rgb(205,205,205),1);line(dc,chrome.scroll_right.left+12,18,chrome.scroll_right.left+7,23,rgb(205,205,205),1);
        let plus_x=chrome.new_tab.left;line(dc,plus_x+5,18,plus_x+17,18,rgb(220,220,220),1);line(dc,plus_x+11,12,plus_x+11,24,rgb(220,220,220),1);
        line(dc,chrome.minimize.left+16,18,chrome.minimize.left+30,18,rgb(220,220,220),1);
        if IsZoomed(hwnd)!=0{box_rect(dc,chrome.maximize.left+18,9,10,10,rgb(220,220,220));box_rect(dc,chrome.maximize.left+14,14,10,10,rgb(220,220,220));}else{box_rect(dc,chrome.maximize.left+15,11,12,12,rgb(220,220,220));}
        line(dc,chrome.close_window.left+17,12,chrome.close_window.left+29,24,rgb(220,220,220),1);line(dc,chrome.close_window.left+29,12,chrome.close_window.left+17,24,rgb(220,220,220),1);
        // Main menu and toolbar row.
        text(dc,"File",12,TITLE_H+7,35,22,rgb(238,238,238),14,false);text(dc,"Edit",58,TITLE_H+7,35,22,rgb(238,238,238),14,false);text(dc,"View",105,TITLE_H+7,42,22,rgb(238,238,238),14,false);
        text(dc,"H1",width/2-190,TITLE_H+7,24,22,rgb(238,238,238),13,false);line(dc,width/2-157,TITLE_H+14,width/2-153,TITLE_H+18,rgb(210,210,210),1);line(dc,width/2-153,TITLE_H+18,width/2-149,TITLE_H+14,rgb(210,210,210),1);
        // List glyph
        for y in [TITLE_H+10,TITLE_H+16,TITLE_H+22]{line(dc,width/2-126,y,width/2-124,y,rgb(220,220,220),2);line(dc,width/2-119,y,width/2-105,y,rgb(220,220,220),1);}line(dc,width/2-99,TITLE_H+14,width/2-95,TITLE_H+18,rgb(220,220,220),1);line(dc,width/2-95,TITLE_H+18,width/2-99,TITLE_H+22,rgb(220,220,220),1);
        text(dc,"B",width/2-80,TITLE_H+5,18,25,rgb(240,240,240),16,true);text(dc,"I",width/2-52,TITLE_H+5,18,25,rgb(240,240,240),16,false);text(dc,"S",width/2-24,TITLE_H+5,18,25,rgb(240,240,240),16,false);line(dc,width/2-25,TITLE_H+17,width/2-11,TITLE_H+17,rgb(220,220,220),1);
        // Link, table, clear formatting, and utilities are vector strokes, no symbol-font dependency.
        box_rect(dc,width/2+9,TITLE_H+11,10,8,rgb(220,220,220));box_rect(dc,width/2+17,TITLE_H+15,10,8,rgb(220,220,220));
        for n in 0..4{line(dc,width/2+49+n*5,TITLE_H+10,width/2+49+n*5,TITLE_H+25,rgb(220,220,220),1);line(dc,width/2+49,TITLE_H+10+n*5,width/2+64,TITLE_H+10+n*5,rgb(220,220,220),1);}line(dc,width/2+68,TITLE_H+15,width/2+72,TITLE_H+19,rgb(220,220,220),1);line(dc,width/2+72,TITLE_H+19,width/2+68,TITLE_H+23,rgb(220,220,220),1);
        text(dc,"A",width/2+78,TITLE_H+7,13,20,rgb(220,220,220),13,false);text(dc,"b",width/2+91,TITLE_H+10,13,18,rgb(220,220,220),11,false);line(dc,width/2+77,TITLE_H+26,width/2+102,TITLE_H+7,rgb(220,220,220),1);
        let rx=width-180; // sparkle pen, megaphone, profile, settings
        line(dc,rx+4,TITLE_H+11,rx+4,TITLE_H+23,rgb(220,220,220),1);line(dc,rx-2,TITLE_H+17,rx+10,TITLE_H+17,rgb(220,220,220),1);line(dc,rx+13,TITLE_H+19,rx+23,TITLE_H+9,rgb(220,220,220),2);line(dc,rx+27,TITLE_H+14,rx+31,TITLE_H+18,rgb(220,220,220),1);line(dc,rx+31,TITLE_H+18,rx+27,TITLE_H+22,rgb(220,220,220),1);
        line(dc,rx+47,TITLE_H+13,rx+61,TITLE_H+8,rgb(220,220,220),1);line(dc,rx+61,TITLE_H+8,rx+61,TITLE_H+23,rgb(220,220,220),1);line(dc,rx+61,TITLE_H+23,rx+47,TITLE_H+18,rgb(220,220,220),1);line(dc,rx+47,TITLE_H+18,rx+47,TITLE_H+13,rgb(220,220,220),1);
        unsafe{let p=CreatePen(0,1,rgb(220,220,220));let old=SelectObject(dc,p);Ellipse(dc,rx+88,TITLE_H+8,rx+104,TITLE_H+24);Ellipse(dc,rx+93,TITLE_H+11,rx+99,TITLE_H+17);SelectObject(dc,old);DeleteObject(p);}
        unsafe{let p=CreatePen(0,1,rgb(220,220,220));let old=SelectObject(dc,p);Ellipse(dc,rx+132,TITLE_H+9,rx+148,TITLE_H+25);Ellipse(dc,rx+137,TITLE_H+14,rx+143,TITLE_H+20);SelectObject(dc,old);DeleteObject(p);}
        if let Some(a)=APP.as_ref(){if a.show_status{let y=r.bottom-28;fill(dc,0,y,width,28,rgb(36,36,36));line(dc,0,y,width,y,rgb(55,55,55),1);let (ln,col)=caret(a.editor);let chars=GetWindowTextLengthW(a.editor).max(0);let first=format!("Ln {ln}, Col {col}");let second=format!("{chars} characters");text(dc,&first,16,y+5,112,20,rgb(197,197,197),12,false);line(dc,136,y+7,136,y+21,rgb(61,61,61),1);text(dc,&second,148,y+5,110,20,rgb(197,197,197),12,false);line(dc,264,y+7,264,y+21,rgb(61,61,61),1);if a.formatted{text(dc,"AA",276,y+4,24,21,rgb(243,243,243),13,true);text(dc,"Formatted",302,y+5,78,20,rgb(243,243,243),12,false);}else{text(dc,"Plain text",276,y+5,78,20,rgb(197,197,197),12,false);}let right=width-16;text(dc,"UTF-8",right-52,y+5,52,20,rgb(197,197,197),12,false);line(dc,right-64,y+7,right-64,y+21,rgb(61,61,61),1);text(dc,"Windows (CRLF)",right-186,y+5,112,20,rgb(197,197,197),12,false);line(dc,right-198,y+7,right-198,y+21,rgb(61,61,61),1);text(dc,"100%",right-250,y+5,44,20,rgb(197,197,197),12,false);}}
        // Dark Fluent scroll indicator, kept inside the editor/status bounds.
        if let Some(a)=APP.as_ref(){let top=TITLE_H+TOOL_H;let bottom=r.bottom-if a.show_status{28}else{0};let total=SendMessageW(a.editor,EM_GETLINECOUNT,0,0).max(1) as i32;let visible=((bottom-top)/18).max(1);if total>visible{let track_h=(bottom-top).max(1);let thumb_h=(track_h*visible/total).clamp(24,track_h);let first=SendMessageW(a.editor,EM_GETFIRSTVISIBLELINE,0,0) as i32;let y=top+(track_h-thumb_h)*first/(total-visible).max(1);fill(dc,r.right-5,y+3,3,(thumb_h-6).max(8),rgb(96,96,96));}}
        SelectObject(dc,original_brush);EndPaint(hwnd,&ps);
    }
    trait Zoom { fn zoom(&self)->u32; } impl Zoom for App {fn zoom(&self)->u32{100}}
    unsafe fn caret(editor:HWND)->(i32,i32){if editor.is_null(){return(1,1);}let mut start:usize=0;let mut end:usize=0;SendMessageW(editor,EM_GETSEL,&mut start as *mut usize as usize,&mut end as *mut usize as isize);let len=GetWindowTextLengthW(editor).max(0);let mut buf=vec![0u16;(len+1) as usize];GetWindowTextW(editor,buf.as_mut_ptr(),len+1);{let p=compute_logical_pos(&String::from_utf16_lossy(&buf[..len as usize]),start);(p.line as i32,p.col as i32)}}

    fn create_file_menu()->HMENU {unsafe{let m=CreatePopupMenu();menu_item(m,"New tab\tCtrl+N",1001);menu_item(m,"New window\tCtrl+Shift+N",1002);menu_item(m,"New Markdown tab",1003);menu_item(m,"Open\tCtrl+O",1004);menu_item(m,"Recent",1005);menu_item(m,"Save\tCtrl+S",1006);menu_item(m,"Save as\tCtrl+Shift+S",1007);menu_item(m,"Save all\tCtrl+Alt+S",1008);separator(m);menu_item(m,"Page setup",1009);menu_item(m,"Print\tCtrl+P",1010);separator(m);menu_item(m,"Close tab\tCtrl+W",1011);menu_item(m,"Close window\tCtrl+Shift+W",1012);menu_item(m,"Exit",1013);m}}
    fn create_edit_menu()->HMENU {unsafe{let m=CreatePopupMenu();for (s,id) in [("Undo\tCtrl+Z",1101),("Cut\tCtrl+X",1102),("Copy\tCtrl+C",1103),("Paste\tCtrl+V",1104),("Delete\tDel",1105)]{menu_item(m,s,id);}separator(m);menu_item(m,"Clear formatting",1106);separator(m);for(s,id)in[("Search with Bing\tCtrl+E",1107),("Find\tCtrl+F",1108),("Find next\tF3",1109),("Find previous\tShift+F3",1110),("Replace\tCtrl+H",1111),("Go to\tCtrl+G",1112),("Select all\tCtrl+A",1113),("Time/Date\tF5",1114)]{menu_item(m,s,id);}separator(m);menu_item(m,"Font",1115);m}}
    fn create_view_menu()->HMENU {unsafe{let m=CreatePopupMenu();menu_item(m,"Zoom",1201);menu_item(m,"Status bar",1202);menu_item(m,"Word wrap",1203);menu_item(m,"Markdown",1204);m}}
    unsafe fn menu_item(m:HMENU,s:&str,id:usize){let t=wide(s);AppendMenuW(m,MF_STRING,id,t.as_ptr());}
    unsafe fn separator(m:HMENU){AppendMenuW(m,MF_SEPARATOR,0,null());}
    unsafe fn popup(hwnd:HWND,m:HMENU){let mut p=POINT::default();GetCursorPos(&mut p);SetForegroundWindow(hwnd);let id=TrackPopupMenu(m,TPM_RETURNCMD|TPM_LEFTALIGN,p.x,p.y,0,hwnd,null());DestroyMenu(m);if id!=0{PostMessageW(hwnd,WM_COMMAND,id as usize,0);}}

    unsafe fn choose_file(hwnd:HWND,save:bool)->Option<PathBuf>{
        let filter=wide("Text files (*.txt)\0*.txt\0Markdown (*.md)\0*.md\0All files (*.*)\0*.*\0\0");let mut path=vec![0u16;32768];let mut title=wide("");let mut ofn:OPENFILENAMEW=std::mem::zeroed();ofn.lStructSize=size_of::<OPENFILENAMEW>() as u32;ofn.hwndOwner=hwnd;ofn.lpstrFilter=filter.as_ptr();ofn.lpstrFile=path.as_mut_ptr();ofn.nMaxFile=path.len() as u32;ofn.lpstrFileTitle=title.as_mut_ptr();ofn.nMaxFileTitle=title.len() as u32;ofn.Flags=OFN_PATHMUSTEXIST|if save{OFN_OVERWRITEPROMPT}else{OFN_FILEMUSTEXIST};let ok=if save{GetSaveFileNameW(&mut ofn)}else{GetOpenFileNameW(&mut ofn)};if ok==0{None}else{let n=path.iter().position(|x|*x==0).unwrap_or(path.len());Some(PathBuf::from(std::ffi::OsString::from_wide(&path[..n])))}
    }
    unsafe fn save_active(hwnd:HWND,save_as:bool){update_document(false);let active=APP.as_ref().unwrap().active;let existing=APP.as_ref().unwrap().tabs[active].path.clone();let path=if save_as||existing.is_none(){choose_file(hwnd,true)}else{existing};if let Some(path)=path{let data=APP.as_ref().unwrap().tabs[active].text.clone();match fs::write(&path,data){Ok(())=>{let a=APP.as_mut().unwrap();a.tabs[a.active].title=path.file_name().and_then(|p|p.to_str()).unwrap_or("Document").into();a.tabs[a.active].path=Some(path);a.tabs[a.active].dirty=false;a.status="File saved".into();},Err(e)=>APP.as_mut().unwrap().status=format!("Could not save: {e}")};InvalidateRect(hwnd,null(),1);}}
    unsafe fn open_file(hwnd:HWND){if let Some(path)=choose_file(hwnd,false){match fs::read_to_string(&path){Ok(value)=>{let a=APP.as_mut().unwrap();let title=path.file_name().and_then(|p|p.to_str()).unwrap_or("Document").to_string();a.tabs.push(new_doc(title,value.clone(),Some(path),false));a.active=a.tabs.len()-1;a.loading=true;SetWindowTextW(a.editor,wide(&value).as_ptr());a.loading=false;a.status="File opened".into();},Err(e)=>APP.as_mut().unwrap().status=format!("Could not open: {e}")};InvalidateRect(hwnd,null(),1);}}

    unsafe fn chrome_hit(hwnd:HWND,x:i32,y:i32)->HitTarget{let mut r=RECT::default();GetClientRect(hwnd,&mut r);let a=APP.as_ref().unwrap();ChromeLayout::new(r.right,a.tabs.len(),a.scroll).hit(x,y)}
    unsafe extern "system" fn wndproc(hwnd:HWND,msg:UINT,wp:WPARAM,lp:LPARAM)->LRESULT {
        match msg {
            WM_NCCREATE=>{startup_trace("WM_NCCREATE received");let result=DefWindowProcW(hwnd,msg,wp,lp);startup_trace(&format!("WM_NCCREATE DefWindowProc result={result}"));if result==0{1}else{result}}
            WM_GETMINMAXINFO=>{startup_trace("WM_GETMINMAXINFO received");let info=&mut *(lp as *mut MINMAXINFO);let monitor=MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST);let mut mi=MONITORINFO{cbSize:size_of::<MONITORINFO>() as u32,rcMonitor:RECT::default(),rcWork:RECT::default(),dwFlags:0};if !monitor.is_null()&&GetMonitorInfoW(monitor,&mut mi)!=0{info.ptMaxPosition=POINT{x:mi.rcWork.left-mi.rcMonitor.left,y:mi.rcWork.top-mi.rcMonitor.top};info.ptMaxSize=POINT{x:mi.rcWork.right-mi.rcWork.left,y:mi.rcWork.bottom-mi.rcWork.top};}startup_trace("WM_GETMINMAXINFO completed");0}
            WM_CREATE=>{
                startup_trace("WM_CREATE entered; editor initialization deferred until message loop");
                if let Some(a)=APP.as_mut(){a.hwnd=hwnd;}
                let dark:i32=1;DwmSetWindowAttribute(hwnd,20,&dark as *const _ as *const c_void,size_of::<i32>() as u32);
                let rounded:i32=2;DwmSetWindowAttribute(hwnd,33,&rounded as *const _ as *const c_void,size_of::<i32>() as u32);
                layout(hwnd);startup_trace("WM_CREATE completed");0
            }
            WM_APP_INIT_EDITOR=>{startup_trace("Deferred editor initialization entered");let inst=GetModuleHandleW(null());let editor=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|ES_MULTILINE|ES_AUTOVSCROLL,0,TITLE_H+TOOL_H,800,500,hwnd,EDIT_ID as HMENU,inst,null_mut());if editor.is_null(){let e=GetLastError();startup_trace(&format!("Deferred EDIT creation failed with Win32 error {e}"));let m=wide(&format!("The window is open, but the editor control failed (Win32 error {e})."));MessageBoxW(hwnd,m.as_ptr(),wide("Editor startup error").as_ptr(),0x10);return 0;}startup_trace("Deferred EDIT control created");ShowWindow(editor,SW_SHOW);startup_trace("Deferred EDIT control shown");let face=wide("Consolas");let font=CreateFontW(-15,0,0,0,400,0,0,0,1,0,0,5,0,face.as_ptr());startup_trace("Editor font created");SendMessageW(editor,WM_SETFONT,font as usize,1);startup_trace("Editor font sent");if let Some(a)=APP.as_mut(){a.editor=editor;a.edit_font=font;a.edit_brush=CreateSolidBrush(COLOR_EDIT_BG);}startup_trace("Editor state recorded");let old=SetWindowLongPtrW(editor,GWLP_WNDPROC,editor_proc as *const () as isize);if let Some(a)=APP.as_mut(){a.old_edit_proc=old;}startup_trace("Editor subclass installed");layout(hwnd);startup_trace("Editor layout applied");SetFocus(editor);InvalidateRect(hwnd,null(),1);startup_trace("Deferred editor initialization complete");0}
            WM_SIZE=>{layout(hwnd);InvalidateRect(hwnd,null(),1);0}
            WM_PAINT=>{paint(hwnd);0}
            WM_CTLCOLOREDIT=>{SetTextColor(wp as HDC,COLOR_TEXT);SetBkColor(wp as HDC,COLOR_EDIT_BG);APP.as_ref().map(|a|a.edit_brush).unwrap_or(null_mut()) as LRESULT}
            WM_MOUSEWHEEL|WM_MOUSEHWHEEL=>{let mut p=POINT::default();GetCursorPos(&mut p);ScreenToClient(hwnd,&mut p);let delta=((wp>>16) as u16) as i16 as i32;let shift=(wp&4)!=0;let ctrl=(wp&8)!=0;if p.y<TITLE_H{let a=APP.as_mut().unwrap();let(n,rem)=accumulate_wheel(a.tab_wheel_remainder,delta);a.tab_wheel_remainder=rem;if n!=0{let dir=if msg==WM_MOUSEHWHEEL{n}else{-n};a.scroll=if dir<0{a.scroll.saturating_sub((-dir) as usize)}else{a.scroll.saturating_add(dir as usize)};InvalidateRect(hwnd,null(),1);}0}else if !ctrl&&(msg==WM_MOUSEWHEEL&&!shift){let(n,rem)=accumulate_wheel(APP.as_ref().unwrap().wheel_remainder,delta);APP.as_mut().unwrap().wheel_remainder=rem;if n!=0{SendMessageW(a_editor(),EM_LINESCROLL,0,(-n*3) as isize);InvalidateRect(hwnd,null(),1);}0}else{0}}
            WM_COMMAND=>{
                let id=(wp&0xffff) as u32;let code=((wp>>16)&0xffff) as usize;
                if id as usize==EDIT_ID&&code==EN_CHANGE{update_document(true);InvalidateRect(hwnd,null(),1);return 0;}
                if let Some(action)=resolve_file_action(id){match action{FileAction::NewTab=>create_tab(hwnd),FileAction::CloseTab=>close_tab(hwnd,APP.as_ref().unwrap().active),FileAction::CloseWindow|FileAction::Exit=>request_exit(hwnd)}return 0;}
                match id{
                    1004=>open_file(hwnd),1006=>save_active(hwnd,false),1007=>save_active(hwnd,true),
                    1202=>{let a=APP.as_mut().unwrap();a.show_status=!a.show_status;layout(hwnd);InvalidateRect(hwnd,null(),1);}
                    1203=>{let a=APP.as_mut().unwrap();a.word_wrap=!a.word_wrap;layout(hwnd);InvalidateRect(hwnd,null(),1);}
                    1104=>{SendMessageW(a_editor(),0x0302,0,0);},
                    _=>{let a=APP.as_mut().unwrap();a.status="This menu command is a visual shell in the current native-window phase".into();InvalidateRect(hwnd,null(),1);}
                }0
            }
            WM_MBUTTONDOWN=>{let x=(lp as u16 as i16) as i32;let y=((lp>>16) as u16 as i16) as i32;let mut r=RECT::default();GetClientRect(hwnd,&mut r);let target=chrome_hit(hwnd,x,y);if let HitTarget::Tab(i)|HitTarget::TabClose(i)=target{APP.as_mut().unwrap().middle_pressed_tab=Some(i);}0}
            WM_MBUTTONUP=>{let x=(lp as u16 as i16) as i32;let y=((lp>>16) as u16 as i16) as i32;let target=chrome_hit(hwnd,x,y);let pressed=APP.as_mut().unwrap().middle_pressed_tab.take();if let (Some(i),HitTarget::Tab(j)|HitTarget::TabClose(j))=(pressed,target){if i==j{close_tab(hwnd,i);}}0}
            WM_LBUTTONDOWN=>{let x=(lp as u16 as i16) as i32;let y=((lp>>16) as u16 as i16) as i32;let target=chrome_hit(hwnd,x,y);match target{HitTarget::CaptionDrag|HitTarget::Client=>{},_=>{APP.as_mut().unwrap().pressed=Some(target);SetCapture(hwnd);}}0}
            WM_CAPTURECHANGED=>{if let Some(a)=APP.as_mut(){a.pressed=None;a.middle_pressed_tab=None;}DefWindowProcW(hwnd,msg,wp,lp)}
            WM_LBUTTONUP=>{let x=(lp as u16 as i16) as i32;let y=((lp>>16) as u16 as i16) as i32;let released=chrome_hit(hwnd,x,y);let pressed=APP.as_mut().unwrap().pressed.take();ReleaseCapture();if let Some(action)=release_press(pressed,released,false){match action{HitTarget::Minimize=>{ShowWindow(hwnd,SW_MINIMIZE);},HitTarget::Maximize=>{let max=IsZoomed(hwnd)!=0;ShowWindow(hwnd,if max{SW_RESTORE}else{SW_MAXIMIZE});InvalidateRect(hwnd,null(),1);},HitTarget::CloseWindow=>request_exit(hwnd),HitTarget::NewTab=>create_tab(hwnd),HitTarget::ScrollLeft=>{let a=APP.as_mut().unwrap();a.scroll=a.scroll.saturating_sub(1);InvalidateRect(hwnd,null(),1);},HitTarget::ScrollRight=>{let a=APP.as_mut().unwrap();let mut r=RECT::default();GetClientRect(hwnd,&mut r);let visible=((r.right-65-(r.right-138-52))/78).max(1) as usize;if a.scroll+visible<a.tabs.len(){a.scroll+=1;}InvalidateRect(hwnd,null(),1);},HitTarget::TabClose(i)=>close_tab(hwnd,i),HitTarget::Tab(i)=>activate_tab(hwnd,i),HitTarget::Menu=>{let mut r=RECT::default();GetClientRect(hwnd,&mut r);let x=(lp as u16 as i16) as i32;let menu=if x<48{Some(create_file_menu())}else if x<93{Some(create_edit_menu())}else if x<150{Some(create_view_menu())}else{None};if let Some(m)=menu{popup(hwnd,m);}},_=>{}}}0}
            WM_KEYDOWN=>{if wp as i32==VK_ESCAPE{APP.as_mut().unwrap().pressed=None;ReleaseCapture();return 0;}let ctrl=((GetKeyState(0x11) as u16)&0x8000)!=0;let shift=((GetKeyState(0x10) as u16)&0x8000)!=0;let repeat=(lp&0x4000_0000)!=0;if ctrl&&!repeat{match wp as u32{0x4e=>{PostMessageW(hwnd,WM_COMMAND,1001,0);return 0;},0x4f=>{PostMessageW(hwnd,WM_COMMAND,1004,0);return 0;},0x53=>{PostMessageW(hwnd,WM_COMMAND,1006,0);return 0;},0x57 if shift=>{request_exit(hwnd);return 0;},0x57=>{PostMessageW(hwnd,WM_COMMAND,1011,0);return 0;},_=>{}}}DefWindowProcW(hwnd,msg,wp,lp)}
            WM_NCHITTEST=>{
                let sx=(lp&0xFFFF) as i16 as i32;let sy=((lp>>16)&0xFFFF) as i16 as i32;let mut p=POINT{x:sx,y:sy};ScreenToClient(hwnd,&mut p);let target=chrome_hit(hwnd,p.x,p.y);
                if !matches!(target,HitTarget::CaptionDrag|HitTarget::Client){return HTCLIENT;}
                let mut r=RECT::default();GetClientRect(hwnd,&mut r);let e=6;
                if IsZoomed(hwnd)==0{if p.x<e&&p.y<e{return HTTOPLEFT;}if p.x>=r.right-e&&p.y<e{return HTTOPRIGHT;}if p.x<e&&p.y>=r.bottom-e{return HTBOTTOMLEFT;}if p.x>=r.right-e&&p.y>=r.bottom-e{return HTBOTTOMRIGHT;}if p.y<e{return HTTOP;}if p.y>=r.bottom-e{return HTBOTTOM;}if p.x<e{return HTLEFT;}if p.x>=r.right-e{return HTRIGHT;}}
                if target==HitTarget::CaptionDrag{HTCAPTION}else{HTCLIENT}
            }
            WM_SYSCOMMAND=>{if wp&0xFFF0==SC_CLOSE{request_exit(hwnd);0}else{DefWindowProcW(hwnd,msg,wp,lp)}}
            WM_SYSKEYDOWN=>{if wp as u32==VK_F4{request_exit(hwnd);0}else{DefWindowProcW(hwnd,msg,wp,lp)}},
            WM_CLOSE=>{startup_trace("WM_CLOSE received; syncing editor");update_document(false);snapshot_active();let dirty=APP.as_ref().map(|a|a.tabs.iter().any(|d|d.dirty)).unwrap_or(false);if dirty{startup_trace("WM_CLOSE confirmation shown for edited content");let answer=MessageBoxW(hwnd,wide("Some tabs have unsaved edits. Save is not wired yet. Exit without saving?").as_ptr(),wide("Exit Custom Notepad").as_ptr(),MB_YESNO|MB_ICONQUESTION);if answer!=IDYES{startup_trace("WM_CLOSE cancelled by user");return 0;}}startup_trace("DestroyWindow called after close approval");let ok=DestroyWindow(hwnd);startup_trace(&format!("DestroyWindow returned {ok}"));0}
            WM_DESTROY=>{startup_trace("WM_DESTROY received; posting WM_QUIT");if let Some(a)=APP.as_ref(){if !a.edit_font.is_null(){DeleteObject(a.edit_font);}if !a.edit_brush.is_null(){DeleteObject(a.edit_brush);}}PostQuitMessage(0);0}
            _=>DefWindowProcW(hwnd,msg,wp,lp)
        }
    }
    const WM_MOUSELEAVE:UINT=0x02A3; const WM_MOUSEHWHEEL:UINT=0x020E; const WHEEL_DELTA:i32=120; const VK_ESCAPE:i32=0x1B;
    unsafe extern "system" fn editor_proc(hwnd:HWND,msg:UINT,wp:WPARAM,lp:LPARAM)->LRESULT {
        let (parent,old) = APP.as_ref().map(|a|(a.hwnd,a.old_edit_proc)).unwrap_or((null_mut(),0));
        // Do not query the edit control for every message: sending EM_GETLINECOUNT from
        // this subclass recursively re-enters it. Gather metrics only for our scroll inputs.
        let (r,total,visible,max_scroll,track,thumb,thumb_top)=if matches!(msg,WM_MOUSEWHEEL|WM_MOUSEHWHEEL|WM_LBUTTONDOWN|WM_MOUSEMOVE){let mut r=RECT::default();GetClientRect(hwnd,&mut r);let total=SendMessageW(hwnd,EM_GETLINECOUNT,0,0).max(1) as i32;let visible=((r.bottom-r.top)/18).max(1);let max_scroll=(total-visible).max(0);let track=(r.bottom-r.top).max(1);let thumb=((track*visible/total).max(24)).min(track);let first=SendMessageW(hwnd,EM_GETFIRSTVISIBLELINE,0,0) as i32;let thumb_top=if max_scroll==0{0}else{first*(track-thumb)/max_scroll};(r,total,visible,max_scroll,track,thumb,thumb_top)}else{(RECT::default(),1,1,0,1,1,0)};
        match msg {
            WM_MOUSEWHEEL|WM_MOUSEHWHEEL=>{let delta=((wp>>16) as u16) as i16 as i32;let ctrl=(wp&0x0008)!=0;let shift=(wp&0x0004)!=0;let mut cursor=POINT::default();GetCursorPos(&mut cursor);ScreenToClient(parent,&mut cursor);if cursor.y<TITLE_H{let a=APP.as_mut().unwrap();let(n,rem)=accumulate_wheel(a.tab_wheel_remainder,delta);a.tab_wheel_remainder=rem;if n!=0{let step=if msg==WM_MOUSEHWHEEL{n}else if shift{-n}else{-n};a.scroll=if step>=0{a.scroll.saturating_add(step as usize)}else{a.scroll.saturating_sub((-step) as usize)};InvalidateRect(parent,null(),1);}0}else if ctrl{0}else if msg==WM_MOUSEHWHEEL||shift{if !APP.as_ref().unwrap().word_wrap{let(n,rem)=accumulate_wheel(APP.as_ref().unwrap().wheel_remainder,delta);APP.as_mut().unwrap().wheel_remainder=rem;if n!=0{SendMessageW(hwnd,EM_LINESCROLL,(-n) as usize,(0) as isize);InvalidateRect(parent,null(),1);}}0}else{let a=APP.as_mut().unwrap();let(n,rem)=accumulate_wheel(a.wheel_remainder,delta);a.wheel_remainder=rem;if n!=0{SendMessageW(hwnd,EM_LINESCROLL,0,(-n*3) as isize);InvalidateRect(parent,null(),1);}0}}
            WM_LBUTTONDOWN=>{let x=(lp as u16 as i16) as i32;let y=((lp>>16) as u16 as i16) as i32;if x>=r.right-15&&max_scroll>0{let a=APP.as_mut().unwrap();if y>=thumb_top&&y<=thumb_top+thumb{a.dragging_scroll=true;a.drag_offset=y-thumb_top;SetCapture(hwnd);}else{let page=(visible-1).max(1);SendMessageW(hwnd,EM_LINESCROLL,0,if y<thumb_top{-(page as isize)}else{page as isize});InvalidateRect(parent,null(),1);}0}else{CallWindowProcW(old,hwnd,msg,wp,lp)}}
            WM_MOUSEMOVE=>{let dragging=APP.as_ref().map(|a|a.dragging_scroll).unwrap_or(false);if dragging{let y=((lp>>16) as u16 as i16) as i32;let offset=APP.as_ref().unwrap().drag_offset;let top=(y-offset).clamp(0,(track-thumb).max(0));let target=if track==thumb{0}else{top*max_scroll/(track-thumb)};let now=SendMessageW(hwnd,EM_GETFIRSTVISIBLELINE,0,0) as i32;SendMessageW(hwnd,EM_LINESCROLL,0,(target-now) as isize);InvalidateRect(parent,null(),1);0}else{CallWindowProcW(old,hwnd,msg,wp,lp)}}
            WM_LBUTTONUP=>{if APP.as_ref().map(|a|a.dragging_scroll).unwrap_or(false){APP.as_mut().unwrap().dragging_scroll=false;ReleaseCapture();InvalidateRect(parent,null(),1);0}else{CallWindowProcW(old,hwnd,msg,wp,lp)}}
            WM_CAPTURECHANGED=>{if let Some(a)=APP.as_mut(){a.dragging_scroll=false;}CallWindowProcW(old,hwnd,msg,wp,lp)}
            WM_SYSKEYDOWN=>{if wp as u32==VK_F4{request_exit(parent);0}else{CallWindowProcW(old,hwnd,msg,wp,lp)}}
            WM_KEYDOWN=>{if wp as i32==VK_ESCAPE{if let Some(a)=APP.as_mut(){a.pressed=None;}ReleaseCapture();return 0;}let ctrl=((GetKeyState(0x11) as u16)&0x8000)!=0;let shift=((GetKeyState(0x10) as u16)&0x8000)!=0;let repeat=(lp&0x4000_0000)!=0;if ctrl&&!repeat&&wp as u32==0x4e{PostMessageW(parent,WM_COMMAND,1001,0);return 0;}if ctrl&&!repeat&&wp as u32==0x57{if shift{request_exit(parent);}else{PostMessageW(parent,WM_COMMAND,1011,0);}return 0;}let result=CallWindowProcW(old,hwnd,msg,wp,lp);InvalidateRect(parent,null(),1);result}
            _=>CallWindowProcW(old,hwnd,msg,wp,lp)
        }
    }
    unsafe fn a_editor()->HWND{APP.as_ref().map(|a|a.editor).unwrap_or(null_mut())}
    #[link(name="user32")] extern "system" {fn IsZoomed(hwnd:HWND)->BOOL;}

    pub fn run(){unsafe{
        startup_trace("Process entered win32::run");
        SetProcessDpiAwarenessContext((-4isize) as *mut c_void);
        let inst=GetModuleHandleW(null());let class=wide("CustomNotepadNativeWindow");let wc=WNDCLASSW{style:CS_HREDRAW|CS_VREDRAW|CS_DBLCLKS,lpfnWndProc:Some(wndproc),cbClsExtra:0,cbWndExtra:0,hInstance:inst,hIcon:null_mut(),hCursor:null_mut(),hbrBackground:null_mut(),lpszMenuName:null(),lpszClassName:class.as_ptr()};if RegisterClassW(&wc)==0{let e=GetLastError();let message=wide(&format!("Could not register the application window (Win32 error {e})."));MessageBoxW(null_mut(),message.as_ptr(),wide("Custom Notepad startup error").as_ptr(),0x10);return;}
        let no_seed=std::env::args().any(|a|a=="--no-seed-tabs");let tabs=if no_seed{vec![new_doc("Untitled".into(),String::new(),None,false)]}else{initial_docs()};let active=tabs.len()-1;let visible=((1280-65-(1280-138-52))/78).max(1) as usize;let initial_scroll=active.saturating_sub(visible-1);
        APP=Some(App{hwnd:null_mut(),editor:null_mut(),scrollbar:null_mut(),edit_font:null_mut(),edit_brush:null_mut(),old_edit_proc:0,dragging_scroll:false,drag_offset:0,wheel_remainder:0,tab_wheel_remainder:0,tabs,active,status:String::new(),show_status:true,word_wrap:true,formatted:true,scroll:initial_scroll,loading:false,pressed:None,middle_pressed_tab:None});
        startup_trace("Creating main window");SetLastError(0);let mut hwnd=CreateWindowExW(0,class.as_ptr(),wide("Custom Notepad").as_ptr(),WS_POPUP|WS_THICKFRAME|WS_MINIMIZEBOX|WS_MAXIMIZEBOX|WS_SYSMENU|WS_VISIBLE,100,100,1280,760,null_mut(),null_mut(),inst,null_mut());if hwnd.is_null(){let e=GetLastError();startup_trace(&format!("Borderless main-window creation failed; Win32 error={e}; retrying with standard overlapped style"));SetLastError(0);hwnd=CreateWindowExW(0,class.as_ptr(),wide("Custom Notepad").as_ptr(),WS_OVERLAPPEDWINDOW|WS_VISIBLE,100,100,1280,760,null_mut(),null_mut(),inst,null_mut());if hwnd.is_null(){let fallback_error=GetLastError();startup_trace(&format!("Fallback main-window creation failed; Win32 error={fallback_error}"));let message=wide(&format!("Windows could not create the application window. Borderless error: {e}; fallback error: {fallback_error}. Please send custom-notepad-startup.log."));MessageBoxW(null_mut(),message.as_ptr(),wide("Custom Notepad startup error").as_ptr(),0x10);return;}startup_trace("Fallback standard window created successfully");}startup_trace("Main window created; showing it before editor initialization");ShowWindow(hwnd,SW_SHOW);UpdateWindow(hwnd);PostMessageW(hwnd,WM_APP_INIT_EDITOR,0,0);startup_trace("Entering Win32 message loop");
        let mut msg=MSG{hwnd:null_mut(),message:0,wParam:0,lParam:0,time:0,pt:POINT::default(),lPrivate:0};while GetMessageW(&mut msg,null_mut(),0,0)>0{TranslateMessage(&msg);DispatchMessageW(&msg);}
    }}
}

#[cfg(windows)] fn main(){win32::run();}
