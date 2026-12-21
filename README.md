# custom-notepad

A Rust desktop notepad inspired by the Windows 11 Notepad layout. This branch starts the visual clone with a dark editor, tab strip, File/Edit/View menus, formatting-toolbar region, right-side utility actions, and a status bar. Red outlines in the supplied reference image are annotations; the app implements the boxed regions as functional UI areas rather than drawing the red rectangles.

## Run / build

Requires stable Rust and Cargo.

```sh
cargo run
cargo build --release
```

The GitHub Actions workflow builds the release application on Windows x64 for pushes, pull requests, and manual runs. File Open/Save dialogs are native. Tabs support New, switching, and closing clean (saved) tabs; text is editable and zoom shortcuts are available. This is an initial clone, not a pixel-perfect replica; rich-text toolbar actions are visual placeholders because editing is plain text.

Shortcuts: Ctrl+N new tab, Ctrl+O open, Ctrl+S save, Ctrl+W close clean tab, Ctrl+= / Ctrl+- zoom, Ctrl+0 reset zoom.
