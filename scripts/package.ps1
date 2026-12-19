# Builds the Windows program and puts it in dist\glyphwall-windows.zip.
# The files are collected under target, because a wallpaper that is running from
# the dist folder could not be replaced.

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$folder = Join-Path $root "target\package"
$archive = Join-Path $root "dist\glyphwall-windows.zip"

Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "The build failed." }
} finally {
    Pop-Location
}

New-Item -ItemType Directory -Force $folder, (Split-Path $archive) | Out-Null
Copy-Item (Join-Path $root "target\release\glyphwall.exe") $folder
Copy-Item (Join-Path $root "LICENSE") (Join-Path $folder "LICENSE.txt")
Copy-Item (Join-Path $root "assets\fonts\OFL.txt") (Join-Path $folder "FONT-LICENSE.txt")
Copy-Item (Join-Path $root "assets\model\LICENSE.txt") (Join-Path $folder "MODEL-LICENSE.txt")
Compress-Archive -Path (Join-Path $folder "*") -DestinationPath $archive -Force
Write-Host "Built $archive"
