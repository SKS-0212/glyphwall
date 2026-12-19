# Shows dist\web at http://localhost:8080 and opens it in the browser. Run
# build-web.ps1 first. Press Ctrl+C to stop. Only this computer can reach it.
# When it is already running, this only opens the page. When another program
# uses the port, the next free one is taken.

param([int]$Port = 8080, [switch]$NoBrowser)

$ErrorActionPreference = "Stop"
$site = Join-Path (Split-Path $PSScriptRoot) "dist\web"
if (-not (Test-Path (Join-Path $site "index.html"))) {
    throw "There is no page in $site yet. Run scripts\build-web.ps1 first."
}

$types = @{
    ".html" = "text/html; charset=utf-8"
    ".js"   = "text/javascript"
    ".wasm" = "application/wasm"
}

function Test-Glyphwall($address) {
    try {
        (Invoke-WebRequest -UseBasicParsing $address -TimeoutSec 3).Content -match "<title>Glyphwall"
    } catch {
        $false
    }
}

$listener = $null
foreach ($number in $Port..($Port + 9)) {
    $address = "http://localhost:$number/"
    $candidate = New-Object System.Net.HttpListener
    $candidate.Prefixes.Add($address)
    try {
        $candidate.Start()
        $listener = $candidate
        break
    } catch [System.Net.HttpListenerException] {
        if (Test-Glyphwall $address) {
            Write-Host "Glyphwall is already running at $address"
            if (-not $NoBrowser) { Start-Process $address }
            exit 0
        }
        Write-Host "Port $number is used by another program. Trying the next one."
    }
}
if (-not $listener) {
    Write-Host "No free port was found. Choose one yourself, for example: serve-web.ps1 -Port 9000"
    exit 1
}
Write-Host "Glyphwall runs at $address (Ctrl+C stops it)"
if (-not $NoBrowser) { Start-Process $address }

try {
    while ($true) {
        # Waiting in short steps lets Ctrl+C through.
        $waiting = $listener.GetContextAsync()
        while (-not $waiting.Wait(200)) { }
        $context = $waiting.Result
        $answer = $context.Response
        try {
            # Only the file name counts, so nothing outside the folder is served.
            $name = [IO.Path]::GetFileName($context.Request.Url.LocalPath)
            if (-not $name) { $name = "index.html" }
            $file = Join-Path $site $name
            if (Test-Path $file -PathType Leaf) {
                $type = $types[[IO.Path]::GetExtension($file)]
                $answer.ContentType = if ($type) { $type } else { "application/octet-stream" }
                $answer.Headers.Add("Cache-Control", "no-cache")
                $bytes = [IO.File]::ReadAllBytes($file)
                $answer.ContentLength64 = $bytes.Length
                $answer.OutputStream.Write($bytes, 0, $bytes.Length)
            } else {
                $answer.StatusCode = 404
            }
        } catch {
            # The browser closed the connection early. The next request is fine.
            Write-Verbose $_
        } finally {
            $answer.Close()
        }
    }
} finally {
    $listener.Close()
}
