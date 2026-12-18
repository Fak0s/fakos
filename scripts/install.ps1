$ErrorActionPreference = "Stop"

$Repo = if ($env:FAKOS_REPO) { $env:FAKOS_REPO } else { "Fak0s/fakos" }
$Version = if ($env:FAKOS_VERSION) { $env:FAKOS_VERSION } else { "latest" }
$InstallDir = if ($env:FAKOS_INSTALL_DIR) { $env:FAKOS_INSTALL_DIR } else { Join-Path $env:USERPROFILE ".local\bin" }

if ([string]::IsNullOrWhiteSpace($Repo)) {
  throw "Set FAKOS_REPO to Fak0s/fakos, or run the installer from a GitHub Release."
}

$arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
switch ($arch) {
  "X64" { $target = "x86_64-pc-windows-msvc" }
  "Arm64" { $target = "aarch64-pc-windows-msvc" }
  default { throw "Unsupported CPU architecture: $arch" }
}

if ($Version -eq "latest") {
  $base = "https://github.com/$Repo/releases/latest/download"
} else {
  $tag = if ($Version.StartsWith("v")) { $Version } else { "v$Version" }
  $base = "https://github.com/$Repo/releases/download/$tag"
}

$archive = "fakos-$target.zip"
$tmpdir = Join-Path ([System.IO.Path]::GetTempPath()) ("fakos-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmpdir | Out-Null

try {
  $sumsPath = Join-Path $tmpdir "SHA256SUMS"
  $archivePath = Join-Path $tmpdir $archive
  Invoke-WebRequest -Uri "$base/SHA256SUMS" -OutFile $sumsPath
  try {
    Invoke-WebRequest -Uri "$base/$archive" -OutFile $archivePath
  } catch {
    if ($target -eq "aarch64-pc-windows-msvc") {
      $target = "x86_64-pc-windows-msvc"
      $archive = "fakos-$target.zip"
      $archivePath = Join-Path $tmpdir $archive
      Invoke-WebRequest -Uri "$base/$archive" -OutFile $archivePath
    } else {
      throw
    }
  }

  $expected = $null
  foreach ($line in Get-Content $sumsPath) {
    $parts = $line -split "\s+"
    if ($parts.Length -ge 2 -and $parts[1] -eq $archive) {
      $expected = $parts[0].ToLowerInvariant()
      break
    }
  }
  if (-not $expected) {
    throw "SHA256SUMS has no entry for $archive."
  }

  $actual = (Get-FileHash -Algorithm SHA256 -Path $archivePath).Hash.ToLowerInvariant()
  if ($actual -ne $expected) {
    throw "Checksum mismatch for $archive."
  }

  Expand-Archive -Path $archivePath -DestinationPath $tmpdir -Force
  $binary = Join-Path $tmpdir "fakos-$target\fakos.exe"
  if (-not (Test-Path $binary)) {
    throw "The archive did not contain fakos.exe."
  }

  New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
  Copy-Item -Path $binary -Destination (Join-Path $InstallDir "fakos.exe") -Force
  Write-Host "Installed fakos to $(Join-Path $InstallDir 'fakos.exe')"

  $pathParts = $env:PATH -split ";"
  if ($pathParts -notcontains $InstallDir) {
    Write-Host "Add $InstallDir to PATH, then run: fakos"
  }
} finally {
  Remove-Item -Recurse -Force $tmpdir -ErrorAction SilentlyContinue
}
