param(
  [string]$OutputDir = "$PSScriptRoot/../../site/pkg/native-world",
  [string]$Bindgen = 'C:/Users/Hp/AppData/Local/.wasm-pack/wasm-bindgen-06a9b89f25ab66ba/wasm-bindgen.exe',
  [switch]$LocalPreview,
  [switch]$FastDev,
  [switch]$SkipIfUnchanged
)
$ErrorActionPreference = 'Stop'
$repoRoot = [IO.Path]::GetFullPath("$PSScriptRoot/../..")
$nativeRoot = Join-Path $repoRoot 'native'
$crate = [IO.Path]::GetFullPath("$PSScriptRoot/../../native/world-host")
$out = [IO.Path]::GetFullPath($OutputDir)
$oldTarget = $env:CARGO_TARGET_DIR
$oldFlags = $env:RUSTFLAGS
$oldToolchain = $env:RUSTUP_TOOLCHAIN

function Get-NativeSourceFingerprint {
  param([string]$RootDir, [string]$NativeDir)
  $files = Get-ChildItem -LiteralPath $NativeDir -Recurse -File -Filter '*.rs' | Where-Object {
    $rel = $_.FullName.Substring($NativeDir.Length).TrimStart('\', '/')
    $parts = $rel -split '[\\/]'
    $dirs = if ($parts.Length -gt 1) { $parts[0..($parts.Length - 2)] } else { @() }
    -not ($dirs | Where-Object { $_ -like 'target*' })
  } | Sort-Object { $_.FullName.Substring($RootDir.Length).TrimStart('\', '/').Replace('\', '/') }

  $pairs = @{}
  $paths = New-Object System.Collections.Generic.List[string]
  foreach ($f in $files) {
    $relPosix = $f.FullName.Substring($RootDir.Length).TrimStart('\', '/').Replace('\', '/')
    $hash = (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $pairs[$relPosix] = $hash
    $paths.Add($relPosix)
  }
  $arr = $paths.ToArray()
  [Array]::Sort($arr, [StringComparer]::Ordinal)
  $lines = foreach ($p in $arr) { "${p}:$($pairs[$p])" }
  $joined = [string]::Join("`n", $lines)
  $bytes = [Text.Encoding]::UTF8.GetBytes($joined)
  $sha = [Security.Cryptography.SHA256]::Create()
  try {
    return ([BitConverter]::ToString($sha.ComputeHash($bytes))).Replace('-', '').ToLowerInvariant()
  } finally {
    $sha.Dispose()
  }
}

try {
  if ($SkipIfUnchanged) {
    $identityPath = Join-Path $out 'runtime-identity.json'
    $wasmPath = Join-Path $out 'webizen_world_bg.wasm'
    $loaderPath = Join-Path $out 'webizen_world.js'
    $lockPath = Join-Path $crate 'Cargo.lock'
    if ((Test-Path -LiteralPath $identityPath) -and (Test-Path -LiteralPath $wasmPath) -and (Test-Path -LiteralPath $loaderPath) -and (Test-Path -LiteralPath $lockPath)) {
      $identity = Get-Content -LiteralPath $identityPath -Raw | ConvertFrom-Json
      $curFp = Get-NativeSourceFingerprint -RootDir $repoRoot -NativeDir $nativeRoot
      $curLock = (Get-FileHash -LiteralPath $lockPath -Algorithm SHA256).Hash.ToLowerInvariant()
      if (($identity.host_source_fingerprint -eq $curFp) -and ($identity.cargo_lock_sha256 -eq $curLock)) {
        Write-Output "Skipping native-world WASM build: host_source_fingerprint and Cargo.lock unchanged ($($curFp.Substring(0, 12)))."
        return
      }
    }
  }
  $env:CARGO_TARGET_DIR = 'C:/github/webizen-website/target-production-core-wasm'
  $env:RUSTUP_TOOLCHAIN = '1.99.1'
  $env:RUSTFLAGS = '-C target-feature=+simd128 -C link-arg=-zstack-size=8388608 -C link-arg=--max-memory=1073741824 --cfg getrandom_backend="wasm_js"'
  if (-not (Test-Path -LiteralPath $Bindgen)) { throw 'Matching wasm-bindgen CLI required; pass its path using -Bindgen' }
  $version = & $Bindgen --version
  if ($version -ne 'wasm-bindgen 0.2.129') { throw "Expected wasm-bindgen 0.2.129, found $version" }
  [string[]]$cargoProfileArgs = if ($FastDev) { '--profile', 'wasm-dev' } else { @('--release') }
  $wasmArtifact = if ($FastDev) {
    'C:/github/webizen-website/target-production-core-wasm/wasm32-unknown-unknown/wasm-dev/webizen_world_host.wasm'
  } else {
    'C:/github/webizen-website/target-production-core-wasm/wasm32-unknown-unknown/release/webizen_world_host.wasm'
  }
  Push-Location $crate
  try {
    & cargo build --target wasm32-unknown-unknown @cargoProfileArgs --offline --locked
    if ($LASTEXITCODE -ne 0) { throw 'Native world WASM compilation failed' }
    & $Bindgen $wasmArtifact --target web --out-dir $out --out-name webizen_world --remove-name-section --remove-producers-section
    if ($LASTEXITCODE -ne 0) { throw 'Native world binding generation failed' }
  } finally { Pop-Location }
  $receiptArgs = @("--output", $out, "--bindgen", $Bindgen)
  if ($LocalPreview) { $receiptArgs += "--local-preview" }
  & python "$PSScriptRoot/receipt.py" @receiptArgs
  if ($LASTEXITCODE -ne 0) { throw 'Build receipt generation failed' }
} finally {
  $env:CARGO_TARGET_DIR = $oldTarget
  $env:RUSTFLAGS = $oldFlags
  $env:RUSTUP_TOOLCHAIN = $oldToolchain
}
