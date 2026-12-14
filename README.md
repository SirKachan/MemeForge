<p align="center">
  <img src="assets/memeforge.png" width="86" height="86" alt="MemeForge icon">
</p>

<h1 align="center">MemeForge</h1>

<p align="center">A native Rust desktop meme editor with adaptive captions and local image export.</p>

<p align="center">
  <a href="README.ru.md">Русский</a> ·
  <a href="docs/BUILD_AND_RELEASE.md">Build and release guide</a> ·
  <a href="LICENSE">MIT license</a>
</p>

## Editor

![MemeForge showing two editable caption layers on a photograph](docs/editor.png)

The photograph in the screenshot is NASA’s public-domain *Earthrise* from Apollo 8. [Image credit](https://commons.wikimedia.org/wiki/File:NASA-Apollo8-Dec24-Earthrise.jpg)

- Open PNG, JPEG or WebP from disk, drag a file onto the window, or paste an image.
- Add captions at the top, center or bottom. Edit live, drag, align, duplicate and delete layers. Adjust case, font, fill, size and the width and color of the glyph outline.
- Use installed Impact or the bundled Roboto Condensed Black. Load additional TTF or OTF fonts.
- Render at the original size or resize proportionally. Export PNG, JPEG and lossless or lossy WebP, or copy the output to the clipboard.
- Undo and redo edits, zoom and pan the canvas, and open editable `.memeforge` projects.
- The editor runs offline and stores preferences locally.

## Install

Download the archive for your system from [GitHub Releases](https://github.com/SirKachan/MemeForge/releases). Click **EN** on the toolbar to switch from Russian to English. Click **RU** to switch back. MemeForge remembers your choice. Before the first release, follow [From source](#from-source).

| Platform | Requirements and launch |
| --- | --- |
| Windows 10/11 x64 | Extract the Windows ZIP and run `memeforge.exe`. The MSVC release uses a static C runtime and needs a working graphics driver. Rust and developer tools are only required for source builds. |
| Linux x64 | The CI archive targets Ubuntu 22.04 or compatible systems. Use an X11 or Wayland desktop with OpenGL and either an XDG file chooser portal or Zenity. Extract the archive and run `./memeforge`. |
| macOS Intel / Apple Silicon | Use the archive for your CPU. Extract and run `./memeforge` from Terminal. The workflow builds an unsigned command-line launchable desktop executable. Local security settings may require approving it. |

Linux and macOS instructions and the Windows developer setup are in the [build and release guide](docs/BUILD_AND_RELEASE.md).

## Make a meme

1. Open a file, drop it on the canvas, or paste an image. The editor creates a blank top layer and focuses its text field.
2. Type a caption, or use the placement buttons above the layer list to add more. Set the font and style in the right panel. Drag a caption to reposition it. Use the mouse wheel to zoom, and middle or right drag to pan.
3. Choose **Export** and set the format, size and quality. Choose **Copy** to copy at the selected size. The toolbar clipboard button uses the original size.
4. Use **Project → Save project** to reopen your image and layers later. Open another image to replace the background while keeping the layers. Use **Project → New meme** to start with a fresh canvas.

A project includes the source image, caption styles and editable-compatible fonts. Impact and fonts that disallow editable embedding are saved by family name. Install those fonts or load them manually for the same appearance. The editor names any missing families it replaces with Roboto Condensed Black.

Existing `.clime` projects open in MemeForge. Saving them creates a new `.memeforge` file.

Captions use source-image coordinates. A window resize affects only the view. The default 2 px outline is measured at the source resolution and scales with a resized export. PNG and lossless WebP retain transparency. JPEG uses a white matte. Outputs use 8-bit channels and omit source metadata. Image dimensions are limited to 48 megapixels and 16,384 px on a side, or 16,383 px for WebP export.

## Shortcuts

On macOS, use Command for Ctrl.

| Shortcut | Action |
| --- | --- |
| Ctrl+O / Ctrl+Shift+O | Open or replace an image / open a project |
| Ctrl+N | New meme |
| Ctrl+S / Ctrl+Shift+S | Save project / Save project as |
| Ctrl+V | Paste an image when the text field is not focused |
| Ctrl+Shift+V | Paste an image from anywhere in the editor |
| Ctrl+E / Ctrl+Shift+C | Export settings / copy the original-size meme |
| Ctrl+Z / Ctrl+Shift+Z or Ctrl+Y | Undo / redo |
| Ctrl+Enter | Add a centered caption |
| Ctrl+D / Delete | Duplicate / delete the selected layer. Delete edits text when its field is focused. |
| 0 | Fit the image to the workspace when the text field is not focused |

## Autosave and centering

After two seconds of inactivity, edits to new projects are saved in `Documents/MemeForge` under your home folder. For projects opened elsewhere, autosave creates a separate copy there. Press Ctrl+S to update the original or Ctrl+Shift+S to choose a new location.

Select a caption and click **Center on canvas** to center it. Drag near either center axis to snap to the blue guide. Hold Alt to move freely. Guides are excluded from exports.

## From source

Install current stable Rust and the [platform build dependencies](docs/BUILD_AND_RELEASE.md#platform-setup), then run:

```sh
cargo run --locked
cargo fmt --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

The executable is `target/release/memeforge.exe` on Windows and `target/release/memeforge` on Linux and macOS. You can provide an image or project path as the first argument.

## Implementation

- **egui / eframe** with OpenGL provides a responsive, native, high-DPI editor across the target platforms. Its custom widgets and palette share one visual system.
- **rustybuzz**, **ttf-parser** and **tiny-skia** shape and rasterize fonts. Outlines follow the actual contours. The same layout engine drives preview and export. **fontdb** locates installed fonts.
- **image** decodes PNG, JPEG and WebP, resizes pixels and writes PNG and JPEG. **libwebp** writes lossy and lossless WebP. **rfd** and **arboard** provide local file dialogs and clipboard access.
- `src/app.rs`, `src/app/` and `src/chrome.rs` handle interaction and styling. `model.rs`, `render.rs`, `files.rs` and `worker.rs` handle document state, layout, persistence and background jobs. `tests/editor.rs` covers the core algorithms and formats.

## License

Source code and icon use the [MIT license](LICENSE). Manrope and Roboto Condensed are distributed under their [respective](assets/OFL-Manrope.txt) [SIL Open Font Licenses](assets/OFL-RobotoCondensed.txt). Impact is loaded from the system or a user-supplied font. Dependency notices and source links are listed in [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).
