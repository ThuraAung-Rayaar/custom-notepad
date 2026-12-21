# Rust Notepad Clone - Implementation Plan

## Project

Build `custom-notepad`, a Windows 11 Notepad-inspired, Rust-only editor with
additional personal-use features. The project should resemble the Windows 11
Notepad interface but must not depend on copying private Microsoft binaries or
implementation details.

The repository README establishes these goals:

- Rust is the required primary implementation language.
- Windows 11 is the initial platform.
- The application is a standalone editor.
- Contributors may add features in branches.

This plan consolidates the original detailed implementation plan with the
cautions and recovery requirements identified during planning.

## Reference behavior

- Tabs live in the title bar when practical.
- The active tab uses the editor background color.
- Tab titles use the first non-empty line for unsaved documents and the file
  name for saved documents.
- Unsaved tabs show a dot instead of an `x`.
- Tabs shrink and truncate their titles as the tab count grows.
- The interface includes File, Edit, and View controls and a status bar.
- The status bar shows line/column, character count, text format, zoom,
  line ending, and encoding.
- The application restores open tabs and local recovery snapshots after a
  normal restart or an interrupted process.

The reference screenshot is visual guidance, not a guarantee of pixel-perfect
matching or an exact copy of Microsoft Notepad behavior.

## Confirmed and provisional decisions

| Topic | Decision |
|---|---|
| Product direction | Standalone Rust editor |
| Platform | Windows 11; no cross-platform work in the initial phases |
| UI framework | Pure Win32 through `windows` / windows-rs |
| Text control | System RichEdit via `Msftedit.dll`, `RICHEDIT50W` |
| Initial text mode | Plain text |
| Font | Consolas 11 pt |
| Tab bar | Owner-drawn GDI inside a custom title bar |
| Persistence | SQLite with `rusqlite` bundled |
| Session restore | Restore tabs, order, active tab, cursor state, and zoom |
| Initial theme | Dark; light theme in the later customization phase |
| Release target | `x86_64-pc-windows-msvc` |
| Minimum Rust version | 1.78 stable |
| Initial scope | Plain text editing, tabs, file I/O, recovery, and status UI |

Features requiring explicit scope or a later decision:

- Custom tab renaming
- Pinning tabs
- Markdown formatting toolbar
- Rich-text rendering
- Tab tear-out and multiple windows
- Split view
- Syntax highlighting
- Plugins
- PDF export

## Not in scope

- GPUI, Iced, Slint, egui, Tauri, or Electron
- WinUI 3 or XAML
- Syntax highlighting in the first three implementation phases
- Microsoft account, feedback, or Copilot UI
- Binary patching or private extraction from `notepad.exe`
- Modifying, deleting, or reverse-engineering Microsoft Notepad private session
  files
- Cross-platform support before Windows behavior is stable

## Repository setup

Create or adapt the existing Rust project without overwriting unrelated work.

```powershell
cargo init --name custom-notepad
git init
```

Required dependencies:

```toml
[package]
name = "custom-notepad"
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
] }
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

Dependency versions and APIs must be checked against the repository toolchain
before implementation.

## Proposed file layout

```text
src/
  main.rs          # entry point, window class, and message loop
  app.rs           # application state and tab coordination
  tab.rs           # document state, file path, dirty state, cursor state
  ui/
    titlebar.rs    # custom frame, drag, and window controls
    tabbar.rs      # tab layout, drawing, switching, and close controls
    menubar.rs     # native popup menus and commands
    statusbar.rs   # cursor, character count, format, and zoom
    theme.rs       # dark and later light theme colors
    dpi.rs         # DPI awareness and resize handling
  editor/
    richedit.rs    # RichEdit initialization and text operations
    commands.rs    # copy, paste, undo, find, and file commands
  storage/
    database.rs    # SQLite documents, settings, and session state
