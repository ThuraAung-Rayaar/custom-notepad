# custom-notepad

A native Rust/Win32 desktop notepad shell inspired by the Windows 11 Notepad layout. It uses a borderless, resizable Win32 window, native multiline edit control, Win32 file dialogs, native window-manager drag/resize/maximize behavior, and owner-drawn tab/toolbar/status chrome. The app is Windows-only by design.

## Run / build

Requires stable Rust and Cargo on Windows 11.

```powershell
cargo run --release
cargo build --release
```

The GitHub Actions workflow builds the Windows x64 release executable and uploads it as an artifact. The first launch includes the reference tab-density preview; pass `--no-seed-tabs` to start with a single empty tab. Open/Save use native common dialogs. Rich formatting and the remaining menu commands are still visual stubs; text editing and basic tab/file operations are native.
