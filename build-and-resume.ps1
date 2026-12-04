param(
    # Pass the complete Cargo command as one quoted value when invoking this
    # script from PowerShell.  A bare `--locked` would otherwise be parsed as
    # a wrapper parameter, while comma-separated values arrive as one literal
    # Cargo argument.  The normalization below accepts both forms.
    [string[]] $CargoArguments = @('build', '--release', '--locked', '--features', 'game', '--bin', 'dishonored2-rust'),
    [string] $SessionId,
    [string] $ThreadId,
    [string] $ResumePrompt = 'The build you started has finished. Inspect the recorded result and continue the task without repeating the build.'
)

$ErrorActionPreference = 'Stop'
$normalizedCargoArguments = $CargoArguments
if ($CargoArguments.Count -eq 1 -and $CargoArguments[0] -match '\s|,') {
    $rawCargoArguments = $CargoArguments[0].Trim()
    if ($rawCargoArguments.Contains(',')) {
        $normalizedCargoArguments = @($rawCargoArguments.Split(',') | ForEach-Object { $_.Trim().Trim("'").Trim('"') } | Where-Object { $_ })
    }
    else {
        $normalizedCargoArguments = @([regex]::Matches($rawCargoArguments, '"[^"]*"|\S+') | ForEach-Object { $_.Value.Trim('"') })
    }
}
$repo = Split-Path -Parent $MyInvocation.MyCommand.Path
$logDirectory = Join-Path $repo 'logs'
$logPath = Join-Path $logDirectory 'build-and-resume.log'
$resumeLogPath = Join-Path $logDirectory 'build-and-resume-chat.log'

New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null

$commandText = $normalizedCargoArguments -join ' '
$isDebugBuild = $commandText -match '(?i)(^|\s)build(\s|$)' -and $commandText -notmatch '(?i)(^|\s)--release(\s|$)'
if ($isDebugBuild) {
    $binaryPath = Join-Path $repo 'target\debug\dishonored2-rust.exe'
    if (Test-Path -LiteralPath $binaryPath) {
        $trackedInputs = @(
            (Join-Path $repo 'Cargo.toml'),
            (Join-Path $repo 'Cargo.lock'),
            (Join-Path $repo 'build.rs')
        ) + @(Get-ChildItem (Join-Path $repo 'src') -Recurse -File -Include '*.rs' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)
        $newestInput = $trackedInputs |
            Where-Object { Test-Path -LiteralPath $_ } |
            ForEach-Object { Get-Item -LiteralPath $_ } |
            Sort-Object LastWriteTimeUtc -Descending |
            Select-Object -First 1
        $binary = Get-Item -LiteralPath $binaryPath
        if ($newestInput -and $binary.LastWriteTimeUtc -lt $newestInput.LastWriteTimeUtc) {
            "STALE DEBUG ARTIFACT: cleaning dishonored2-rust before build; binary=$($binary.LastWriteTimeUtc.ToString('o')) source=$($newestInput.LastWriteTimeUtc.ToString('o')) path=$($newestInput.FullName)" |
                Set-Content -LiteralPath $logPath
            & cargo clean -p dishonored2-rust *>&1 | Tee-Object -FilePath $logPath -Append
            if ($LASTEXITCODE -ne 0) {
                throw "cargo clean -p dishonored2-rust failed with exit code $LASTEXITCODE"
            }
        }
    }
}

Push-Location $repo
try {
    # Cargo writes ordinary compiler progress and diagnostics to stderr. Do
    # not let PowerShell's terminating native-error policy abort the wrapper
    # before Cargo publishes its real exit code.
    $previousErrorAction = $ErrorActionPreference
    $hasNativeErrorPreference = $null -ne (Get-Variable PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue)
    $previousNativeErrorPreference = if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference } else { $false }
    $ErrorActionPreference = 'Continue'
    if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $false }
    try {
        & cargo @normalizedCargoArguments *>&1 | Tee-Object -FilePath $logPath -Append
        $buildExitCode = $LASTEXITCODE
    }
    finally {
        if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $previousNativeErrorPreference }
        $ErrorActionPreference = $previousErrorAction
    }
}
finally {
    Pop-Location
}

