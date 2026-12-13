$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot\..\..").Path
Push-Location $repo
try {
    cargo build --locked --release --target-dir target
    if ($LASTEXITCODE) { throw 'cli build failed' }
    Push-Location $PSScriptRoot
    try {
        cargo build --locked --release --target-dir target
        if ($LASTEXITCODE) { throw 'gui build failed' }
        Copy-Item -LiteralPath "$repo\target\release\bandcamp-dl.exe" -Destination target\release
        Write-Output "$PSScriptRoot\target\release\bandcamp-gui.exe"
    } finally {
        Pop-Location
    }
} finally {
    Pop-Location
}
