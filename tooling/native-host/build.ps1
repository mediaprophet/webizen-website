# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
param(
  [string]$OutputDir = "$PSScriptRoot/../../site/pkg/native-world",
  [string]$Bindgen = $(if ($env:WASM_BINDGEN_BIN) { $env:WASM_BINDGEN_BIN } else { 'wasm-bindgen' }),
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
    $identityYaml = Join-Path $out 'runtime-identity.q42.yaml'
    $wasmPath = Join-Path $out 'webizen_world_bg.wasm'
    $loaderPath = Join-Path $out 'webizen_world.js'
    $lockPath = Join-Path $crate 'Cargo.lock'
    if ((Test-Path -LiteralPath $identityYaml) -and (Test-Path -LiteralPath $wasmPath) -and (Test-Path -LiteralPath $loaderPath) -and (Test-Path -LiteralPath $lockPath)) {
      $rawYaml = Get-Content -LiteralPath $identityYaml -Raw
      $curFp = Get-NativeSourceFingerprint -RootDir $repoRoot -NativeDir $nativeRoot
      $curLock = (Get-FileHash -LiteralPath $lockPath -Algorithm SHA256).Hash.ToLowerInvariant()
      if ($rawYaml.Contains($curFp) -and $rawYaml.Contains($curLock)) {
        Write-Output "Skipping native-world WASM build: host_source_fingerprint and Cargo.lock unchanged ($($curFp.Substring(0, 12)))."
        return
      }
    }
  }
  $targetDir = if ($env:WEBIZEN_WASM_TARGET_DIR) { $env:WEBIZEN_WASM_TARGET_DIR } else { Join-Path $repoRoot 'target-production-core-wasm' }
  $env:CARGO_TARGET_DIR = $targetDir
  if ($env:WEBIZEN_RUST_TOOLCHAIN) {
    $env:RUSTUP_TOOLCHAIN = $env:WEBIZEN_RUST_TOOLCHAIN
  }
  $env:RUSTFLAGS = '-C target-feature=+simd128 -C link-arg=-zstack-size=8388608 -C link-arg=--max-memory=1073741824 --cfg getrandom_backend="wasm_js"'
  $bindgenCmd = Get-Command $Bindgen -ErrorAction SilentlyContinue
  if (-not $bindgenCmd -and -not (Test-Path -LiteralPath $Bindgen)) {
    throw "wasm-bindgen CLI required; set WASM_BINDGEN_BIN or pass -Bindgen (checked: $Bindgen)"
  }
  $resolvedBindgen = if ($bindgenCmd) { $bindgenCmd.Source } else { [IO.Path]::GetFullPath($Bindgen) }
  $expectedBindgenVer = if ($env:WEBIZEN_WASM_BINDGEN_VERSION) { $env:WEBIZEN_WASM_BINDGEN_VERSION } else { 'wasm-bindgen 0.2.129' }
  $version = (& $resolvedBindgen --version).Trim()
  if (($env:WEBIZEN_ALLOW_ANY_BINDGEN -ne '1') -and ($version -ne $expectedBindgenVer)) {
    throw "Expected $expectedBindgenVer, found $version (set WEBIZEN_WASM_BINDGEN_VERSION or WEBIZEN_ALLOW_ANY_BINDGEN=1 to override)"
  }
  [string[]]$cargoProfileArgs = if ($FastDev) { '--profile', 'wasm-dev' } else { @('--release') }
  $profileFolder = if ($FastDev) { 'wasm-dev' } else { 'release' }
  $wasmArtifact = Join-Path $targetDir "wasm32-unknown-unknown/$profileFolder/webizen_world_host.wasm"
  Push-Location $crate
  try {
    & cargo build --target wasm32-unknown-unknown @cargoProfileArgs --locked
    if ($LASTEXITCODE -ne 0) { throw 'Native world WASM compilation failed' }
    & $resolvedBindgen $wasmArtifact --target web --out-dir $out --out-name webizen_world --remove-name-section --remove-producers-section
    if ($LASTEXITCODE -ne 0) { throw 'Native world binding generation failed' }
  } finally { Pop-Location }
  $receiptArgs = @("--output", $out, "--bindgen", $resolvedBindgen)
  if ($LocalPreview) { $receiptArgs += "--local-preview" }
  $pythonCmd = if (Get-Command python3 -ErrorAction SilentlyContinue) { 'python3' } else { 'python' }
  & $pythonCmd "$PSScriptRoot/receipt.py" @receiptArgs
  if ($LASTEXITCODE -ne 0) { throw 'Build receipt generation failed' }
} finally {
  $env:CARGO_TARGET_DIR = $oldTarget
  $env:RUSTFLAGS = $oldFlags
  $env:RUSTUP_TOOLCHAIN = $oldToolchain
}
