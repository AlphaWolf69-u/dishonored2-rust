param(
    [string]$SourceDirectory = $PSScriptRoot,
    [string]$TargetDirectory = (Join-Path $PSScriptRoot 'target'),
    [switch]$Offline,
    [switch]$InstallOnly,
    [switch]$SkipShaderPreparation
)
$ErrorActionPreference = 'Stop'
$targetRoot = [IO.Path]::GetFullPath($TargetDirectory)
$releaseDirectory = Join-Path $targetRoot 'release'
$gameExecutable = Join-Path $releaseDirectory 'dishonored2-rust.exe'
$pendingExecutable = Join-Path $releaseDirectory 'dishonored2-rust.next.exe'

if (!$InstallOnly) {
    $sourceRoot = (Resolve-Path -LiteralPath $SourceDirectory).Path
    $inventoryScript = Join-Path $sourceRoot 'tools\generate-shader-variant-manifest.ps1'
    if (!(Test-Path -LiteralPath $inventoryScript)) { throw "Missing shader variant inventory generator: $inventoryScript" }
    & powershell -NoProfile -ExecutionPolicy Bypass -File $inventoryScript -SourceDirectory $sourceRoot
    if ($LASTEXITCODE -ne 0) { throw "Shader variant inventory generation failed with exit code $LASTEXITCODE" }
    $snapshot = Join-Path ([IO.Path]::GetTempPath()) ('dh2-release-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $snapshot | Out-Null
    foreach ($item in @('Cargo.toml', 'Cargo.lock', 'src', 'assets')) {
        Copy-Item -LiteralPath (Join-Path $sourceRoot $item) -Destination $snapshot -Recurse
    }
    $manifestPath = Join-Path $snapshot 'Cargo.toml'
    $manifest = [IO.File]::ReadAllText($manifestPath)
    $gameTarget = [regex]::new('(\[\[bin\]\]\s*name\s*=\s*)"dishonored2-rust"')
    if ($gameTarget.Matches($manifest).Count -ne 1) { throw 'Expected one game binary target' }
    $manifest = $gameTarget.Replace($manifest, '$1"dishonored2-rust-build"', 1)
    $manifest = $manifest.Replace('path = "vendor/', 'path = "' + $sourceRoot.Replace('\', '/') + '/vendor/')
    [IO.File]::WriteAllText($manifestPath, $manifest)
    $previousTargetDirectory = $env:CARGO_TARGET_DIR
    try {
        $env:CARGO_TARGET_DIR = $targetRoot
        $arguments = @('build', '--manifest-path', $manifestPath, '--locked', '--release', '--features', 'game', '--bin', 'dishonored2-rust-build', '--bin', 'shader-prepare')
        if ($Offline) { $arguments += '--offline' }
        & cargo @arguments
        if ($LASTEXITCODE -ne 0) { throw "Release game build failed with exit code $LASTEXITCODE" }
        if (!$SkipShaderPreparation) {
            $preparationDirectory = Join-Path $targetRoot 'shader-prepared'
            if (Test-Path -LiteralPath $preparationDirectory) { Remove-Item -LiteralPath $preparationDirectory -Recurse -Force }
            New-Item -ItemType Directory -Path $preparationDirectory | Out-Null
            $preparationExecutable = Join-Path $releaseDirectory 'shader-prepare.exe'
            $previousGameBase = $env:DH2_GAME_BASE
            $previousCache = $env:DH2_SHADER_CACHE_DIR
            $previousShippedCache = $env:DH2_SHADER_SHIPPED_CACHE_DIR
            $previousPreparation = $env:DH2_SHADER_PREPARE
            $previousPreparationManifest = $env:DH2_SHADER_PREPARE_MANIFEST
            $previousOffscreen = $env:DH2_BENCHMARK_OFFSCREEN
            $previousBenchmarkSeconds = $env:DH2_BENCHMARK_SECONDS
            $previousBenchmarkWarmup = $env:DH2_BENCHMARK_WARMUP_SECONDS
            $previousBenchmarkFrames = $env:DH2_BENCHMARK_FRAMES
            $previousPreparationLevel = $env:DH2_SHADER_PREPARE_LEVEL
            $previousPreparationMode = $env:DH2_SHADER_PREPARE_MODE
            $previousPreparationChild = $env:DH2_SHADER_PREPARE_CHILD
            try {
                if (!$env:DH2_GAME_BASE) { $env:DH2_GAME_BASE = Join-Path ${env:ProgramFiles(x86)} 'Steam\steamapps\common\Dishonored2\base' }
                $env:DH2_SHADER_CACHE_DIR = $preparationDirectory
                $env:DH2_SHADER_SHIPPED_CACHE_DIR = Join-Path $preparationDirectory 'no-shipped-cache'
                $env:DH2_SHADER_PREPARE = '1'
                $env:DH2_SHADER_PREPARE_MANIFEST = Join-Path $preparationDirectory 'prepared-variants.txt'
                if (Test-Path -LiteralPath $env:DH2_SHADER_PREPARE_MANIFEST) { Remove-Item -LiteralPath $env:DH2_SHADER_PREPARE_MANIFEST -Force }
                $env:DH2_BENCHMARK_OFFSCREEN = '1'
                $env:DH2_BENCHMARK_SECONDS = '3'
                $env:DH2_BENCHMARK_WARMUP_SECONDS = '0'
                $env:DH2_BENCHMARK_FRAMES = '0,1'
                Remove-Item Env:DH2_SHADER_PREPARE_LEVEL -ErrorAction SilentlyContinue
                Remove-Item Env:DH2_SHADER_PREPARE_MODE -ErrorAction SilentlyContinue
                Remove-Item Env:DH2_SHADER_PREPARE_CHILD -ErrorAction SilentlyContinue
                & $preparationExecutable
                if ($LASTEXITCODE -ne 0) { throw "Shader preparation failed with exit code $LASTEXITCODE" }
            } finally {
                $env:DH2_GAME_BASE = $previousGameBase
                $env:DH2_SHADER_CACHE_DIR = $previousCache
                $env:DH2_SHADER_SHIPPED_CACHE_DIR = $previousShippedCache
                $env:DH2_SHADER_PREPARE = $previousPreparation
                $env:DH2_SHADER_PREPARE_MANIFEST = $previousPreparationManifest
                $env:DH2_BENCHMARK_OFFSCREEN = $previousOffscreen
                $env:DH2_BENCHMARK_SECONDS = $previousBenchmarkSeconds
                $env:DH2_BENCHMARK_WARMUP_SECONDS = $previousBenchmarkWarmup
                $env:DH2_BENCHMARK_FRAMES = $previousBenchmarkFrames
                $env:DH2_SHADER_PREPARE_LEVEL = $previousPreparationLevel
                $env:DH2_SHADER_PREPARE_MODE = $previousPreparationMode
                $env:DH2_SHADER_PREPARE_CHILD = $previousPreparationChild
            }
            $preparedShaders = @(Get-ChildItem -LiteralPath $preparationDirectory -Filter '*.bin' -File -ErrorAction SilentlyContinue)
            if ($preparedShaders.Count -eq 0) { throw 'Shader preparation completed without producing D3D12 shader records' }
            $preparedManifest = Join-Path $preparationDirectory 'prepared-variants.txt'
            if (!(Test-Path -LiteralPath $preparedManifest)) { throw 'Shader preparation completed without producing its concrete variant manifest' }
            $preparedVariants = @(Get-Content -LiteralPath $preparedManifest | Where-Object { $_ -and $_ -notmatch '^\s*#' } | Sort-Object -Unique)
            if ($preparedVariants.Count -eq 0) { throw 'Shader preparation produced an empty concrete variant manifest' }
            $sourceInventory = Join-Path $snapshot 'assets\shaders\shader-variant-manifest.txt'
            $preparedSet = @{}
            foreach ($variant in $preparedVariants) { $preparedSet[$variant] = $true }
            $missingStatic = @(
                Get-Content -LiteralPath $sourceInventory |
                    Where-Object { $_ -and $_ -notmatch '^\s*#' } |
                    ForEach-Object {
                        $fields = $_ -split '\|', 4
                        if ($fields.Count -eq 4 -and $fields[3] -notlike 'family:*') {
                            $key = "$($fields[0])|$($fields[3])"
                            if (!$preparedSet.ContainsKey($key)) { $key }
                        }
                    } |
                    Sort-Object -Unique
            )
            if ($missingStatic.Count -gt 0) {
                throw "Offline preparation missed registered static variants: $($missingStatic -join ', ')"
            }
            $shippedDirectory = Join-Path $snapshot 'assets\shaders\dx12-cache'
            Write-Output "Shader inventory: $($preparedShaders.Count) concrete records prepared offline across $($preparedVariants.Count) variants"
            foreach ($record in $preparedShaders) {
                $bytes = [IO.File]::ReadAllBytes($record.FullName)
                if ($bytes.Length -lt 16) { throw "Invalid shader record: $($record.Name)" }
                $keyLength = [BitConverter]::ToInt64($bytes, 0)
                if ($keyLength -le 0 -or $keyLength -gt $bytes.Length - 8 -or $bytes.Length -le 8 + $keyLength) {
                    throw "Invalid shader record key: $($record.Name)"
                }
            }
            if (Test-Path -LiteralPath $shippedDirectory) {
                Get-ChildItem -LiteralPath $shippedDirectory -Filter '*.bin' -File | Remove-Item -Force
            }
            New-Item -ItemType Directory -Path $shippedDirectory -Force | Out-Null
            Copy-Item -Path (Join-Path $preparationDirectory '*.bin') -Destination $shippedDirectory -Force
            Copy-Item -LiteralPath $preparedManifest -Destination (Join-Path $snapshot 'assets\shaders\shader-variant-prepared.txt') -Force
            Get-ChildItem -LiteralPath $shippedDirectory -File | ForEach-Object { $_.IsReadOnly = $true }
        }
    } finally {
        $env:CARGO_TARGET_DIR = $previousTargetDirectory
    }
    # Keep the snapshot: CARGO_MANIFEST_DIR locates runtime assets there.
    [IO.File]::Copy((Join-Path $releaseDirectory 'dishonored2-rust-build.exe'), $pendingExecutable, $true)
}

if (!(Test-Path -LiteralPath $pendingExecutable)) { throw "No pending release: $pendingExecutable" }
try {
    if (Test-Path -LiteralPath $gameExecutable) {
        [IO.File]::Replace($pendingExecutable, $gameExecutable, [NullString]::Value)
    } else {
        [IO.File]::Move($pendingExecutable, $gameExecutable)
    }
} catch {
    $installError = $_.Exception.InnerException
    if (!$installError) { $installError = $_.Exception }
    if (($installError.HResult -band 0xffff) -notin @(5, 32, 33)) { throw }
    $running = Get-Process -Name dishonored2-rust -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $gameExecutable }
    if (!$running) { throw }
    Write-Output "Release built: $pendingExecutable"
    Write-Output 'The game is running. After closing it, run build-game.ps1 -InstallOnly to install this release.'
    return
}
Write-Output "Release game ready: $gameExecutable"
