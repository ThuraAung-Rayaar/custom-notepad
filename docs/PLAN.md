# PLAN.md — RustPad (Windows 11 Notepad Clone)

Create a folder, copy this into it as `PLAN.md`, then follow the **Session 0** steps. Next session, just paste the repo URL and say *"continue PLAN.md, start Phase 1"*.

---

```markdown
# PLAN.md — RustPad

## Project

Clone the look and behavior of Windows 11 Notepad in pure Rust.
Target: Windows 11, Win32 + RichEdit, single .exe, no webview/Electron.

## Reference screenshot

Tabs live IN the title bar. Active tab same color as editor body.
Each tab shows first line of content, truncated. Unsaved tabs show
a dot "•" on the right instead of an "x". Tabs shrink when many open.
Below title bar: File Edit View | formatting toolbar | right icons.
Editor: flat dark #272727, Consolas 11pt, monospace.
Status bar: Ln/Col | chars | Plain text | zoom | CRLF | UTF-8.

## Architecture decisions (final)

| Decision          | Choice                                              |
|-------------------|-----------------------------------------------------|
| UI framework      | Pure Win32 via `windows` crate 0.58+                |
| Text editing      | RichEdit via `Msftedit.dll`, class `RICHEDIT50W`    |
| Text mode         | TM_PLAINTEXT initially, TM_RICHTEXT in Phase 4     |
| Font              | Consolas 11pt (monospace)                           |
| Tab bar           | Owner-drawn GDI in custom titlebar                 |
| Title bar         | Custom WM_NCCALCSIZE + WM_NCHITTEST + DWM dark     |
| Persistence       | SQLite via `rusqlite` (bundled)                    |
| Unsaved titles    | First non-empty line, truncated to 80 chars        |
| Custom tab rename | Phase 3, stored in SQLite, overrides first-line    |
| Session restore   | Save all tabs + order + active index on close      |
| Color theme       | Dark only in Phase 1, light in Phase 5             |
| Build target      | x86_64-pc-windows-msvc, release, strip symbols    |
| Min Rust version  | 1.78 stable                                        |

## NOT doing

- GPUI / Iced / Slint / egui / Tauri / Electron
- WinUI 3 / XAML (painful from Rust)
- Syntax highlighting in Phase 1-3
- Copilot / feedback / account icons from MS version
- Binary patching of real Notepad.exe
- Cross-platform support (Phase 6+ maybe)

---

## Phase 0 — GitHub setup (do this first, ~30 min)

### 0.1 Create repo
1. `cargo new rustpad --bin`
2. Add deps in Cargo.toml (see below)
3. `git init`, create `.gitignore` (target/, .vs/, *.pdb)
4. Push to GitHub (private repo recommended)

### 0.2 Cargo.toml

```toml
[package]
name = "rustpad"
version = "0.1.0"
edition = "2021"

