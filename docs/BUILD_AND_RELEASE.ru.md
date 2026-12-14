# Сборка и публикация MemeForge

[English](BUILD_AND_RELEASE.md)

Проект собирается актуальной стабильной версией Rust. GitHub Actions проверяет проект на Windows, Linux и macOS. Версионный тег запускает сборку четырёх архивов и публикацию в GitHub Releases.

## Подготовка системы

### Windows 10/11 x64. PowerShell

1. Установите Git.

   ```powershell
   winget install --id Git.Git --exact
   ```

2. Установите [Visual Studio Build Tools 2022](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio-2022). В установщике выберите **Desktop development with C++**. Проверьте, что выбраны MSVC v143 x64/x86 и Windows SDK. MSVC нужен в том числе для компиляции libwebp и добавления иконки в EXE.
3. Установите [rustup для x64](https://rustup.rs/). В новом PowerShell выберите стабильный MSVC toolchain и проверьте установку.

   ```powershell
   rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal --component rustfmt --component clippy
   rustup default stable-x86_64-pc-windows-msvc
   rustc --version
   cargo --version
   git --version
   ```

### Linux. Debian и Ubuntu

Установите инструменты сборки, графические библиотеки и бэкенд для диалогов. Если графический сеанс уже предоставляет XDG FileChooser, можно использовать его вместо Zenity.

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

Установите Command Line Tools и стабильный Rust. Git входит в Command Line Tools.

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --component rustfmt --component clippy
. "$HOME/.cargo/env"
rustup default stable
rustc --version
cargo --version
```

## Разработка, форматирование и тесты

Откройте каталог с `Cargo.toml`. Следующие команды одинаковы в PowerShell, Bash и Zsh.

```sh
cargo run --locked
cargo fmt
cargo fmt --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Чтобы открыть изображение или проект при запуске, укажите путь после `--`.

```sh
cargo run --locked -- "example.png"
```

## Упаковка для Windows x64

Из корня проекта в PowerShell запустите

```powershell
.\release-windows.ps1
```

Скрипт собирает EXE, упаковывает его вместе с документацией и лицензиями и записывает ZIP и `SHA256SUMS` в `dist`. Для упаковки нужен системный `tar.exe`. Распакуйте ZIP в новую папку и запустите `memeforge.exe`. На компьютере пользователя Rust не требуется.

## Публикация MemeForge 1.0.0

В этой рабочей копии ветка `main` уже связана с [SirKachan/MemeForge](https://github.com/SirKachan/MemeForge). Для публикации нужны права на запись и включённые GitHub Actions. Проверьте адрес и список файлов перед отправкой.

```sh
git remote -v
git status --short
git add .cargo/config.toml .github/workflows .gitignore assets docs src tests build.rs Cargo.toml Cargo.lock CHANGELOG.md LICENSE README.md README.ru.md THIRD_PARTY_NOTICES.txt release-windows.ps1
git diff --cached --stat
git commit -m "Prepare MemeForge 1.0.0"
git push -u origin main
```

Дождитесь успешного [CI](https://github.com/SirKachan/MemeForge/actions/workflows/ci.yml) для отправленного коммита. Если репозиторий закрытый, перед открытием проверьте историю коммитов и файлы. В настройках репозитория выберите **Settings → General → Danger Zone → Change repository visibility → Public** и подтвердите изменение.

Следующие команды запускают автоматическую публикацию. Выполняйте их на проверенном коммите один раз.

```sh
git tag -a v1.0.0 -m "MemeForge 1.0.0"
git push origin v1.0.0
```

Проверьте [ход сборки](https://github.com/SirKachan/MemeForge/actions/workflows/release.yml). После успешного завершения всех заданий откройте [релиз v1.0.0](https://github.com/SirKachan/MemeForge/releases/tag/v1.0.0). Там должны быть архивы Windows x64, Linux x64, macOS ARM64 и macOS x64 и файл `SHA256SUMS`. Сверяйте скачанный архив с контрольной суммой из того же релиза. Локальная сборка может отличаться от сборки GitHub.

Для следующего релиза обновите версию в `Cargo.toml`, выполните `cargo check` для обновления `Cargo.lock`, дополните `CHANGELOG.md` и отправьте изменения. Используйте новый тег вида `vX.Y.Z`. Сборка проверяет совпадение версии с манифестом.