# Cargo can report a clean dev build while a stale hard-linked binary remains
# in target/debug (for example after a worktree switch or clock skew). Never
# publish that as a successful executable build: the notification must name a
# binary that is at least as new as the source it claims to contain.
$commandText = $normalizedCargoArguments -join ' '
$isDebugBuild = $commandText -match '(?i)(^|\s)build(\s|$)' -and $commandText -notmatch '(?i)(^|\s)--release(\s|$)'
if ($buildExitCode -eq 0 -and $isDebugBuild) {
    # This wrapper's normal debug target is the gameplay executable. Validate
    # it even when PowerShell normalized the --bin value into one string.
    $binaryPath = Join-Path $repo 'target\debug\dishonored2-rust.exe'
    if (Test-Path -LiteralPath $binaryPath) {
        $trackedInputs = @(
            (Join-Path $repo 'Cargo.toml'),
            (Join-Path $repo 'Cargo.lock'),
            (Join-Path $repo 'build.rs')
        ) + @(Get-ChildItem (Join-Path $repo 'src') -Recurse -File -Include '*.rs' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)
        $newestInput = $trackedInputs |
            Where-Object { Test-Path -LiteralPath $_ } |
            ForEach-Object { Get-Item -LiteralPath $_ } |
            Sort-Object LastWriteTimeUtc -Descending |
            Select-Object -First 1
        $binary = Get-Item -LiteralPath $binaryPath
        if ($newestInput -and $binary.LastWriteTimeUtc -lt $newestInput.LastWriteTimeUtc) {
            Add-Content -LiteralPath $logPath -Value ("ERROR: requested binary is stale: {0:o} < newest source {1:o} ({2})" -f $binary.LastWriteTimeUtc, $newestInput.LastWriteTimeUtc, $newestInput.FullName)
            $buildExitCode = 101
        }
    }
}

$result = if ($buildExitCode -eq 0) { 'succeeded' } else { 'failed' }
$prompt = @"
$ResumePrompt

Build result: $result (exit code $buildExitCode).
Build log: $logPath
Repository: $repo
Do not start another build just to check this result. Continue with useful work.
"@

$ThreadId = if ([string]::IsNullOrWhiteSpace($ThreadId)) { $env:CODEX_THREAD_ID } else { $ThreadId }
if ([string]::IsNullOrWhiteSpace($ThreadId)) {
    $codexHome = if ([string]::IsNullOrWhiteSpace($env:CODEX_HOME)) {
        Join-Path $env:USERPROFILE '.codex'
    } else {
        $env:CODEX_HOME
    }
    $lock = Get-ChildItem (Join-Path $codexHome 'thread-writer-locks') -Filter '*.lock' -File -ErrorAction SilentlyContinue |
        Where-Object { $_.BaseName -ne '.coordination' } |
        Select-Object -First 1
    if ($lock) {
        $ThreadId = $lock.BaseName
    }
}
if (-not [string]::IsNullOrWhiteSpace($ThreadId)) {
    $packageRoots = @(
        (Join-Path $env:ProgramFiles 'WindowsApps'),
        'D:\WindowsApps'
    )
    $packageDirectories = foreach ($root in $packageRoots) {
        Get-ChildItem $root -Directory -Filter 'OpenAI.Codex_*' -ErrorAction SilentlyContinue
    }
    $packageRoot = $packageDirectories | Sort-Object Name -Descending | Select-Object -First 1
    $serverSource = if ($packageRoot) {
        Join-Path $packageRoot.FullName 'app\resources\plugins\openai-bundled\plugins\codex-app-tools\server.mjs'
    }
    $serverCopy = Join-Path $env:TEMP 'codex-app-tools-server.mjs'
    if ($serverSource -and (Test-Path -LiteralPath $serverSource)) {
        [IO.File]::WriteAllBytes($serverCopy, [IO.File]::ReadAllBytes($serverSource))
    }
    $notifier = Join-Path $repo 'tools\codex-app-notify.mjs'
    $serverArgument = if (Test-Path -LiteralPath $serverCopy) {
        @('--server-path', $serverCopy)
    } elseif (-not [string]::IsNullOrWhiteSpace($env:CODEX_APP_TOOLS_SERVER_PATH) -and
        (Test-Path -LiteralPath $env:CODEX_APP_TOOLS_SERVER_PATH)) {
        @('--server-path', $env:CODEX_APP_TOOLS_SERVER_PATH)
    } else { @() }
    if ($serverArgument.Count -gt 0) {
        & node $notifier --thread-id $ThreadId --message $prompt @serverArgument *> $resumeLogPath
        $notifyExitCode = $LASTEXITCODE
        if ($notifyExitCode -eq 0) { exit $buildExitCode }
        Write-Warning "Native Codex MCP notification failed for thread $ThreadId; trying the local queue. Log: $resumeLogPath"
    }
}
else {
    Set-Content -LiteralPath $resumeLogPath -Value "Native Codex notification skipped: no thread ID was available. Pass -ThreadId or set CODEX_THREAD_ID."
    Write-Error "Native Codex notification skipped: no thread ID was available. Log: $resumeLogPath"
    exit $buildExitCode
}

$codexCommand = Get-Command codex.exe -ErrorAction SilentlyContinue
if ($null -eq $codexCommand) { $codexCommand = Get-Command codex -ErrorAction SilentlyContinue }
if ($null -ne $codexCommand) {
    & $codexCommand.Source queue --thread $ThreadId --message $prompt --resume *> $resumeLogPath
    $queueExitCode = $LASTEXITCODE
    if ($queueExitCode -eq 0) { exit $buildExitCode }
}
Set-Content -LiteralPath $resumeLogPath -Value "Codex notification failed: neither native MCP nor local queue succeeded. Thread: $ThreadId"
Write-Error "Codex notification failed for thread $ThreadId. Log: $resumeLogPath"
exit $buildExitCode