[dependencies]
windows = { version = "0.58", features = [
    "Win32_Foundation",
    "Win32_UI_WindowsAndMessaging",
    "Win32_UI_Controls",
    "Win32_UI_HiDpi",
    "Win32_Graphics_Gdi",
    "Win32_Graphics_Dwm",
    "Win32_UI_Shell",
    "Win32_System_LibraryLoader",
    "Win32_System_Com",
    "Win32_System_Ole",
    "Win32_UI_TextServices",
    "Win32_UI_Input_Ime",
    "Win32_UI_KeyboardAndMouseInput",
]}
rusqlite = { version = "0.32", features = ["bundled"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uuid = { version = "1", features = ["v4", "serde"] }
directories = "5"

[profile.release]
opt-level = "z"
lto = true
strip = true
panic = "abort"
```

### 0.3 Initial file layout

```
src/
  main.rs          -> WinMain, RegisterClassExW, CreateWindowExW, message loop
  app.rs           -> AppState { tabs: Vec<Tab>, active: usize, db: Database }
  tab.rs           -> Tab { id: Uuid, hwnd_richedit: HWND, content: String,
                            file_path: Option<PathBuf>, custom_title: Option<String>,
                            dirty: bool, line: usize, col: usize, chars: usize }
  ui/
    titlebar.rs    -> WM_NCCALCSIZE, WM_NCHITTEST, min/max/close buttons, drag
    tabbar.rs      -> owner-draw tabs, shrink, truncate, dot, + button, click-to-switch
    menubar.rs     -> File/Edit/View buttons, popup menus (WM_COMMAND)
    statusbar.rs   -> Ln/Col on EN_SELCHANGE, char count, file encoding
    theme.rs       -> dark colors, DWM dark mode, rounded corners
    dpi.rs         -> SetProcessDpiAwarenessContext, per-monitor v2
  editor/
    richedit.rs    -> load Msftedit.dll, CreateWindowExW("RICHEDIT50W"),
                      EM_SETTEXTMODE, EM_SETEVENTMASK, font, colors
    commands.rs    -> WM_COMMAND handlers: new/open/save/cut/copy/paste/undo/redo/find
  storage/
    database.rs    -> SQLite: documents table, settings table, session state
```

### 0.4 Windows API checklist for Phase 1

| Feature                  | API / Technique                                      |
|--------------------------|------------------------------------------------------|
| DPI awareness            | `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` |
| Dark titlebar            | `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE, TRUE)` |
| Rounded corners           | `DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND)` |
| Custom titlebar          | `WM_NCCALCSIZE` return rect without caption, `WM_NCHITTEST` for drag/caption |
| Min/Max/Close buttons    | Draw GDI in titlebar, `SC_MINIMIZE` / `SC_MAXIMIZE` / `WM_CLOSE` |
| RichEdit create           | `LoadLibraryW("Msftedit.dll")`, `CreateWindowExW(0, "RICHEDIT50W", ...)` |
| Plain text mode           | `SendMessageW(hwnd, EM_SETTEXTMODE, TM_PLAINTEXT | TM_MULTILEVELUNDO, 0)` |
| Event mask               | `SendMessageW(hwnd, EM_SETEVENTMASK, ENM_CHANGE | ENM_SELCHANGE, 0)` |
| Font                      | `SendMessageW(hwnd, EM_SETCHARFORMAT, SCF_ALL, cf)` with Consolas 11pt |
| Colors                    | `EM_SETCHARFORMAT` fore/back, `EM_SETBKGNDCOLOR` |
| Tab switch               | `ShowWindow(old, SW_HIDE)`, `ShowWindow(new, SW_SHOW)` |
| Status bar Ln/Col        | On `EN_SELCHANGE`, `EM_GETSEL`, `EM_LINEINDEX` |
| Char count               | `EM_GETTEXTLENGTHEX` with GTL_NUMCHARS |
| Popup menu               | `CreatePopupMenu`, `TrackPopupMenu`, `WM_COMMAND` |
| File dialogs             | `GetOpenFileNameW` / `GetSaveFileNameW` (comdlg32) |
| Dark menus               | `SetMenuInfo` with `MIM_APPLYTOSUBMENUS` + dark `MENUINFO` |
| Per-monitor DPI          | `WM_DPICHANGED` -> adjust font size, resize children |

---

## Phase 1 — MVP: Window + Tabs + RichEdit (Weekend)

Goal: Looks like the screenshot, tabs work, text edits, no persistence.

### Step 1.1: Window skeleton
- [ ] Create WinMain, register class, create overlapped window
- [ ] Set DPI aware, dark titlebar, rounded corners
- [ ] WM_NCCALCSIZE for custom titlebar (no default caption)
- [ ] WM_NCHITTEST: HTCAPTION for drag region, HTMINBUTTON/HTMAXBUTTON/HTCLOSE for buttons
- [ ] Draw 3 buttons (— □ X) in titlebar right, GDI
- [ ] Verify: window has no default titlebar, drag works, buttons work

### Step 1.2: Tab bar in titlebar
- [ ] Reserve left ~40px for app icon area
- [ ] Draw tab rectangles: active = editor bg (#272727), inactive = darker (#1C1C1C)
- [ ] Tab text: first line of content, truncated to tab width, ellipsis
- [ ] Unsaved dot: draw "•" in tab right area (or on hover show "x")
- [ ] Plus "+" button at right end of tabs
- [ ] Click on tab -> switch active, click "+" -> new tab, click "x"/dot -> close
- [ ] Tab shrink: compute available width, divide equally, min 72px, max 200px
- [ ] Reorder tabs via drag (Phase 2 if time-constrained)

### Step 1.3: RichEdit editor
- [ ] Load Msftedit.dll at startup
- [ ] Create 1 RichEdit child HWND per tab
- [ ] Set TM_PLAINTEXT, TM_MULTILEVELUNDO
- [ ] Set font Consolas 11pt, fore #CCCCCC, back #272727
- [ ] Set event mask ENM_CHANGE | ENM_SELCHANGE
- [ ] Place in client area below titlebar
- [ ] On tab switch: ShowWindow hide/show
- [ ] On new tab: create fresh RichEdit with empty content

### Step 1.4: Menu bar (File / Edit / View)
- [ ] Second row below titlebar, ~32px tall, same dark bg
- [ ] Buttons: File, Edit, View (click opens popup menu)
- [ ] Popup menus: New, Open, Save, Save As, Close Tab, Exit | Cut, Copy, Paste, Undo, Redo, Select All, Find | Word Wrap, Zoom In, Zoom Out, Zoom Reset, Dark/Light theme (Phase 5)
- [ ] Dark popup menu: MENUINFO with dark colors
- [ ] Wire WM_COMMAND to RichEdit messages (EM_UNDO, EM_COPY, EM_CUT, EM_PASTE, EM_SETSEL, EM_REPLACESEL)

### Step 1.5: Status bar
- [ ] Bottom bar ~24px, same dark bg
- [ ] Left: "Ln {line}, Col {col}" — update on EN_SELCHANGE
- [ ] Center-left: "{n} characters" — update on EN_CHANGE (debounced 200ms)
- [ ] Center: "Plain text"
- [ ] Right: "100%", "Windows (CRLF)", "UTF-8"
- [ ] Zoom: Ctrl+Scroll or Ctrl+= / Ctrl+- to change, update display

### Step 1.6: Dark theme
- [ ] All colors hardcoded in theme.rs
- [ ] Titlebar: #2C2C2C
- [ ] Tab bar bg: #2C2C2C
- [ ] Active tab: #27272C (matches editor)
- [ ] Inactive tab: #1C1C1C
- [ ] Menu bar: #272727
- [ ] Editor: #272727 bg, #CCCCCC fg
- [ ] Status bar: #272727
- [ ] Borders: none (flat), or 1px #383838 if needed
- [ ] Scrollbar: dark via `SetWindowTheme(hwnd, "DarkMode_Explorer", NULL)`

### Phase 1 acceptance
- [ ] Opens, looks like screenshot with 15 tabs (open 15 tabs manually)
- [ ] Tabs shrink, titles truncate, dots show
- [ ] Click tabs to switch, + to add, x to close
- [ ] Text edits, undo/redo works, selection works
- [ ] Status bar updates Ln/Col and char count
- [ ] Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+W / Ctrl+F work
- [ ] Dark theme everywhere, no light elements

---

## Phase 2 — Persistence + File I/O (Week 1-2)

### 2.1 SQLite database
- Location: `%LOCALAPPDATA%\RustPad\rustpad.db`
- Schema:
```sql
CREATE TABLE documents (
    id TEXT PRIMARY KEY,        -- uuid v4
    content TEXT NOT NULL DEFAULT '',
    file_path TEXT,             -- NULL if unsaved
    custom_title TEXT,          -- NULL = use first-line rule
    sort_order INTEGER NOT NULL,
    cursor_line INTEGER DEFAULT 0,
    cursor_col INTEGER DEFAULT 0,
    is_dirty BOOLEAN DEFAULT 1,
    created_at TEXT,
    updated_at TEXT
);
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT
);
CREATE TABLE session (
    active_document_id TEXT,
    zoom_level REAL DEFAULT 1.0
);
```

### 2.2 Save/restore session
- On EN_CHANGE: debounce 500ms, UPDATE content + is_dirty=1
- On EN_SELCHANGE: UPDATE cursor_line, cursor_col (debounced 1000ms)
- On WM_CLOSE: save all, save session, EXIT
- On startup: read all documents ordered by sort_order, create tabs

### 2.3 File operations
- Open: GetOpenFileNameW -> read file (detect UTF-8/UTF-16/CRLF/LF) -> set RichEdit text
- Save: if file_path exists -> write; else -> GetSaveFileNameW
- Save As: always show dialog
- File encoding detection: BOM check, else try UTF-8, fallback UTF-16LE
- Status bar shows actual detected encoding and line ending

### 2.4 Tab titles
- If custom_title set -> use it
- Else if file_path set -> use file name
- Else -> first non-empty line, max 80 chars, truncated with "..." at tab width

---

## Phase 3 — Customization (Week 2-3)

### 3.1 Custom tab rename
- Double-click tab title -> inline edit box or small dialog
- Enter new title -> store in custom_title column
- Right-click tab -> "Rename", "Pin", "Close Others", "Close All"
- Clear rename: right-click -> "Reset Title" -> custom_title = NULL

### 3.2 Pin tab
- Pin = move to front, show pin icon, prevent auto-close
- Pinned tabs stored with sort_order = negative

### 3.3 Search across unsaved notes
- Ctrl+Shift+F -> search dialog
- Search all documents in SQLite, show results grouped by tab
- Click result -> switch to that tab, select match

---

## Phase 4 — Polish (Week 3-4)

### 4.1 Drag-reorder tabs
- WM_LBUTTONDOWN on tab -> start drag
- Track mouse, compute target index, swap in Vec
- Update sort_order in DB

### 4.2 Tear-out tabs
- Drag tab outside window -> create new window, move RichEdit HWND
- Complex: needs window creation from WM_NCLBUTTONDOWN drag
- Defer to Phase 4.5 if difficult

### 4.3 Formatting toolbar (Markdown mode)
- Toggle in View menu: "Markdown Mode" -> TM_RICHTEXT
- Toolbar: H1 dropdown, list, B/I/S, link, table
- Works only in .md files

### 4.4 Zoom
- Ctrl+Scroll -> EM_SETZOOM
- Ctrl+= / Ctrl+- / Ctrl+0
- Display zoom % in status bar

### 4.5 Find & Replace
- Ctrl+F find, Ctrl+H replace
- Use RichEdit built-in EM_FINDTEXTW / EM_REPLACESEL
- Match case, whole word options

---

## Phase 5 — Light theme + Settings (Week 4-5)

- Light theme: white bg, black text, standard titlebar
- Settings dialog: default font, default encoding, autosave interval, theme
- About dialog

---

## Phase 6 — Optional (later)
- Syntax highlighting (tree-sitter or syntect)
- Split view / side-by-side tabs
- Export to PDF
- Plugin system
- Cross-platform via Slint (rewrite UI layer only)

---

## Session handoff protocol

At the end of each coding session, update this file:
1. Mark completed checkboxes [x]
2. Add notes on anything that didn't work as expected
3. List the exact next 3 tasks
4. Commit and push to GitHub

At the start of each new session:
1. Open this file
2. Read "next 3 tasks" from last session
3. Verify build: `cargo build --release`
4. Continue from where left off

---

## Quick reference

| Task                     | Command                                      |
|--------------------------|----------------------------------------------|
| Build                    | `cargo build --release`                      |
| Run                      | `cargo run --release`                        |
| Build + run              | `cargo run --release`                        |
| Check all warnings       | `cargo clippy`                               |
| Database location        | `%LOCALAPPDATA%\RustPad\rustpad.db`          |
| RichEdit DLL             | `C:\Windows\System32\Msftedit.dll`           |
| RichEdit class name      | `RICHEDIT50W`                                |
| Dark titlebar attr       | `DWMWA_USE_IMMERSIVE_DARK_MODE = 20`         |
| Rounded corners attr     | `DWMWA_WINDOW_CORNER_PREFERENCE = 33`        |
| Min tab width (px)       | 72                                           |
| Max tab width (px)       | 200                                          |
| Title max chars          | 80                                           |
| Save debounce (ms)       | 500                                          |
| Cursor save debounce     | 1000                                         |

---

## Color palette (Dark theme)

| Element          | Hex       |
|------------------|-----------|
| Titlebar bg      | #2C2C2C   |
| Tab bar bg       | #2C2C2C   |
| Active tab bg    | #272727   |
| Inactive tab bg  | #1C1C1C   |
| Menu bar bg      | #272727   |
| Editor bg        | #272727   |
| Editor fg        | #CCCCCC   |
| Status bar bg    | #272727   |
| Status bar fg    | #808080   |
| Tab text active  | #FFFFFF   |
| Tab text inactive| #999999   |
| Tab dot unsaved  | #CCCCCC   |
| Border / divider | #383838   |
| Selection bg     | #264F78   |
| Scrollbar        | #3A3A3A   |
```

---

## What to do right now (Session 0)

```
1. mkdir rustpad && cd rustpad
2. Copy this PLAN.md into the folder
3. cargo init --name rustpad
4. Paste the Cargo.toml from Phase 0.2
5. cargo build  (verify it compiles with zero code)
6. git init && add . && commit -m "init"
7. Create GitHub private repo, push
8. Next session: paste repo URL + say "continue PLAN.md, start Phase 1 Step 1.1"
```

The document is self-contained. **Every API call, every color hex value, every schema, every checkbox list is in there.** Nothing depends on chat history.

Start whenever you're ready — I'll build Phase 1 Step 1.1 with you.
