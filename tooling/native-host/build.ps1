# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
# Portable PowerShell WASM build & QECP-signed runtime-identity.q42.yaml receipt wrapper.
param(
  [string]$OutputDir = "$PSScriptRoot/../../site/pkg/native-world",
  [string]$Bindgen = $(if ($env:WASM_BINDGEN_BIN) { $env:WASM_BINDGEN_BIN } else { 'wasm-bindgen' }),
  [switch]$LocalPreview,
  [switch]$FastDev,
  [switch]$SkipIfUnchanged,
  [switch]$Gate
)
$ErrorActionPreference = 'Stop'
$repoRoot = [IO.Path]::GetFullPath("$PSScriptRoot/../..")
$workspaceRoot = [IO.Path]::GetFullPath("$repoRoot/..")
$nativeRoot = Join-Path $repoRoot 'native'
$crate = [IO.Path]::GetFullPath("$PSScriptRoot/../../native/world-host")
$gisChunkDir = Join-Path $repoRoot 'native/crates/world-gis-chunk'
$workerChunkDir = Join-Path $repoRoot 'native/crates/world-worker-chunk'
$out = [IO.Path]::GetFullPath($OutputDir)
$oldTarget = $env:CARGO_TARGET_DIR
$oldFlags = $env:RUSTFLAGS
$oldEncodedFlags = $env:CARGO_ENCODED_RUSTFLAGS
$oldToolchain = $env:RUSTUP_TOOLCHAIN
$oldPinEd = $env:WEBIZEN_TRUSTED_RUNTIME_ED25519_PUBKEY_HEX
$oldPinEdPk = $env:WEBIZEN_TRUSTED_RUNTIME_ED25519_PK_HEX
$oldPinMl = $env:WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PUBKEY_SHA256
$oldPinMlPk = $env:WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PK_SHA256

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
  $identityYaml = Join-Path $out 'runtime-identity.q42.yaml'
  $legacyIdentityJson = Join-Path $out 'runtime-identity.json'
  if (Test-Path -LiteralPath $legacyIdentityJson) {
    Remove-Item -LiteralPath $legacyIdentityJson -Force
  }

  if ($SkipIfUnchanged) {
    $servedFiles = @(
      (Join-Path $out 'webizen_world_bg.wasm'),
      (Join-Path $out 'webizen_world.js'),
      (Join-Path $out 'webizen_gis_bg.wasm'),
      (Join-Path $out 'webizen_gis.js'),
      (Join-Path $out 'webizen_worker_bg.wasm'),
      (Join-Path $out 'webizen_worker.js')
    )
    $lockPath = Join-Path $crate 'Cargo.lock'
    $allPresent = (Test-Path -LiteralPath $identityYaml) -and (Test-Path -LiteralPath $lockPath)
    foreach ($sf in $servedFiles) { if (-not (Test-Path -LiteralPath $sf)) { $allPresent = $false } }
    if ($allPresent) {
      $rawYaml = Get-Content -LiteralPath $identityYaml -Raw
      $curFp = Get-NativeSourceFingerprint -RootDir $repoRoot -NativeDir $nativeRoot
      $curLock = (Get-FileHash -LiteralPath $lockPath -Algorithm SHA256).Hash.ToLowerInvariant()
      $chunkManifestLines = @()
      foreach ($relM in @(
        'native/crates/world-gis-chunk/Cargo.toml',
        'native/crates/world-gis-chunk/Cargo.lock',
        'native/crates/world-worker-chunk/Cargo.toml',
        'native/crates/world-worker-chunk/Cargo.lock'
      )) {
        $mp = Join-Path $repoRoot $relM
        if (Test-Path -LiteralPath $mp) {
          $mh = (Get-FileHash -LiteralPath $mp -Algorithm SHA256).Hash.ToLowerInvariant()
          $chunkManifestLines += "${relM}:${mh}"
        }
      }
      $shaObj = [Security.Cryptography.SHA256]::Create()
      try {
        $curChunkFp = ([BitConverter]::ToString($shaObj.ComputeHash([Text.Encoding]::UTF8.GetBytes([string]::Join("`n", $chunkManifestLines))))).Replace('-', '').ToLowerInvariant()
      } finally { $shaObj.Dispose() }
      $servedHashesOk = $true
      foreach ($sf in $servedFiles) {
        $sh = (Get-FileHash -LiteralPath $sf -Algorithm SHA256).Hash.ToLowerInvariant()
        if (-not $rawYaml.Contains($sh)) { $servedHashesOk = $false }
      }
      if ($servedHashesOk -and $rawYaml.Contains($curFp) -and $rawYaml.Contains($curLock) -and $rawYaml.Contains($curChunkFp) -and $rawYaml.Contains('wasm_chunks:') -and $rawYaml.Contains('qecp_signature:')) {
        Write-Output "Skipping native-world WASM build: signed runtime-identity.q42.yaml, source, chunk manifests, Cargo.lock, and all 6 on-disk chunk SHA-256s unchanged ($($curFp.Substring(0, 12)))."
        return
      }
    }
  }

  $targetDir = if ($env:WEBIZEN_WASM_TARGET_DIR) { $env:WEBIZEN_WASM_TARGET_DIR } else { Join-Path $repoRoot 'target-production-core-wasm' }
  $env:CARGO_TARGET_DIR = $targetDir
  if ($env:WEBIZEN_RUST_TOOLCHAIN) {
    $env:RUSTUP_TOOLCHAIN = $env:WEBIZEN_RUST_TOOLCHAIN
  }
  $remapRoot = ($workspaceRoot.Replace('\', '/').TrimEnd('/')) + '/'
  $env:RUSTFLAGS = "-C target-feature=+simd128 -C link-arg=-zstack-size=8388608 -C link-arg=--max-memory=1073741824 --cfg getrandom_backend=`"wasm_js`" --remap-path-prefix=$remapRoot=@/"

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
  $lockArgs = @()
  if ($env:WEBIZEN_UNLOCKED_BUILD -ne '1') { $lockArgs += '--locked' }
  if ($env:WEBIZEN_OFFLINE_BUILD -eq '1') { $lockArgs += '--offline' }

  function Build-WasmChunk {
    param([string]$CratePath, [string]$ArtifactStem, [string]$OutName)
    $chunkLock = @()
    if (($env:WEBIZEN_UNLOCKED_BUILD -ne '1') -and (Test-Path -LiteralPath (Join-Path $CratePath 'Cargo.lock'))) {
      $chunkLock += '--locked'
    }
    if ($env:WEBIZEN_OFFLINE_BUILD -eq '1') { $chunkLock += '--offline' }
    Push-Location $CratePath
    try {
      & cargo build --lib --target wasm32-unknown-unknown @cargoProfileArgs @chunkLock
      if ($LASTEXITCODE -ne 0) { throw "WASM compilation failed for $OutName" }
      $artifact = Join-Path $targetDir "wasm32-unknown-unknown/$profileFolder/$ArtifactStem.wasm"
      & $resolvedBindgen $artifact --target web --out-dir $out --out-name $OutName --remove-name-section --remove-producers-section
      if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed for $OutName" }
    } finally { Pop-Location }
  }

  $isCiOrGate = $Gate.IsPresent -or ($env:CI -eq 'true') -or ($env:CI -eq '1') -or ($env:GITHUB_ACTIONS -eq 'true') -or ($env:WEBIZEN_RELEASE_GATE -eq '1')
  if ($isCiOrGate -and (-not $env:WEBIZEN_QECP_SIGNING_SEED)) {
    [Console]::Error.WriteLine('ERROR: WEBIZEN_QECP_SIGNING_SEED is required on CI/release gates (fail-closed).')
    exit 2
  }
  if ($env:WEBIZEN_QECP_SIGNING_SEED) {
    $pinArgs = @('--print-pins')
    if ($isCiOrGate) { $pinArgs += '--gate' }
    $savedFlags = $env:RUSTFLAGS
    $savedEncodedFlags = $env:CARGO_ENCODED_RUSTFLAGS
    $savedTargetDir = $env:CARGO_TARGET_DIR
    try {
      Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
      Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
      Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
      $pinJson = (& cargo run --quiet --manifest-path "$crate\Cargo.toml" --bin sign_runtime_identity -- @pinArgs) -join "`n"
      if ($LASTEXITCODE -ne 0) { throw 'sign_runtime_identity --print-pins failed' }
    } finally {
      $env:RUSTFLAGS = $savedFlags
      $env:CARGO_ENCODED_RUSTFLAGS = $savedEncodedFlags
      $env:CARGO_TARGET_DIR = $savedTargetDir
    }
    $pinObj = $pinJson | ConvertFrom-Json
    $pinEdHex = [string]$pinObj.ed25519_pubkey_hex
    $pinMlSha = [string]$pinObj.mldsa87_pubkey_sha256
    if (-not $pinEdHex -or -not $pinMlSha) { throw 'sign_runtime_identity --print-pins returned empty keys' }
    $env:WEBIZEN_TRUSTED_RUNTIME_ED25519_PUBKEY_HEX = $pinEdHex
    $env:WEBIZEN_TRUSTED_RUNTIME_ED25519_PK_HEX = $pinEdHex
    $env:WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PUBKEY_SHA256 = $pinMlSha
    $env:WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PK_SHA256 = $pinMlSha
  }

  Push-Location $crate
  try {
    & cargo build --lib --target wasm32-unknown-unknown @cargoProfileArgs @lockArgs
    if ($LASTEXITCODE -ne 0) { throw 'Native world WASM compilation failed' }
    $wasmArtifact = Join-Path $targetDir "wasm32-unknown-unknown/$profileFolder/webizen_world_host.wasm"
    & $resolvedBindgen $wasmArtifact --target web --out-dir $out --out-name webizen_world --remove-name-section --remove-producers-section
    if ($LASTEXITCODE -ne 0) { throw 'Native world binding generation failed' }
  } finally { Pop-Location }

  if (Test-Path -LiteralPath $gisChunkDir) {
    Build-WasmChunk -CratePath $gisChunkDir -ArtifactStem 'world_gis_chunk' -OutName 'webizen_gis'
  }
  if (Test-Path -LiteralPath $workerChunkDir) {
    Build-WasmChunk -CratePath $workerChunkDir -ArtifactStem 'world_worker_chunk' -OutName 'webizen_worker'
  }

  $receiptArgs = @('--output', $out, '--bindgen', $resolvedBindgen)
  if ($LocalPreview) { $receiptArgs += '--local-preview' }
  if ($isCiOrGate) { $receiptArgs += '--gate' }
  $env:CARGO_PROFILE_DEV_DEBUG = '0'
  $env:CARGO_INCREMENTAL = '0'
  $pyExe = $null
  $pyArgs = @()
  if (Get-Command uv -ErrorAction SilentlyContinue) {
    $pyExe = 'uv'
    $pyArgs = @('run', '--no-project', '--with', 'pyyaml', '--with', 'brotli', 'python')
  } else {
    foreach ($cand in @('python', 'python3')) {
      $cmd = Get-Command $cand -ErrorAction SilentlyContinue
      if ($cmd -and ($cmd.Source -notmatch 'WindowsApps')) {
        $pyExe = $cmd.Source; break
      }
    }
  }
  if (-not $pyExe) { throw 'Python 3 (or uv) required for receipt.py' }
  & $pyExe @pyArgs "$PSScriptRoot/receipt.py" @receiptArgs
  if ($LASTEXITCODE -ne 0) { throw 'Build receipt generation failed' }

  if (-not (Test-Path -LiteralPath $identityYaml)) {
    throw "Signed runtime-identity.q42.yaml was not emitted at $identityYaml"
  }
  $emittedYaml = Get-Content -LiteralPath $identityYaml -Raw
  if (-not $emittedYaml.Contains('qecp_signature:')) {
    throw "runtime-identity.q42.yaml is missing mandatory qecp_signature envelope"
  }
  if (Test-Path -LiteralPath $legacyIdentityJson) {
    Remove-Item -LiteralPath $legacyIdentityJson -Force
  }
} finally {
  $env:CARGO_TARGET_DIR = $oldTarget
  $env:RUSTFLAGS = $oldFlags
  $env:CARGO_ENCODED_RUSTFLAGS = $oldEncodedFlags
  $env:RUSTUP_TOOLCHAIN = $oldToolchain
  $env:WEBIZEN_TRUSTED_RUNTIME_ED25519_PUBKEY_HEX = $oldPinEd
  $env:WEBIZEN_TRUSTED_RUNTIME_ED25519_PK_HEX = $oldPinEdPk
  $env:WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PUBKEY_SHA256 = $oldPinMl
  $env:WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PK_SHA256 = $oldPinMlPk
}
