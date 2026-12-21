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
        fn SetFocus(hwnd: HWND) -> HWND; fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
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
    #[link(name="kernel32")] extern "system" { fn GetModuleHandleW(name: *const u16) -> HINSTANCE; fn LoadLibraryW(name: *const u16) -> HINSTANCE; fn GetLastError() -> DWORD; }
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

    const CS_HREDRAW: UINT=0x0002; const CS_VREDRAW: UINT=0x0001; const WS_POPUP: DWORD=0x80000000;
    const WS_THICKFRAME: DWORD=0x00040000; const WS_MINIMIZEBOX: DWORD=0x00020000; const WS_MAXIMIZEBOX: DWORD=0x00010000; const WS_SYSMENU: DWORD=0x00080000;
    const WS_CHILD: DWORD=0x40000000; const WS_VISIBLE: DWORD=0x10000000; const WS_VSCROLL: DWORD=0x00200000; const WS_HSCROLL: DWORD=0x00100000;
    const ES_MULTILINE: DWORD=0x0004; const ES_AUTOVSCROLL: DWORD=0x0040; const ES_AUTOHSCROLL: DWORD=0x0080;
    const WM_CREATE: UINT=0x0001; const WM_SIZE: UINT=0x0005; const WM_SETFOCUS: UINT=0x0007; const WM_CLOSE: UINT=0x0010; const WM_DESTROY: UINT=0x0002;
    const WM_PAINT: UINT=0x000F; const WM_COMMAND: UINT=0x0111; const WM_LBUTTONUP: UINT=0x0202; const WM_LBUTTONDOWN: UINT=0x0201; const WM_MOUSEMOVE: UINT=0x0200; const WM_MOUSEWHEEL: UINT=0x020A; const WM_NCHITTEST: UINT=0x0084; const WM_GETMINMAXINFO: UINT=0x0024; const WM_CTLCOLOREDIT: UINT=0x0133;
    const WM_KEYDOWN: UINT=0x0100; const WM_KEYUP: UINT=0x0101; const WM_CAPTURECHANGED: UINT=0x0215; const EN_CHANGE: usize=0x0300; const EM_GETSEL: UINT=0x00B0; const EM_EXGETSEL: UINT=0x0434; const EM_LINEFROMCHAR: UINT=0x00C9; const EM_LINEINDEX: UINT=0x00BB; const EM_SETSEL: UINT=0x00B1; const WM_SETFONT: UINT=0x0030;
    const EM_SETRECT: UINT=0x00B3; const EM_LINESCROLL: UINT=0x00B6; const EM_SETTARGETDEVICE: UINT=0x0448; const EM_GETLINECOUNT: UINT=0x00BA; const EM_GETFIRSTVISIBLELINE: UINT=0x00CE; const EM_SETBKGNDCOLOR: UINT=0x0443; const EM_SETTEXTMODE: UINT=0x0459; const TM_PLAINTEXT: WPARAM=1;
    const WM_USER: UINT=0x0400; const EM_GETSCROLLPOS: UINT=WM_USER+221; const EM_SETSCROLLPOS: UINT=WM_USER+222;
    const GWLP_WNDPROC:i32=-4; const NULL_BRUSH:i32=5; const MONITOR_DEFAULTTONEAREST:DWORD=2; const VK_PRIOR:u32=0x21; const VK_NEXT:u32=0x22; const SB_VERT:i32=1;
    const MIIMAX:u32=0x0002|0x0001; const SIF_ALL:UINT=0x17; const EM_SETMARGINS:UINT=0x00D3; const EC_LEFTMARGIN:WPARAM=1; const EC_RIGHTMARGIN:WPARAM=2;
    const SW_SHOW: i32=5; const SW_MINIMIZE: i32=6; const SW_MAXIMIZE: i32=3; const SW_RESTORE: i32=9;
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

    #[derive(Clone)] struct Doc { title:String, text:String, path:Option<PathBuf>, dirty:bool }
    struct App { hwnd:HWND, editor:HWND, scrollbar:HWND, edit_font:HFONT, edit_brush:HBRUSH, old_edit_proc:isize, dragging_scroll:bool, drag_offset:i32, wheel_remainder:i32, tabs:Vec<Doc>, active:usize, status:String, show_status:bool, word_wrap:bool, formatted:bool, scroll:usize }
    static mut APP: Option<App> = None;

    fn initial_docs() -> Vec<Doc> {
        let labels=["-datab",".NET tr","AI Skil","promp","Most c","google","need t","the FR","FDR fo","DEC-0'","check","1 know","after e","Your c"];
        let mut v=labels.iter().map(|s| Doc{title:(*s).into(),text:String::new(),path:None,dirty:true}).collect::<Vec<_>>();
        v.push(Doc{title:"Untitled".into(),text:String::new(),path:None,dirty:false});v
    }
    fn update_document() {
        unsafe {
            if let Some(a)=APP.as_mut() { if a.editor.is_null(){return;} let len=GetWindowTextLengthW(a.editor);let mut b=vec![0u16;(len+1) as usize];GetWindowTextW(a.editor,b.as_mut_ptr(),len+1);let value=String::from_utf16_lossy(&b[..len as usize]);let doc=&mut a.tabs[a.active];doc.text=value;doc.dirty=true;if doc.path.is_none(){let line=doc.text.lines().next().unwrap_or("Untitled");doc.title=line.chars().take(6).collect();} }
        }
    }
    fn layout(hwnd:HWND) {
        unsafe { let mut r=RECT::default();GetClientRect(hwnd,&mut r);if let Some(a)=APP.as_mut(){if !a.editor.is_null(){MoveWindow(a.editor,0,TITLE_H+TOOL_H,r.right,r.bottom-TITLE_H-TOOL_H-if a.show_status{28}else{0},1);SendMessageW(a.editor,EM_SETMARGINS,EC_LEFTMARGIN|EC_RIGHTMARGIN,((18u32<<16)|18) as isize);let mut inset=RECT{left:18,top:16,right:(r.right-18).max(18),bottom:(r.bottom-(if a.show_status{28}else{0})-12).max(16)};SendMessageW(a.editor,EM_SETRECT,0,&mut inset as *mut RECT as isize);}} }
    }
    unsafe fn paint(hwnd:HWND) {
        let mut ps=PAINTSTRUCT{hdc:null_mut(),fErase:0,rcPaint:RECT::default(),fRestore:0,fIncUpdate:0,rgbReserved:[0;32]}; let dc=BeginPaint(hwnd,&mut ps);let original_brush=SelectObject(dc,GetStockObject(NULL_BRUSH));let mut r=RECT::default();GetClientRect(hwnd,&mut r);let width=r.right;
        SetBkMode(dc,1); fill(dc,0,0,width,r.bottom,rgb(39,39,39)); fill(dc,0,0,width,TITLE_H,rgb(28,28,28)); fill(dc,0,TITLE_H,width,TOOL_H,rgb(39,39,39));
        // App page icon, tab scroll controls, and a titlebar tab for each open document.
        box_rect(dc,13,10,13,16,rgb(70,190,220));line(dc,16,15,23,15,rgb(70,190,220),1);line(dc,16,19,23,19,rgb(70,190,220),1);
        let start_x=65; let caption_x=width-138; let tab_end=caption_x-52; let tab_width=78; let visible=((tab_end-start_x)/tab_width).max(1) as usize;
        if let Some(a)=APP.as_ref(){
            for (i,d) in a.tabs.iter().enumerate().skip(a.scroll).take(visible){let x=start_x+(i-a.scroll) as i32*tab_width;if i==a.active{fill(dc,x,2,tab_width,TITLE_H-2,rgb(39,39,39));}
                text(dc,&d.title,x+7,7,52,21,if i==a.active{rgb(245,245,245)}else{rgb(160,160,160)},12,false);
                if i==a.active{line(dc,x+61,15,x+67,21,rgb(210,210,210),1);line(dc,x+67,15,x+61,21,rgb(210,210,210),1);}else if d.dirty{let p=CreatePen(0,1,rgb(160,160,160));let old=SelectObject(dc,p);Ellipse(dc,x+64,15,x+69,20);SelectObject(dc,old);DeleteObject(p);}
                line(dc,x+tab_width-1,9,x+tab_width-1,27,rgb(55,55,55),1);
            }
        }
        // Tab scrolling/new-tab controls and native window commands share the tab row.
        line(dc,tab_end+7,13,tab_end+12,18,rgb(205,205,205),1);line(dc,tab_end+12,18,tab_end+7,23,rgb(205,205,205),1);
        let plus_x=tab_end+24;line(dc,plus_x+5,18,plus_x+17,18,rgb(220,220,220),1);line(dc,plus_x+11,12,plus_x+11,24,rgb(220,220,220),1);
        line(dc,caption_x+16,18,caption_x+30,18,rgb(220,220,220),1);
        box_rect(dc,caption_x+61,11,12,12,rgb(220,220,220));
        line(dc,width-29,12,width-17,24,rgb(220,220,220),1);line(dc,width-17,12,width-29,24,rgb(220,220,220),1);
        // Main menu and toolbar row.
        text(dc,"File",12,TITLE_H+7,35,22,rgb(238,238,238),14,false);text(dc,"Edit",58,TITLE_H+7,35,22,rgb(238,238,238),14,false);text(dc,"View",105,TITLE_H+7,42,22,rgb(238,238,238),14,false);
        text(dc,"H1",width/2-190,TITLE_H+7,24,22,rgb(238,238,238),13,false);line(dc,width/2-157,TITLE_H+14,width/2-153,TITLE_H+18,rgb(210,210,210),1);line(dc,width/2-153,TITLE_H+18,width/2-149,TITLE_H+14,rgb(210,210,210),1);
        // List glyph
        for y in [TITLE_H+10,TITLE_H+16,TITLE_H+22]{line(dc,width/2-126,y,width/2-124,y,rgb(220,220,220),2);line(dc,width/2-119,y,width/2-105,y,rgb(220,220,220),1);}
        text(dc,"B",width/2-80,TITLE_H+5,18,25,rgb(240,240,240),16,true);text(dc,"I",width/2-52,TITLE_H+5,18,25,rgb(240,240,240),16,false);text(dc,"S",width/2-24,TITLE_H+5,18,25,rgb(240,240,240),16,false);line(dc,width/2-25,TITLE_H+17,width/2-11,TITLE_H+17,rgb(220,220,220),1);
        // Link, table, clear formatting, and utilities are vector strokes, no symbol-font dependency.
        box_rect(dc,width/2+9,TITLE_H+11,10,8,rgb(220,220,220));box_rect(dc,width/2+17,TITLE_H+15,10,8,rgb(220,220,220));
        for n in 0..4{line(dc,width/2+49+n*5,TITLE_H+10,width/2+49+n*5,TITLE_H+25,rgb(220,220,220),1);line(dc,width/2+49,TITLE_H+10+n*5,width/2+64,TITLE_H+10+n*5,rgb(220,220,220),1);}
        text(dc,"A",width/2+78,TITLE_H+7,13,20,rgb(220,220,220),13,false);text(dc,"b",width/2+91,TITLE_H+10,13,18,rgb(220,220,220),11,false);line(dc,width/2+77,TITLE_H+26,width/2+102,TITLE_H+7,rgb(220,220,220),1);
        let rx=width-180; // sparkle pen, megaphone, profile, settings
        line(dc,rx+4,TITLE_H+11,rx+4,TITLE_H+23,rgb(220,220,220),1);line(dc,rx-2,TITLE_H+17,rx+10,TITLE_H+17,rgb(220,220,220),1);line(dc,rx+13,TITLE_H+19,rx+23,TITLE_H+9,rgb(220,220,220),2);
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
    unsafe fn save_active(hwnd:HWND,save_as:bool){update_document();let active=APP.as_ref().unwrap().active;let existing=APP.as_ref().unwrap().tabs[active].path.clone();let path=if save_as||existing.is_none(){choose_file(hwnd,true)}else{existing};if let Some(path)=path{let data=APP.as_ref().unwrap().tabs[active].text.clone();match fs::write(&path,data){Ok(())=>{let a=APP.as_mut().unwrap();a.tabs[a.active].title=path.file_name().and_then(|p|p.to_str()).unwrap_or("Document").into();a.tabs[a.active].path=Some(path);a.tabs[a.active].dirty=false;a.status="File saved".into();},Err(e)=>APP.as_mut().unwrap().status=format!("Could not save: {e}")};InvalidateRect(hwnd,null(),1);}}
    unsafe fn open_file(hwnd:HWND){if let Some(path)=choose_file(hwnd,false){match fs::read_to_string(&path){Ok(value)=>{let a=APP.as_mut().unwrap();let title=path.file_name().and_then(|p|p.to_str()).unwrap_or("Document").to_string();a.tabs.push(Doc{title,text:value.clone(),path:Some(path),dirty:false});a.active=a.tabs.len()-1;SetWindowTextW(a.editor,wide(&value).as_ptr());a.status="File opened".into();},Err(e)=>APP.as_mut().unwrap().status=format!("Could not open: {e}")};InvalidateRect(hwnd,null(),1);}}

    unsafe extern "system" fn wndproc(hwnd:HWND,msg:UINT,wp:WPARAM,lp:LPARAM)->LRESULT {
        match msg {
            WM_GETMINMAXINFO=>{let info=&mut *(lp as *mut MINMAXINFO);let monitor=MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST);let mut mi=MONITORINFO{cbSize:size_of::<MONITORINFO>() as u32,rcMonitor:RECT::default(),rcWork:RECT::default(),dwFlags:0};if !monitor.is_null()&&GetMonitorInfoW(monitor,&mut mi)!=0{info.ptMaxPosition=POINT{x:mi.rcWork.left-mi.rcMonitor.left,y:mi.rcWork.top-mi.rcMonitor.top};info.ptMaxSize=POINT{x:mi.rcWork.right-mi.rcWork.left,y:mi.rcWork.bottom-mi.rcWork.top};}0}
            WM_CREATE=>{
                startup_trace("WM_CREATE entered");
                let rich_edit_module=LoadLibraryW(wide("Msftedit.dll").as_ptr());
                let mut editor=if !rich_edit_module.is_null(){CreateWindowExW(0,wide("RICHEDIT50W").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_VISIBLE|ES_MULTILINE|ES_AUTOVSCROLL,0,TITLE_H+TOOL_H,800,500,hwnd,EDIT_ID as HMENU,GetModuleHandleW(null()),null_mut())}else{null_mut()};
                if editor.is_null(){editor=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_VISIBLE|WS_VSCROLL|ES_MULTILINE|ES_AUTOVSCROLL|ES_AUTOHSCROLL,0,TITLE_H+TOOL_H,800,500,hwnd,EDIT_ID as HMENU,GetModuleHandleW(null()),null_mut());}
                if editor.is_null(){startup_trace("Both RichEdit50W and EDIT control creation failed");return -1;}
                startup_trace(if rich_edit_module.is_null(){"Created fallback EDIT control"}else{"Created RichEdit50W control"});
                startup_trace("Applying RichEdit target device and background");if !rich_edit_module.is_null(){SendMessageW(editor,EM_SETTARGETDEVICE,0,0);SendMessageW(editor,EM_SETBKGNDCOLOR,0,COLOR_EDIT_BG as isize);}
                startup_trace("Creating and assigning editor font");let face=wide("Consolas");let font=CreateFontW(-15,0,0,0,400,0,0,0,1,0,0,5,0,face.as_ptr());SendMessageW(editor,WM_SETFONT,font as usize,1);
                startup_trace("Installing editor message subclass");let old_proc=SetWindowLongPtrW(editor,GWLP_WNDPROC,editor_proc as *const () as isize);
                startup_trace("Recording editor handles");if let Some(a)=APP.as_mut(){a.hwnd=hwnd;a.editor=editor;a.old_edit_proc=old_proc;a.edit_font=font;a.edit_brush=CreateSolidBrush(COLOR_EDIT_BG);}
                startup_trace("Applying DWM attributes");let dark: i32=1;DwmSetWindowAttribute(hwnd,20,&dark as *const _ as *const c_void,size_of::<i32>() as u32);
                let rounded: i32=2;DwmSetWindowAttribute(hwnd,33,&rounded as *const _ as *const c_void,size_of::<i32>() as u32);
                startup_trace("Laying out initial window");layout(hwnd);startup_trace("WM_CREATE completed");0
            }
            WM_SIZE=>{layout(hwnd);InvalidateRect(hwnd,null(),1);0}
            WM_PAINT=>{paint(hwnd);0}
            WM_CTLCOLOREDIT=>{SetTextColor(wp as HDC,COLOR_TEXT);SetBkColor(wp as HDC,COLOR_EDIT_BG);APP.as_ref().map(|a|a.edit_brush).unwrap_or(null_mut()) as LRESULT}
            WM_COMMAND=>{
                let id=(wp&0xffff) as u32;let code=((wp>>16)&0xffff) as usize;
                if id as usize==EDIT_ID&&code==EN_CHANGE{update_document();InvalidateRect(hwnd,null(),1);return 0;}
                match id{
                    1001=>{let a=APP.as_mut().unwrap();a.tabs.push(Doc{title:"Untitled".into(),text:String::new(),path:None,dirty:false});a.active=a.tabs.len()-1;SetWindowTextW(a.editor,wide("").as_ptr());SetFocus(a.editor);InvalidateRect(hwnd,null(),1);}
                    1004=>open_file(hwnd),1006=>save_active(hwnd,false),1007=>save_active(hwnd,true),
                    1011=>{let a=APP.as_mut().unwrap();if a.tabs[a.active].dirty{a.status="Save this tab before closing".into();}else if a.tabs.len()>1{a.tabs.remove(a.active);a.active=a.active.min(a.tabs.len()-1);SetWindowTextW(a.editor,wide(&a.tabs[a.active].text).as_ptr());}else{SetWindowTextW(a.editor,wide("").as_ptr());a.tabs[0]=Doc{title:"Untitled".into(),text:String::new(),path:None,dirty:false};}InvalidateRect(hwnd,null(),1);}
                    1013=>{PostMessageW(hwnd,WM_CLOSE,0,0);},
                    1202=>{let a=APP.as_mut().unwrap();a.show_status=!a.show_status;layout(hwnd);InvalidateRect(hwnd,null(),1);}
                    1203=>{let a=APP.as_mut().unwrap();a.word_wrap=!a.word_wrap;SendMessageW(a.editor,EM_SETTARGETDEVICE,0,if a.word_wrap{0}else{1});layout(hwnd);InvalidateRect(hwnd,null(),1);}
                    1104=>{SendMessageW(a_editor(),0x0302,0,0);},
                    _=>{let a=APP.as_mut().unwrap();a.status="This menu command is a visual shell in the current native-window phase".into();InvalidateRect(hwnd,null(),1);}
                }0
            }
            WM_LBUTTONUP=>{
                let x=(lp as u16 as i16) as i32;let y=((lp>>16) as u16 as i16) as i32;let mut r=RECT::default();GetClientRect(hwnd,&mut r);let w=r.right;
                if y<TITLE_H {
                    if x>=w-46{ShowWindowAsync(hwnd,SW_MINIMIZE);return 0;}if x>=w-92{let max=IsZoomed(hwnd)!=0;ShowWindowAsync(hwnd,if max{SW_RESTORE}else{SW_MAXIMIZE});return 0;}if x>=w-138{PostMessageW(hwnd,WM_CLOSE,0,0);return 0;}
                    let start_x=65;let tab_end=w-138-52;let tw=78;let visible=((tab_end-start_x)/tw).max(1) as usize;
                    if x>=43&&x<65{let a=APP.as_mut().unwrap();a.scroll=a.scroll.saturating_sub(1);InvalidateRect(hwnd,null(),1);return 0;}
                    if x>=start_x&&x<tab_end{let a=APP.as_mut().unwrap();let local=((x-start_x)/tw) as usize;let actual=a.scroll+local;if actual<a.tabs.len(){if x-start_x-(local as i32*tw)>60&&actual==a.active{if a.tabs[actual].dirty{a.status="Save this tab before closing".into();}else if a.tabs.len()>1{a.tabs.remove(actual);a.active=a.active.min(a.tabs.len()-1);SetWindowTextW(a.editor,wide(&a.tabs[a.active].text).as_ptr());}}else{a.active=actual;SetWindowTextW(a.editor,wide(&a.tabs[a.active].text).as_ptr());SetFocus(a.editor);}InvalidateRect(hwnd,null(),1);return 0;} }
                    if x>=tab_end&&x<tab_end+24{let a=APP.as_mut().unwrap();if a.scroll+visible<a.tabs.len(){a.scroll+=1;}InvalidateRect(hwnd,null(),1);return 0;}
                    if x>=tab_end+24&&x<w-138{let a=APP.as_mut().unwrap();a.tabs.push(Doc{title:"Untitled".into(),text:String::new(),path:None,dirty:false});a.active=a.tabs.len()-1;SetWindowTextW(a.editor,wide("").as_ptr());InvalidateRect(hwnd,null(),1);return 0;}
                }else if y<TITLE_H+TOOL_H{
                    let menu=if x<48{Some(create_file_menu())}else if x<93{Some(create_edit_menu())}else if x<150{Some(create_view_menu())}else{None};if let Some(m)=menu{popup(hwnd,m);return 0;}
                }
                0
            }
            WM_KEYDOWN=>{
                let ctrl=((GetKeyState(0x11) as u16)&0x8000)!=0;
                if ctrl {match wp as u32{0x4e=>{PostMessageW(hwnd,WM_COMMAND,1001,0);return 0;},0x4f=>{PostMessageW(hwnd,WM_COMMAND,1004,0);return 0;},0x53=>{PostMessageW(hwnd,WM_COMMAND,1006,0);return 0;},0x57=>{PostMessageW(hwnd,WM_COMMAND,1011,0);return 0;},_=>{}}}
                DefWindowProcW(hwnd,msg,wp,lp)
            }
            WM_NCHITTEST=>{
                let sx=(lp as u16 as i16) as i32;let sy=((lp>>16) as u16 as i16) as i32;let mut p=POINT{x:sx,y:sy};ScreenToClient(hwnd,&mut p);let mut r=RECT::default();GetClientRect(hwnd,&mut r);let e=6;
                if p.x<e&&p.y<e{return HTTOPLEFT;}if p.x>=r.right-e&&p.y<e{return HTTOPRIGHT;}if p.x<e&&p.y>=r.bottom-e{return HTBOTTOMLEFT;}if p.x>=r.right-e&&p.y>=r.bottom-e{return HTBOTTOMRIGHT;}if p.y<e{return HTTOP;}if p.y>=r.bottom-e{return HTBOTTOM;}if p.x<e{return HTLEFT;}if p.x>=r.right-e{return HTRIGHT;}
                if p.y<TITLE_H {let caption_start=r.right-138;let tab_end=caption_start-52;let visible=((tab_end-65)/78).max(1) as usize;let count=APP.as_ref().map(|a|a.tabs.len().saturating_sub(a.scroll).min(visible)).unwrap_or(0) as i32;let tabs_right=65+count*78;if p.x>=caption_start||p.x<65||(p.x>=43&&p.x<65)||(p.x>=tab_end&&p.x<caption_start)||(p.x>=65&&p.x<tabs_right){return HTCLIENT;}return HTCAPTION;}HTCLIENT
            }
            WM_CLOSE=>{let dirty=APP.as_ref().map(|a|a.tabs.iter().any(|d|d.dirty)).unwrap_or(false);if dirty{let answer=MessageBoxW(hwnd,wide("Some tabs have unsaved changes. Exit anyway?").as_ptr(),wide("Custom Notepad").as_ptr(),MB_YESNO|MB_ICONQUESTION);if answer!=IDYES{return 0;}}DefWindowProcW(hwnd,msg,wp,lp)}
            WM_DESTROY=>{if let Some(a)=APP.as_ref(){if !a.edit_font.is_null(){DeleteObject(a.edit_font);}if !a.edit_brush.is_null(){DeleteObject(a.edit_brush);}}PostQuitMessage(0);0}
            _=>DefWindowProcW(hwnd,msg,wp,lp)
        }
    }
    const WM_MOUSELEAVE:UINT=0x02A3; const WHEEL_DELTA:i32=120;
    unsafe extern "system" fn editor_proc(hwnd:HWND,msg:UINT,wp:WPARAM,lp:LPARAM)->LRESULT {
        let (parent,old) = APP.as_ref().map(|a|(a.hwnd,a.old_edit_proc)).unwrap_or((null_mut(),0));
        let mut r=RECT::default();GetClientRect(hwnd,&mut r);let total=SendMessageW(hwnd,EM_GETLINECOUNT,0,0).max(1) as i32;let visible=((r.bottom-r.top)/18).max(1);let max_scroll=(total-visible).max(0);let track=(r.bottom-r.top).max(1);let thumb=((track*visible/total).max(24)).min(track);let first=SendMessageW(hwnd,EM_GETFIRSTVISIBLELINE,0,0) as i32;let thumb_top=if max_scroll==0{0}else{first*(track-thumb)/max_scroll};
        match msg {
            WM_MOUSEWHEEL=>{let delta=((wp>>16) as u16 as i16) as i32;let a=APP.as_mut().unwrap();a.wheel_remainder+=delta;let notches=a.wheel_remainder/WHEEL_DELTA;a.wheel_remainder%=WHEEL_DELTA;if notches!=0{SendMessageW(hwnd,EM_LINESCROLL,0,(-notches*3) as isize);InvalidateRect(parent,null(),1);}0}
            WM_LBUTTONDOWN=>{let x=(lp as u16 as i16) as i32;let y=((lp>>16) as u16 as i16) as i32;if x>=r.right-15&&max_scroll>0{let a=APP.as_mut().unwrap();if y>=thumb_top&&y<=thumb_top+thumb{a.dragging_scroll=true;a.drag_offset=y-thumb_top;SetCapture(hwnd);}else{let page=(visible-1).max(1);SendMessageW(hwnd,EM_LINESCROLL,0,if y<thumb_top{-(page as isize)}else{page as isize});InvalidateRect(parent,null(),1);}0}else{CallWindowProcW(old,hwnd,msg,wp,lp)}}
            WM_MOUSEMOVE=>{let dragging=APP.as_ref().map(|a|a.dragging_scroll).unwrap_or(false);if dragging{let y=((lp>>16) as u16 as i16) as i32;let offset=APP.as_ref().unwrap().drag_offset;let top=(y-offset).clamp(0,(track-thumb).max(0));let target=if track==thumb{0}else{top*max_scroll/(track-thumb)};let now=SendMessageW(hwnd,EM_GETFIRSTVISIBLELINE,0,0) as i32;SendMessageW(hwnd,EM_LINESCROLL,0,(target-now) as isize);InvalidateRect(parent,null(),1);0}else{CallWindowProcW(old,hwnd,msg,wp,lp)}}
            WM_LBUTTONUP=>{if APP.as_ref().map(|a|a.dragging_scroll).unwrap_or(false){APP.as_mut().unwrap().dragging_scroll=false;ReleaseCapture();InvalidateRect(parent,null(),1);0}else{CallWindowProcW(old,hwnd,msg,wp,lp)}}
            WM_CAPTURECHANGED=>{if let Some(a)=APP.as_mut(){a.dragging_scroll=false;}CallWindowProcW(old,hwnd,msg,wp,lp)}
            WM_KEYDOWN=>{let result=CallWindowProcW(old,hwnd,msg,wp,lp);InvalidateRect(parent,null(),1);result}
            _=>CallWindowProcW(old,hwnd,msg,wp,lp)
        }
    }
    unsafe fn a_editor()->HWND{APP.as_ref().map(|a|a.editor).unwrap_or(null_mut())}
    #[link(name="user32")] extern "system" {fn IsZoomed(hwnd:HWND)->BOOL;}

    pub fn run(){unsafe{
        let entry_message=wide("ENTRY CHECK: Custom Notepad.exe has started and reached Rust main(). Click OK to continue launching the application window.");
        MessageBoxW(null_mut(),entry_message.as_ptr(),wide("Custom Notepad — Entry Check").as_ptr(),0x40);
        startup_trace("Process entered win32::run; entry-check dialog was acknowledged");
        SetProcessDpiAwarenessContext((-4isize) as *mut c_void);
        let inst=GetModuleHandleW(null());let class=wide("CustomNotepadNativeWindow");let wc=WNDCLASSW{style:CS_HREDRAW|CS_VREDRAW,lpfnWndProc:Some(wndproc),cbClsExtra:0,cbWndExtra:0,hInstance:inst,hIcon:null_mut(),hCursor:null_mut(),hbrBackground:null_mut(),lpszMenuName:null(),lpszClassName:class.as_ptr()};if RegisterClassW(&wc)==0{let e=GetLastError();let message=wide(&format!("Could not register the application window (Win32 error {e})."));MessageBoxW(null_mut(),message.as_ptr(),wide("Custom Notepad startup error").as_ptr(),0x10);return;}
        let no_seed=std::env::args().any(|a|a=="--no-seed-tabs");let tabs=if no_seed{vec![Doc{title:"Untitled".into(),text:String::new(),path:None,dirty:false}]}else{initial_docs()};let active=tabs.len()-1;
        APP=Some(App{hwnd:null_mut(),editor:null_mut(),scrollbar:null_mut(),edit_font:null_mut(),edit_brush:null_mut(),old_edit_proc:0,dragging_scroll:false,drag_offset:0,wheel_remainder:0,tabs,active,status:String::new(),show_status:true,word_wrap:true,formatted:true,scroll:0});
        startup_trace("Creating main window");let hwnd=CreateWindowExW(0,class.as_ptr(),wide("Custom Notepad").as_ptr(),WS_POPUP|WS_THICKFRAME|WS_MINIMIZEBOX|WS_MAXIMIZEBOX|WS_SYSMENU|WS_VISIBLE,100,100,1280,760,null_mut(),null_mut(),inst,null_mut());if hwnd.is_null(){let e=GetLastError();let message=wide(&format!("Could not create the application window (Win32 error {e})."));MessageBoxW(null_mut(),message.as_ptr(),wide("Custom Notepad startup error").as_ptr(),0x10);return;}startup_trace("Main window created; showing window");ShowWindow(hwnd,SW_SHOW);UpdateWindow(hwnd);SetFocus(APP.as_ref().unwrap().editor);startup_trace("Entering Win32 message loop");
        let mut msg=MSG{hwnd:null_mut(),message:0,wParam:0,lParam:0,time:0,pt:POINT::default(),lPrivate:0};while GetMessageW(&mut msg,null_mut(),0,0)>0{TranslateMessage(&msg);DispatchMessageW(&msg);}
    }}
}

#[cfg(windows)] fn main(){win32::run();}
