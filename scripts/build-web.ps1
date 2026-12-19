# Builds the browser version into dist\web. Any static file server can show it.

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$site = Join-Path $root "dist\web"
$target = "wasm32-unknown-unknown"

Push-Location $root
try {
    # Converting the camera picture and running the AI model is a lot of
    # arithmetic. SIMD makes it several times faster, and every current browser
    # has it. The last setting is for the AI runtime: see web\worker.rs.
    $before = $env:RUSTFLAGS
    $env:RUSTFLAGS = '-C target-feature=+simd128 --cfg getrandom_backend="custom"'
    cargo build --release --target $target --locked --bin glyphwall --example subject --target-dir target\worker
    $env:RUSTFLAGS = $before
    if ($LASTEXITCODE -ne 0) { throw "The web build failed." }
} finally {
    Pop-Location
}

New-Item -ItemType Directory -Force $site | Out-Null
Copy-Item (Join-Path $root "web\*") $site -Exclude "*.rs"
Copy-Item (Join-Path $root "target\worker\$target\release\glyphwall.wasm") $site
Copy-Item (Join-Path $root "target\worker\$target\release\examples\subject.wasm") $site
Copy-Item (Join-Path $root "assets\model\u2netp.onnx") $site
Copy-Item (Join-Path $root "assets\model\LICENSE.txt") (Join-Path $site "MODEL-LICENSE.txt")
Write-Host "Built $site"
