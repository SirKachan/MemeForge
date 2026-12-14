$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (!(rustc +stable -vV | Select-String "^host: x86_64-pc-windows-msvc$")) { throw "Install stable Rust for Windows x64 MSVC" }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9]+\.[0-9]+\.[0-9]+)"$').Matches.Groups[1].Value
    if (!$version) { throw 'Expected a numeric release version in Cargo.toml' }

    cargo +stable build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'Build failed' }

    New-Item -ItemType Directory -Force dist | Out-Null
    $name = "memeforge-v$version-windows-x64.zip"
    $archive = Join-Path (Resolve-Path dist) $name
    tar.exe -a -cf $archive LICENSE README.md README.ru.md CHANGELOG.md THIRD_PARTY_NOTICES.txt `
        assets/OFL-Manrope.txt assets/OFL-RobotoCondensed.txt assets/memeforge.png `
        docs/editor.png docs/BUILD_AND_RELEASE.md docs/BUILD_AND_RELEASE.ru.md -C "target/x86_64-pc-windows-msvc/release" memeforge.exe
    if ($LASTEXITCODE) { throw 'Packaging failed' }
    $hash = (Get-FileHash -Algorithm SHA256 $archive).Hash.ToLowerInvariant()
    "$hash  $name" | Set-Content -Encoding ascii dist/SHA256SUMS
    Write-Output $archive
} finally {
    Pop-Location
}
