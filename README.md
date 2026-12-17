# ES-Paint

A classic Paint-inspired drawing app for macOS and Windows, built in Rust. Sketch, annotate screenshots, and create slides with editable text and images.

## Ready-to-run builds

Download the file for your platform from [Releases](Releases/).

- **macOS on Apple silicon** — Extract `ES-Paint-macOS-arm64.zip` in Finder and open ES-Paint.app. The app is locally signed and has not been notarized.
- **Windows x64** — Run `ES-Paint-Windows-x64.exe`. This unsigned build was cross-compiled on macOS and has not been tested on Windows.

The checksums in Releases/SHA256SUMS cover the two downloads. On a Mac, run `cd Releases && shasum -a 256 -c SHA256SUMS` to check them.

## Quick start

New canvases open centered and fit the window. Use **File → New slide** for a 1920 × 1080 canvas or **Canvas size** for presets and custom dimensions. Drop an image or paste with Command-V on Mac or Ctrl-V on Windows. Drag the image to move it, resize with the corner handles and press Enter to place it. Press Escape to cancel placement.

## Build from source

Install stable Rust and Cargo. The first build downloads dependencies listed in Cargo.lock. Run commands from this folder.

- **Mac** — Install Xcode Command Line Tools and Python 3, then run `bash build.sh`. This creates ES-Paint.app for the host architecture.
- **Windows** — Install the Rust MSVC toolchain, Visual Studio C++ Build Tools and Windows SDK. In an x64 Developer Command Prompt with rc.exe available, run `cargo build --locked --release`. The executable is target/release/es-paint.exe.
- **Windows x64 from Apple silicon** — Install MinGW-w64 and run `rustup target add x86_64-pc-windows-gnu`. Then run `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc cargo build --locked --release --target x86_64-pc-windows-gnu`. Look in target/x86_64-pc-windows-gnu/release.

Use `cargo test --locked --release` for tests. The macOS clipboard test uses a private system pasteboard.

The source is in src/. Keep vendor/egui-winit with the project. It contains egui-winit 0.31.1 with a change in src/lib.rs that forwards non-text paste commands to the canvas. Icon.png is used at runtime and to build the Mac icon. Icon.ico and windows.rc provide the Windows executable icon.

## Editing objects in 1.2

Use Select to pick a placed image or text. Drag inside to move, use a square corner to resize, or drag the blue dot to rotate. Hold Shift while rotating for 15-degree increments. Double-click text or choose Edit text to change the wording, size, color or weight. Press Enter to place an object, Escape to cancel a change or Delete to remove it.

Click either large color circle to choose the active drawing color. Right-click drawing always uses the lower color.

Objects remain editable while the document is open. Image files store the flattened result. Whole-canvas operations such as cropping or resizing also merge the objects into the canvas. Undo restores the previous state.