```

Keep Windows-specific `unsafe` code isolated from document and storage logic.
Add `target/`, `.vs/`, `*.pdb`, local databases, and recovery journals to
`.gitignore`.

## Document model

Every document has:

- A stable UUID.
- A display title.
- An optional user-selected file path.
- An optional custom title, where the feature is implemented.
- Current text and a dirty/recovery state.
- Cursor line and column.
- Creation and update timestamps.
- A sort order.

Use UTF-8 offsets only in Rust logic. Convert between Rust byte positions,
Unicode character positions, and RichEdit character offsets explicitly.
Test emoji and non-ASCII text.

The display title rules are:

1. Use `custom_title` if it exists.
2. Otherwise use the file name if `file_path` exists.
3. Otherwise use the first non-empty line, truncated to 80 characters.

A recovery snapshot must never clear the dirty indicator or overwrite a
user-selected file. Recovery and user files are separate data paths.

## Storage

Windows local storage:

```text
%LOCALAPPDATA%\CustomNotepad\custom-notepad.db
```

SQLite schema:

```sql
CREATE TABLE documents (
    id TEXT PRIMARY KEY,
    content TEXT NOT NULL DEFAULT '',
    file_path TEXT,
    custom_title TEXT,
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

Persistence rules:

- Debounce content writes after 500 ms of typing.
- Debounce cursor writes after 1000 ms.
- Use a maximum write interval so work is not held indefinitely.
- Track revisions so an older background write cannot replace a newer snapshot.
- Flush pending writes on normal exit.
- If recovery saving fails, report the error visibly and allow retry or exit
  behavior that does not claim that the data was saved.
- Crash recovery is best effort; edits after the last successful snapshot may
  be lost.
- Never commit the database, journals, or real user notes.

## Implementation phases

### Phase 0 - Repository and toolchain

- [ ] Inspect repository instructions and preserve existing work.
- [ ] Confirm the active branch and Rust toolchain.
- [ ] Add or verify project dependencies.
- [ ] Create the initial file layout.
- [ ] Establish an ignore list for build and local data.
- [ ] Verify that `cargo build --release` succeeds on the Windows target.

Done when: the project builds and the repository is ready for implementation.

### Phase 1 - Window and editor MVP

#### Window and title bar

- [ ] Set per-monitor DPI awareness.
- [ ] Register and create the native Win32 window.
- [ ] Use `WM_NCCALCSIZE` for a custom title bar.
- [ ] Use `WM_NCHITTEST` for drag and window-control hit testing.
- [ ] Draw minimize, maximize, close, and app icon areas.
- [ ] Apply the dark DWM title-bar treatment and rounded corners.

#### Tab bar

- [ ] Create a title-bar tab strip.
- [ ] Draw active and inactive tabs using GDI.
- [ ] Show derived titles and unsaved dots.
- [ ] Add the new-tab button.
- [ ] Shrink tabs between 72 and 200 px and truncate titles.
- [ ] Add tab switching and close behavior.
- [ ] Ask before discarding an unsaved tab.

#### RichEdit editor

- [ ] Load `Msftedit.dll`.
- [ ] Create one `RICHEDIT50W` control per tab.
- [ ] Use `TM_PLAINTEXT | TM_MULTILEVELUNDO`.
- [ ] Set Consolas 11 pt and the dark editor colors.
- [ ] Enable change and selection notifications.
- [ ] Preserve each tab's text and in-session undo state while switching.

#### Menus and status bar

- [ ] Add File, Edit, and View popup menus.
- [ ] Wire New, Open, Save, Save As, Close Tab, and Exit.
- [ ] Wire Cut, Copy, Paste, Undo, Redo, Select All, and Find.
- [ ] Update line, column, and character count.
- [ ] Show format, encoding, line ending, and zoom.
- [ ] Implement Ctrl+Scroll and Ctrl+=, Ctrl+-, and Ctrl+0 zoom.

Relevant Windows techniques:

| Feature | API |
|---|---|
| DPI | `SetProcessDpiAwarenessContext` |
| Dark title bar | `DwmSetWindowAttribute` |
| Rounded corners | `DwmSetWindowAttribute` |
| Custom title bar | `WM_NCCALCSIZE`, `WM_NCHITTEST` |
| RichEdit | `LoadLibraryW`, `CreateWindowExW` |
| Text mode | `EM_SETTEXTMODE` |
| Events | `ENM_CHANGE`, `ENM_SELCHANGE` |
| Editor font/colors | `EM_SETCHARFORMAT`, `EM_SETBKGNDCOLOR` |
| Tab switching | `ShowWindow` |
| Cursor | `EM_GETSEL`, `EM_LINEINDEX` |
| Character count | `EM_GETTEXTLENGTHEX` |
| Find | `EM_FINDTEXTW` |

Phase 1 acceptance:

- [ ] The window opens and can be resized.
- [ ] Tabs switch independently.
- [ ] The user can add and close tabs.
- [ ] Text editing, selection, copy, paste, undo, and redo work.
- [ ] Status values update while editing.
- [ ] The configured keyboard shortcuts work.
- [ ] The dark theme is consistent.

### Phase 2 - File I/O and persistence

- [ ] Create the local SQLite database and tables.
- [ ] Restore documents ordered by sort order.
- [ ] Restore the active tab and zoom.
- [ ] Debounce and flush document snapshots.
- [ ] Save session state on normal exit.
- [ ] Open files through `GetOpenFileNameW`.
- [ ] Save files through `GetSaveFileNameW` or the existing file path.
- [ ] Implement Save As.
- [ ] Detect UTF-8/UTF-16 BOMs and CRLF/LF behavior.
- [ ] Document unsupported encoding and decoding behavior; never silently lose
  data.
- [ ] Warn about external file changes before overwriting.
- [ ] Persist dirty state only after an explicit successful save.
- [ ] Handle database and file-write failures visibly.

Phase 2 acceptance:

- [ ] Restart restores open tabs and their text.
- [ ] Saving updates the selected file and unsaved indicator.
- [ ] Unicode, CRLF/LF, and BOM behavior is tested.
- [ ] Storage failures do not report success.

### Phase 3 - Customization

Implement only after the UI and recovery behavior are stable:

- [ ] Add custom tab renaming.
- [ ] Store custom titles in SQLite.
- [ ] Add reset-title behavior.
- [ ] Add tab pinning and keep pinned tabs first.
- [ ] Add Close Others and Close All.
- [ ] Add search across recovery documents.
- [ ] Add Ctrl+Shift+F search results grouped by tab.
- [ ] Switch to a result tab and select the match.

Phase 3 acceptance:

- [ ] Custom titles persist after restart.
- [ ] Pinning and close commands preserve intended tabs.
- [ ] Search results locate exact text without modifying documents.

### Phase 4 - Interaction polish

- [ ] Reorder tabs by drag.
- [ ] Update the SQLite sort order after reordering.
- [ ] Implement Find and Replace with case and whole-word options.
- [ ] Investigate tab tear-out only after the first window is stable.
- [ ] Defer drag-out tabs and multi-window support if complexity threatens the
  core editor.
- [ ] Add a light theme and theme setting.
- [ ] Add settings for font, encoding, recovery interval, and theme.
- [ ] Add an About dialog.

### Phase 5 - Markdown and rich editing, if requested

- [ ] Confirm Markdown mode acceptance criteria.
- [ ] Toggle RichEdit mode only for supported Markdown documents.
- [ ] Add heading, list, bold, italic, strike, link, and table controls.
- [ ] Define the behavior of formatting versus source text.
- [ ] Test switching between plain-text and rich-text views.

### Phase 6 - Optional features

- [ ] Syntax highlighting using a maintained Rust library.
- [ ] Split view.
- [ ] PDF export.
- [ ] Plugin system.
- [ ] Cross-platform UI work only after Windows behavior is complete.

## Dark theme

| Element | Hex |
|---|---|
| Title bar | `#2C2C2C` |
| Tab bar | `#2C2C2C` |
| Active tab | `#272727` |
| Inactive tab | `#1C1C1C` |
| Menu bar | `#272727` |
| Editor background | `#272727` |
| Editor foreground | `#CCCCCC` |
| Status bar | `#272727` |
| Status foreground | `#808080` |
| Active tab text | `#FFFFFF` |
| Inactive tab text | `#999999` |
| Unsaved dot | `#CCCCCC` |
| Divider | `#383838` |
| Selection | `#264F78` |
| Scrollbar | `#3A3A3A` |

## Quality and testing

Minimum automated coverage:

- Document title derivation.
- Blank and duplicate tab titles.
- Unicode and emoji cursor/selection handling.
- Independent tab state.
- SQLite recovery and restart restore.
- Failed database and file writes.
- Revision ordering for background snapshots.
- UTF-8, UTF-16, CRLF, and LF files.
- Dirty-state changes after successful saves and unsuccessful writes.

Windows GUI smoke tests must cover:

- Window creation and controls.
- Dragging and resizing.
- DPI changes.
- Tab switching, shrinking, closing, and adding.
- Keyboard editing and menus.
- Light and dark themes if implemented.

Do not claim a Windows GUI, screenshot, or installation was verified unless it
was actually run in a Windows environment.

## Session handoff protocol

At the end of each development session:

1. Mark completed work with `[x]`.
2. Add concise implementation notes.
3. Record exactly what remains next.
4. List commands and manual checks actually performed.
5. Record blockers and decisions needed.
6. Commit and push only when explicitly authorized.

At the start of a new session:

1. Read this file.
2. Inspect Git status and existing instructions.
3. Continue only from the current phase and checklist.
4. Verify the release build if the toolchain is available.

## Quick reference

| Task | Command |
|---|---|
| Debug build | `cargo build` |
| Release build | `cargo build --release` |
| Run | `cargo run --release` |
| Lints | `cargo clippy` |
| Tests | `cargo test` |
| RichEdit DLL | `C:\Windows\System32\Msftedit.dll` |
| RichEdit class | `RICHEDIT50W` |
| Database location | `%LOCALAPPDATA%\CustomNotepad\custom-notepad.db` |
