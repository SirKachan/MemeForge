# Building and releasing MemeForge

[Русский](BUILD_AND_RELEASE.ru.md)

Use stable Rust. GitHub Actions checks Windows, Linux and macOS. A version tag builds four archives and publishes them to GitHub Releases.

## Platform setup

### Windows 10 or 11 x64

Install Git from PowerShell.

```powershell
   winget install --id Git.Git --exact
   ```

Install [Visual Studio Build Tools 2022](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio-2022). Select **Desktop development with C++**, MSVC v143 x64/x86 and the Windows SDK. The build uses these tools to compile libwebp and embed the application icon.

Install [rustup for x64](https://rustup.rs/). Open a new PowerShell window and verify the toolchain.

```powershell
   rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal --component rustfmt --component clippy
   rustup default stable-x86_64-pc-windows-msvc
   rustc --version
   cargo --version
   git --version
   ```

### Linux on Debian or Ubuntu

Install build tools, graphics libraries and a file picker. You can omit Zenity if your desktop provides an XDG FileChooser portal.

```bash
sudo apt update
sudo apt install build-essential pkg-config curl git libgl1-mesa-dev libxkbcommon-dev libx11-dev zenity
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --component rustfmt --component clippy
. "$HOME/.cargo/env"
rustup default stable
rustc --version
cargo --version
```

### macOS

Install Command Line Tools, which include Git. Once the installation finishes, install stable Rust.

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --component rustfmt --component clippy
. "$HOME/.cargo/env"
rustup default stable
rustc --version
cargo --version
```

## Development and testing

Run these commands from the directory containing `Cargo.toml` in PowerShell, Bash or Zsh.

```sh
cargo run --locked
cargo fmt
cargo fmt --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Pass an image or project path after `--` to open it at startup.

```sh
cargo run --locked -- "example.png"
```

## Packaging for Windows x64

Run the following command in PowerShell from the repository root.

```powershell
.\release-windows.ps1
```

The script uses the system `tar.exe` to bundle the executable, documentation and licenses. It writes the ZIP and `SHA256SUMS` to `dist`. Extract the ZIP into a new folder and run `memeforge.exe`. Users do not need Rust.

## Publishing MemeForge 1.0.0

Check that `origin` points to [SirKachan/MemeForge](https://github.com/SirKachan/MemeForge). Publishing requires write access and enabled GitHub Actions. Review the files before committing.

```sh
git remote -v
git status --short
git add .cargo/config.toml .github/workflows .gitignore assets docs src tests build.rs Cargo.toml Cargo.lock CHANGELOG.md LICENSE README.md README.ru.md THIRD_PARTY_NOTICES.txt release-windows.ps1
git diff --cached --stat
git commit -m "Prepare MemeForge 1.0.0"
git push -u origin main
```

Wait for [CI](https://github.com/SirKachan/MemeForge/actions/workflows/ci.yml) to pass on that commit. Before making a private repository public, review the files and commit history. To change visibility, open **Settings → General → Danger Zone → Change repository visibility → Public** and confirm.

Run these commands once on the verified commit to publish the release.

```sh
git tag -a v1.0.0 -m "MemeForge 1.0.0"
git push origin v1.0.0
```

Follow the [release workflow](https://github.com/SirKachan/MemeForge/actions/workflows/release.yml). Check that [v1.0.0](https://github.com/SirKachan/MemeForge/releases/tag/v1.0.0) includes archives for Windows x64, Linux x64, macOS ARM64 and macOS x64 plus `SHA256SUMS`. Verify downloads against the checksums from the same release. Local builds may differ.

For subsequent releases, update the version in `Cargo.toml`, run `cargo check` to refresh `Cargo.lock`, update `CHANGELOG.md` and push the changes. Use a new `vX.Y.Z` tag matching the manifest version.
