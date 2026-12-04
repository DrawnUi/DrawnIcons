# The browser build: dist\ holds the page, DrawnIcons.js / .wasm, the assets and drawnui_host.js,
# every file at an address that changes with its content (a returning visitor never runs a cached
# script against a new wasm, nor sees an old icon file).
#   dev\build-web.ps1                 (emsdk at $env:EMSDK, else C:\Dev\Tools\emsdk)
param([string]$Emsdk = $(if ($env:EMSDK) { $env:EMSDK } else { "C:\Dev\Tools\emsdk" }))
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
$savedPath = $env:PATH
try {
    $env:EMSDK_QUIET = "1"
    & "$Emsdk\emsdk_env.ps1" | Out-Null
    cargo build --release --target wasm32-unknown-emscripten
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $built = "target\wasm32-unknown-emscripten\release"
    if (Test-Path dist) { Remove-Item dist -Recurse -Force }
    New-Item -ItemType Directory -Force dist | Out-Null
    Copy-Item "$built\DrawnIcons.js", "$built\DrawnIcons.wasm" dist -Force
    Copy-Item web\*, assets dist -Recurse -Force
    # The page script of the drawnui version this build linked: it and the wasm speak one protocol.
    $drawnui = (cargo metadata --format-version 1 | ConvertFrom-Json).packages | Where-Object name -eq "drawnui"
    Copy-Item (Join-Path (Split-Path $drawnui.manifest_path) "web\drawnui_host.js") dist -Force

    $stamp = { param($file) (Get-FileHash "dist\$file" -Algorithm SHA256).Hash.Substring(0, 12).ToLower() }
    $glue = Get-Content dist\DrawnIcons.js -Raw
    if (-not $glue.Contains('"DrawnIcons.wasm"')) { throw "the glue no longer names DrawnIcons.wasm" }
    [IO.File]::WriteAllText("$root\dist\DrawnIcons.js", $glue.Replace('"DrawnIcons.wasm"', "`"DrawnIcons.wasm?v=$(& $stamp DrawnIcons.wasm)`""))
    # Assets the app loads (fonts, the icon file, the logo): the host asks for each with its stamp.
    $versions = [ordered]@{}
    foreach ($file in Get-ChildItem dist\assets -Recurse -File) {
        $relative = [IO.Path]::GetRelativePath("$root\dist", $file.FullName).Replace('\', '/')
        $versions[$relative] = & $stamp $relative
    }
    $map = "<script>window.duiAssetVersions = $(ConvertTo-Json $versions -Compress);</script>`n    "
    $page = (Get-Content dist\index.html -Raw).
        Replace('src="DrawnIcons.js"', "src=`"DrawnIcons.js?v=$(& $stamp DrawnIcons.js)`"").
        Replace('<script src="drawnui_host.js"></script>', "$map<script src=`"drawnui_host.js?v=$(& $stamp drawnui_host.js)`"></script>").
        Replace('href="favicon.ico"', "href=`"favicon.ico?v=$(& $stamp favicon.ico)`"").
        Replace('og.png?v=OGSTAMP', "og.png?v=$(& $stamp og.png)")
    [IO.File]::WriteAllText("$root\dist\index.html", $page)
    # The wasm at the highest brotli level, sent by functions\DrawnIcons.wasm.js.
    node -e "const z=require('zlib'),fs=require('fs'),b=fs.readFileSync('dist/DrawnIcons.wasm');fs.writeFileSync('dist/DrawnIcons.wasm.br',z.brotliCompressSync(b,{params:{[z.constants.BROTLI_PARAM_QUALITY]:11,[z.constants.BROTLI_PARAM_LGWIN]:24,[z.constants.BROTLI_PARAM_SIZE_HINT]:b.length}}))"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $wasm = (Get-Item dist\DrawnIcons.wasm).Length
    Write-Host ("web build: $root\dist  (wasm {0:N1} MB, {1:N1} MB brotli)" -f ($wasm / 1MB), ((Get-Item dist\DrawnIcons.wasm.br).Length / 1MB))
}
finally {
    $env:PATH = $savedPath
    Pop-Location
}
