Yes. Below is a self-contained plan you can put in a GitHub repository and use to start a new session.

I can draft it here, but I **can’t create the file or connect your GitHub account from this chat**.

Two corrections to my previous response: I assumed you wanted custom tab renaming, but you haven’t confirmed that. I also overstated how closely and quickly we could reproduce Notepad. The plan treats those as decisions and goals, not established facts.

The plan provisionally favors a **standalone Rust editor** because you showed the UI, but the first round confirms whether you actually want that or a companion tool.

## Plan document

Save this as **`doc/coding_plan/00_INDEX.md`**:

````markdown
# Rust Notepad-Style Project — Implementation Plan

## Project status

- **Status:** Planning; implementation has not started.
- **GitHub repository:** To be provided.
- **Working branch:** To be confirmed.
- **Current round:** Round 0.
- **Reference image:** Windows 11 Notepad screenshot supplied in the original discussion.
- **Tests run:** None yet.

This document is the starting point for future development sessions. Update it as
decisions are made and work is completed.

> The original screenshot may not be available in a new session. Attach it again,
> or add a redacted copy at `doc/assets/notepad-reference.png`. Remove personal
> note content and tab names before committing an image.

---

## 1. Project goal

Build a Rust solution inspired by the Windows 11 Notepad experience shown in the
reference screenshot.

Visible characteristics include:

- Multiple tabs with abbreviated titles.
- An indicator for unsaved changes.
- A dark editor interface.
- File, Edit, and View controls.
- A status bar showing information such as line, column, encoding, and zoom.
- Local recovery of unsaved work.

The screenshot is a **visual reference**, not proof of how Microsoft implements
these features internally.

The precise customization is still to be confirmed. Do not assume that custom
tab renaming, automatic `.txt` export, or any other specific feature was
requested until the user confirms it.

### Two possible product directions

**A. Companion tool:** Keep using Microsoft's Notepad and build a separate Rust
tool for the desired backup or export behavior.

**B. Standalone editor:** Build a separate Rust application with a Notepad-like
UI, its own tabs, and its own local recovery storage.

**Provisional direction: B**, because the reference screenshot shows the desired
interface. Confirm this before implementing an editor.

---

## 2. Decisions to confirm in Round 0

- [ ] **Product:** A companion tool or B standalone editor?
- [ ] **Customization:** What exact behavior should differ from Notepad?
- [ ] **Platform:** Windows 11 only? Proposed default: yes.
- [ ] **Editing:** Plain text only, or working Markdown/rich-text formatting?
- [ ] **Tabs:** Are title-bar tabs essential for the first release? Proposed
      default: start with ordinary tabs and improve the title bar later.
- [ ] **Closing:** What should happen when an unsaved tab is closed?
- [ ] **Storage:** Is a local recovery database acceptable?

### Proposed defaults for a standalone editor

These are project choices, not claims about Microsoft's implementation:

- Windows 11, single window initially.
- Plain text initially; formatting toolbar functionality is deferred unless
  explicitly requested.
- For an unsaved document, show a title derived from its first non-empty line.
- For a saved document, show its actual file name.
- Use a stable internal document ID; a display title is not a file name or ID.
- Restore open tabs on application restart.
- Ask before discarding an unsaved tab, unless a different recovery behavior is
  explicitly agreed.
- Keep drag-out tabs and multi-window support out of the initial release.

---

## 3. Technical direction for option B

### Proposed stack

- **Language:** Rust.
- **Windows API bindings:** `windows` / windows-rs.
- **Editor:** The documented system RichEdit control in `Msftedit.dll`,
  using the `RICHEDIT50W` class.
- **Initial tabs:** A conventional Win32 tab UI.
- **Recovery storage:** SQLite, using `rusqlite`, subject to confirmation.
- **File dialogs:** Native Windows dialogs.
- **UI design:** Windows 11-inspired dark and light themes.

Do not assume that the system RichEdit control exposes Notepad's private
`RichEditD2DPT` configuration, or that its rendering will be identical.

Keep Windows-specific `unsafe` code isolated from document and storage logic.
Choose dependency versions after inspecting the repository and the current
toolchain.

### Document and recovery rules

