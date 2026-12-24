$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    Add-Type -AssemblyName System.Drawing
    $source = [Drawing.Image]::FromFile((Resolve-Path assets/ResolutionSwitch.png).Path)
    $sizes = 16,20,24,32,40,48,64,96,128,256
    $frames = @()
    foreach ($size in $sizes) {
        $bitmap = [Drawing.Bitmap]::new($size,$size)
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $graphics.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $graphics.DrawImage($source,0,0,$size,$size)
        $graphics.Dispose()
        $stream = [IO.MemoryStream]::new()
        $bitmap.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
        $frames += ,$stream.ToArray()
        $stream.Dispose()
        $bitmap.Dispose()
    }
    $source.Dispose()
    $writer = [IO.BinaryWriter]::new([IO.File]::Create((Join-Path $PWD 'assets/ResolutionSwitch.ico')))
    try {
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]$sizes.Count)
        $offset = 6 + 16 * $sizes.Count
        for ($i=0; $i -lt $sizes.Count; $i++) {
            $side = [byte]($sizes[$i] % 256)
            $writer.Write([byte[]]@($side,$side,0,0))
            $writer.Write([uint16]1)
            $writer.Write([uint16]32)
            $writer.Write([uint32]$frames[$i].Length)
            $writer.Write([uint32]$offset)
            $offset += $frames[$i].Length
        }
        foreach ($frame in $frames) { $writer.Write([byte[]]$frame) }
    } finally { $writer.Dispose() }
    windres -J rc -O res -i assets/icon.rc -o assets/icon.res
    if ($LASTEXITCODE) { throw 'Icon resource compilation failed' }
} finally { Pop-Location }
