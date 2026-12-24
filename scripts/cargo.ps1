param([Parameter(ValueFromRemainingArguments=$true)][string[]]$CargoArgs)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$previous = @{}
foreach ($name in 'CARGO_HOME','RUSTUP_HOME','PATH','CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER','RUSTFLAGS','LIB') {
    $previous[$name] = [Environment]::GetEnvironmentVariable($name)
}
Push-Location $root
try {
    $cargo = 'cargo'
    if (Test-Path "$root\.tools\cargo\bin\cargo.exe") {
        $env:CARGO_HOME = "$root\.tools\cargo"
        $env:RUSTUP_HOME = "$root\.tools\rustup"
        $cargo = "$env:CARGO_HOME\bin\cargo.exe"
        $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
        $sysroot = & "$env:CARGO_HOME\bin\rustc.exe" --print sysroot
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "$sysroot\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe"
        $env:RUSTFLAGS = '-C linker-flavor=lld-link -C target-feature=+crt-static -C link-arg=/MANIFEST:EMBED -C link-arg=/Brepro -C link-arg=/DEBUG:NONE -C link-arg=assets/icon.res'
        $env:LIB = "$root\.tools\msvc\crt\lib\x86_64;$root\.tools\msvc\sdk\lib\um\x86_64;$root\.tools\msvc\sdk\lib\ucrt\x86_64"
    }
    & $cargo @CargoArgs
    exit $LASTEXITCODE
} finally {
    Pop-Location
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
    }
}