- Give each document its own stable ID.
- Distinguish a document's display title, optional file path, and recovery state.
- Persist recovery snapshots separately from user-selected text files.
- A recovery snapshot must **not** clear the document's unsaved-file indicator.
- Never silently overwrite an existing user file because a recovery snapshot ran.
- Track revisions so an older background write cannot replace a newer snapshot.
- Debounce writes while typing and also use a maximum write interval.
- Flush pending work on normal application exit. If saving recovery state fails,
  show an error and allow the user to retry or cancel the exit.
- Crash recovery is best effort: edits made after the last successful snapshot
  may be lost.
- Keep recovery data under the application's own local data directory, such as
  `%LOCALAPPDATA%\<AppName>\`, not in Microsoft's Notepad directories.
- Recovery data can contain sensitive text. Do not commit it, database journals,
  or real user notes to GitHub.

### RichEdit considerations

- Load the system RichEdit library and keep it loaded while controls are in use.
- Configure plain-text mode before inserting document content.
- Initially use one RichEdit control per tab. This can preserve each tab's
  selection and undo history while the application is running; it does not
  automatically restore undo history after a restart.
- Take care not to confuse Rust UTF-8 byte offsets with RichEdit text positions.
  Include emoji and non-ASCII text in cursor/selection tests.

---

## 4. Implementation rounds for option B

Work within the scope of one round at a time. A round may be split into smaller
rounds if the repository or implementation requires it.

### Round 0 — Repository review and decisions

- [ ] Open the connected repository and identify the branch.
- [ ] Read this plan, the README, existing code, and any `AGENTS.md` or other
      repository instructions.
- [ ] Inspect Git status and preserve existing work.
- [ ] Confirm option A or B and the exact requested customization.
- [ ] Record the remaining decisions from Section 2.
- [ ] Check relevant documentation and record sources and uncertainties.
- [ ] Report the proposed next round before making unrelated changes.

**Done when:** The product direction and first implementation scope are agreed.
If essential decisions or repository access are missing, ask rather than guess.

### Round 1 — Basic Windows editor

**Scope:** A minimal standalone Windows application.

- [ ] Create or adapt the Rust project without overwriting existing work.
- [ ] Open a native window with one plain-text RichEdit control.
- [ ] Support typing, selection, copy/paste, and normal editing.
- [ ] Warn before discarding edited content on close.
- [ ] Add basic build instructions.

**Done when:** The project builds on an appropriate Windows Rust toolchain and
the editor has been manually smoke-tested, or any unverified checks are clearly
reported.

### Round 2 — Tabs

**Scope:** Multiple in-memory documents.

- [ ] Add, switch, and close tabs.
- [ ] Give each tab its own document state and editor control.
- [ ] Add the agreed title rule and unsaved indicator.
- [ ] Preserve selection and undo history when switching tabs during a session.
- [ ] Add tests for blank text, multiple lines, Unicode, and duplicate titles.

**Done when:** Multiple tabs can be edited independently without one tab
overwriting another.

### Round 3 — Local recovery

**Scope:** Session persistence, not automatic saving to user text files.

- [ ] Add the agreed local storage implementation.
- [ ] Persist tab IDs, order, contents, active tab, and relevant state.
- [ ] Implement debounced, revision-aware writes and normal-exit flushing.
- [ ] Handle storage failures visibly.
- [ ] Test restart recovery, failed writes, and recovery of the last
      successfully committed snapshot after an interrupted process.

**Done when:** Open tabs restore after a normal restart and failure cases do not
silently report success.

### Round 4 — Open and save files

**Scope:** Explicit interaction with user-selected files.

- [ ] Add Open, Save, and Save As.
- [ ] Support agreed text encodings and line endings; begin with a clearly
      documented UTF-8 policy.
- [ ] Preserve supported BOM and line-ending behavior, or warn before any
      normalization that could change the file.
- [ ] Do not silently decode unsupported or invalid data with data loss.
- [ ] Warn about external file changes before overwriting them.
- [ ] Test save failures, Unicode, line endings, and reopening saved files.

**Done when:** Saving updates the correct user-selected file, and the unsaved
indicator changes only after a successful save.

### Round 5 — Requested customization

**Scope:** Implement the specific behavior agreed in Round 0.

- [ ] Write acceptance criteria for the feature before implementing it.
- [ ] Implement only the agreed behavior.
- [ ] Persist any required state.
- [ ] Add tests and update user documentation.

**Done when:** The agreed customization works and its acceptance criteria pass.

### Round 6 — Screenshot-inspired UI

**Scope:** Visual and interaction improvements.

- [ ] Improve dark/light theme and the tab strip.
- [ ] Add the agreed menus and status information.
- [ ] Investigate title-bar tabs using supported Windows APIs.
- [ ] Test resizing, DPI scaling, keyboard access, and window controls.
- [ ] Consider formatting controls only if their behavior was agreed.

**Done when:** The agreed visual and usability criteria are met. Do not claim
pixel-perfect matching or Snap Layout behavior without testing them.

### Round 7 — Documentation and release preparation

- [ ] Document build and usage instructions.
- [ ] Document recovery behavior, limitations, and local data location.
- [ ] Run available formatting, linting, build, and automated tests.
- [ ] Add Windows CI if appropriate and authorized.
- [ ] Review dependency licenses and packaging requirements.

**Done when:** Another developer can build and test the application using the
documented steps, with outstanding limitations recorded.

---

## 5. Alternative: option A companion tool

Use this track instead of the standalone-editor rounds if the user selects A.

1. Confirm the exact export or backup behavior and obtain permission to inspect
   the relevant local data.
2. Use disposable test notes with known content. Investigate the installed
   Notepad version and its session files **read-only**.
3. Document the evidence and limitations before attempting automated export.
4. If extraction is reliable for the tested version, design exports into a
   separate user-selected folder, with sanitized, collision-safe names.
5. Test incomplete changes, duplicate first lines, malformed data, and errors.

Do not modify or delete Notepad's private session files. Watching a folder alone
does not establish how to decode its contents, and an undocumented format may
change after a Notepad update. If safe extraction cannot be established, report
that and reconsider the approach rather than claiming the tool is reliable.

---

## 6. Research starting points

These are starting points to verify during development; they were not checked
during the planning session.

- Windows API bindings for Rust: https://github.com/microsoft/windows-rs
- Microsoft RichEdit documentation:
  https://learn.microsoft.com/en-us/windows/win32/controls/rich-edit-controls
- SQLite bindings for Rust: https://docs.rs/rusqlite/latest/rusqlite/
- File watching for the companion option: https://docs.rs/notify/latest/notify/

Do not rely on unverified repository names, binary-size figures, startup-time
claims, or undocumented Microsoft implementation details. Record the actual
sources and versions used.

---

## 7. Repository and session rules

- Inspect the existing repository and Git status before editing.
- Preserve unrelated or uncommitted work.
- Do not reset, force-push, delete user files, or overwrite an existing project.
- Do not commit or push unless the user authorizes it.
- Never request that the user paste GitHub tokens or passwords into chat.
- Do not claim a build, test, screenshot match, or GitHub action succeeded
  unless it was actually performed.
- If the environment cannot run Windows GUI tests, state that explicitly.
- Update this plan after each completed round.

### End-of-round report

After each round, report:

1. **Round and focus**
2. **Completed work**
3. **Verification:** commands or manual tests actually performed and results
4. **Remaining work:** checklist items or clearly labeled estimates
5. **Next round**
6. **Blockers or decisions needed**
````

## Put it on GitHub

1. Create a repository on GitHub, or use an existing one. A private repository is a sensible default.
2. Add the file at `doc/coding_plan/00_INDEX.md` and commit it.
3. Optionally add a **redacted** version of your screenshot. Don’t upload real notes or the recovery database.
4. In the next session, connect the repository through whatever GitHub integration or writable coding workspace is available. A repository URL alone may not grant access to a private repo, and some GitHub connectors are read-only.

## Prompt for the next session

```text
Read doc/coding_plan/00_INDEX.md in the connected repository.

Repository: <owner/repository>
Branch: <branch>
Product choice: <A companion / B standalone / undecided>
My desired customization: <describe it here, or say undecided>

Start with Round 0. Inspect the repository and existing instructions, preserve
uncommitted work, and ask for any essential missing decisions. Once the scope is
clear, start the next agreed round.

After the round, update the plan and report what was completed, what remains,
what was actually tested, and what comes next. Do not commit or push without my
approval.
```

The two choices that matter most before coding are: **standalone editor or companion tool**, and **what specific customization you want**.
