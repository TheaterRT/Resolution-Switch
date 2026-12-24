$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    python -I scripts/check.py --source
    if ($LASTEXITCODE) { throw 'Source policy failed' }
    ./scripts/cargo.ps1 build --locked --offline --release --target-dir target/v0.7.2
    if ($LASTEXITCODE) { throw 'Build failed' }
    python -I scripts/check.py --package
    if ($LASTEXITCODE) { throw 'Package policy failed' }
} finally { Pop-Location }
