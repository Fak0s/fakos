$ErrorActionPreference = "Stop"

$target = $args[0]
if (-not $target) {
  throw "target triple required"
}

$root = Split-Path -Parent $PSScriptRoot
$bin = Join-Path $root "target\$target\release\fakos.exe"
$stage = Join-Path $root "dist\stage\fakos-$target"
$archive = Join-Path $root "dist\fakos-$target.zip"

if (-not (Test-Path $bin)) {
  throw "Missing release binary: $bin"
}

if (Test-Path $stage) {
  Remove-Item -Recurse -Force $stage
}
New-Item -ItemType Directory -Path $stage -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $root "dist") -Force | Out-Null
Copy-Item $bin, (Join-Path $root "LICENSE"), (Join-Path $root "README.md") -Destination $stage
if (Test-Path $archive) {
  Remove-Item -Force $archive
}
Compress-Archive -Path $stage -DestinationPath $archive
