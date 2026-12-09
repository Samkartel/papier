# Genere l'icone de Papier : carre encre, « P » papier, police Archivo.
# Sortie : assets/icon/<taille>.png et assets/icon/icon.bgra (256x256, BGRA).

Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$fontPath = Join-Path $root "assets\fonts\Archivo-SemiBold.ttf"
$outDir = Join-Path $root "assets\icon"
New-Item -ItemType Directory -Force $outDir | Out-Null

$fonts = New-Object System.Drawing.Text.PrivateFontCollection
$fonts.AddFontFile((Resolve-Path $fontPath))
$family = $fonts.Families[0]

function New-Icon([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $g.Clear([System.Drawing.Color]::FromArgb(16, 16, 20))

    $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(242, 241, 238))
    $style = [System.Drawing.FontStyle]::Regular
    $unit = [System.Drawing.GraphicsUnit]::Pixel
    $font = New-Object System.Drawing.Font($family, [single]($size * 0.90), $style, $unit)

    $format = New-Object System.Drawing.StringFormat
    $format.Alignment = [System.Drawing.StringAlignment]::Center
    $format.LineAlignment = [System.Drawing.StringAlignment]::Center
    $rect = New-Object System.Drawing.RectangleF 0, 0, $size, $size

    # « P » centre optiquement : on remonte tres legerement le glyphe.
    $g.TranslateTransform(0, -0.02 * $size)
    $g.DrawString("P", $font, $brush, $rect, $format)
    $g.ResetTransform()

    $font.Dispose()
    $brush.Dispose()
    $format.Dispose()
    $g.Dispose()
    return $bmp
}

foreach ($size in 16, 24, 32, 48, 64, 128, 256) {
    $icon = New-Icon $size
    $icon.Save((Join-Path $outDir "$size.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    if ($size -eq 256) {
        $rect = New-Object System.Drawing.Rectangle 0, 0, 256, 256
        $data = $icon.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $bytes = New-Object byte[] ($data.Stride * 256)
        [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
        $icon.UnlockBits($data)
        [System.IO.File]::WriteAllBytes((Join-Path $outDir "icon.bgra"), $bytes)
    }
    $icon.Dispose()
}

Write-Output "icones generees dans $outDir"
