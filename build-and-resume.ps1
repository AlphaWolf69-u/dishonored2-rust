param(
    [string[]] $CargoArguments = @('build', '--release', '--locked', '--features', 'game', '--bin', 'dishonored2-rust'),
    [string] $SessionId,
    [string] $ThreadId,
    [string] $ResumePrompt = 'The build you started has finished. Inspect the recorded result and continue the task without repeating the build.'
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $MyInvocation.MyCommand.Path
$logDirectory = Join-Path $repo 'logs'
# A diagnostic target can run beside the release build. Keep their results
# separate so each notification links to the log for its own command.
if ($SessionId) {
    if ($SessionId -notmatch '^[A-Za-z0-9_-]+$') { throw 'Invalid build session name' }
    $logDirectory = Join-Path $logDirectory $SessionId
}
$logPath = Join-Path $logDirectory 'build-and-resume.log'
$notificationLogPath = Join-Path $logDirectory 'build-and-resume-notify.log'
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

New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null

function Resolve-ThreadId {
    if (-not [string]::IsNullOrWhiteSpace($script:ThreadId)) { return $script:ThreadId }
    if (-not [string]::IsNullOrWhiteSpace($env:CODEX_THREAD_ID)) { return $env:CODEX_THREAD_ID }
    $codexHome = if ([string]::IsNullOrWhiteSpace($env:CODEX_HOME)) { Join-Path $env:USERPROFILE '.codex' } else { $env:CODEX_HOME }
    $lockDirectory = Join-Path $codexHome 'thread-writer-locks'
    $lock = if (Test-Path -LiteralPath $lockDirectory) {
        Get-ChildItem $lockDirectory -Filter '*.lock' -File -ErrorAction SilentlyContinue |
            Where-Object { $_.BaseName -ne '.coordination' } |
            Select-Object -First 1
    }
    if ($lock) { return $lock.BaseName }
    return $null
}

function Get-NotifierContext {
    $packageRoots = @((Join-Path $env:ProgramFiles 'WindowsApps'), 'D:\WindowsApps')
    $packageDirectories = foreach ($root in $packageRoots) {
        if (Test-Path -LiteralPath $root) { Get-ChildItem $root -Directory -Filter 'OpenAI.Codex_*' -ErrorAction SilentlyContinue }
    }
    $packageRoot = $packageDirectories | Sort-Object Name -Descending | Select-Object -First 1
    $serverSource = if ($packageRoot) { Join-Path $packageRoot.FullName 'app\resources\plugins\openai-bundled\plugins\codex-app-tools\server.mjs' }
    if (-not ($serverSource -and (Test-Path -LiteralPath $serverSource))) {
        $chatProcess = Get-CimInstance Win32_Process -Filter "Name='ChatGPT.exe'" -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($chatProcess -and $chatProcess.CommandLine -match '"(?<appRoot>C:\\Program Files\\WindowsApps\\[^" ]+\\app)\\') {
            $serverSource = Join-Path $Matches.appRoot 'resources\plugins\openai-bundled\plugins\codex-app-tools\server.mjs'
        }
    }
    $serverCopy = Join-Path $env:TEMP 'codex-app-tools-server.mjs'
    if ($serverSource -and (Test-Path -LiteralPath $serverSource)) {
        [IO.File]::WriteAllBytes($serverCopy, [IO.File]::ReadAllBytes($serverSource))
    }
    $serverPath = if (Test-Path -LiteralPath $serverCopy) {
        $serverCopy
    } elseif (-not [string]::IsNullOrWhiteSpace($env:CODEX_APP_TOOLS_SERVER_PATH) -and (Test-Path -LiteralPath $env:CODEX_APP_TOOLS_SERVER_PATH)) {
        $env:CODEX_APP_TOOLS_SERVER_PATH
    } else { $null }
    [pscustomobject]@{
        Notifier = Join-Path $repo 'tools\codex-app-notify.mjs'
        ServerPath = $serverPath
        CodexCommand = (Get-Command codex.exe -ErrorAction SilentlyContinue)
    }
}

function Send-CodexNotification {
    param([Parameter(Mandatory = $true)][string] $Phase, [Parameter(Mandatory = $true)][string] $Message)
    $timestamp = (Get-Date).ToUniversalTime().ToString('o')
    Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] $Phase notification attempt for thread '$script:ThreadId'"
    if ([string]::IsNullOrWhiteSpace($script:ThreadId)) {
        Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] $Phase notification skipped: no thread ID"
        return $false
    }
    try {
        $context = Get-NotifierContext
        if ($context.ServerPath -and (Test-Path -LiteralPath $context.Notifier)) {
            $nativeOutput = & node $context.Notifier --thread-id $script:ThreadId --message $Message --server-path $context.ServerPath 2>&1
            $nativeExitCode = $LASTEXITCODE
            if ($nativeOutput) { $nativeOutput | Add-Content -LiteralPath $notificationLogPath }
            if ($nativeExitCode -eq 0) {
                Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] $Phase notification delivered through native Codex queue"
                return $true
            }
            Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] Native notification exited $nativeExitCode; trying codex queue"
        } else {
            Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] Native notifier unavailable; trying codex queue"
        }
        $codexCommand = $context.CodexCommand
        if ($null -ne $codexCommand) {
            # codex queue can print an active-writer warning even when it has
            # accepted the message for delivery after the current turn. Keep
            # native warnings non-terminating and treat that explicit queued
            # acknowledgement as success.
            $previousErrorAction = $ErrorActionPreference
            $hasNativeErrorPreference = $null -ne (Get-Variable PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue)
            $previousNativeErrorPreference = if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference } else { $false }
            $ErrorActionPreference = 'Continue'
            if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $false }
            try {
                $queueOutput = & $codexCommand.Source queue --thread $script:ThreadId --message $Message --resume 2>&1
                $queueExitCode = $LASTEXITCODE
            } finally {
                if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $previousNativeErrorPreference }
                $ErrorActionPreference = $previousErrorAction
            }
            if ($queueOutput) { $queueOutput | Add-Content -LiteralPath $notificationLogPath }
            $queueText = ($queueOutput | Out-String)
            if ($queueExitCode -eq 0 -or $queueText -match '(?i)message was queued') {
                Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] $Phase notification accepted by codex queue fallback (exit=$queueExitCode)"
                return $true
            }
            Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] Queue notification exited $queueExitCode"
        } else {
            Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] codex command unavailable"
        }
    }
    catch {
        Add-Content -LiteralPath $notificationLogPath -Value "[$timestamp] $Phase notification exception: $($_.Exception.Message)"
    }
    return $false
}

function Get-NewestTrackedInput {
    $trackedInputs = @(
        (Join-Path $repo 'Cargo.toml'),
        (Join-Path $repo 'Cargo.lock'),
        (Join-Path $repo 'build.rs')
    ) + @(Get-ChildItem (Join-Path $repo 'src') -Recurse -File -Include '*.rs' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)
    return $trackedInputs |
        Where-Object { Test-Path -LiteralPath $_ } |
        ForEach-Object { Get-Item -LiteralPath $_ } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
}

$script:ThreadId = if ([string]::IsNullOrWhiteSpace($ThreadId)) { $env:CODEX_THREAD_ID } else { $ThreadId }
$script:ThreadId = Resolve-ThreadId
$commandText = $normalizedCargoArguments -join ' '
$isDebugBuild = $commandText -match '(?i)(^|\s)build(\s|$)' -and $commandText -notmatch '(?i)(^|\s)--release(\s|$)'
# The game freshness check cannot validate another binary or a library build.
$checkGameBinary = $isDebugBuild -and $commandText -match '(?:^|\s)--bin(?:=|\s+)dishonored2-rust(?:\s|$)'
$commit = (& git -C $repo rev-parse --short HEAD 2>$null)
if ([string]::IsNullOrWhiteSpace($commit)) { $commit = 'unknown' }
$startedAt = (Get-Date).ToUniversalTime().ToString('o')
$startMessage = @"
BUILD STARTED (debug=$isDebugBuild)
Repository: $repo
Commit: $commit
Cargo: cargo $commandText
Wrapper log: $logPath
Notification log: $notificationLogPath
The build is running hidden; a completion message will follow with its exit code.
"@
Set-Content -LiteralPath $logPath -Value ("BUILD STARTED $startedAt" + [Environment]::NewLine + "Repository: $repo" + [Environment]::NewLine + "Commit: $commit" + [Environment]::NewLine + "Cargo: cargo $commandText")
Set-Content -LiteralPath $notificationLogPath -Value ("BUILD STARTED $startedAt" + [Environment]::NewLine + "Thread: $script:ThreadId" + [Environment]::NewLine + "Commit: $commit")
$startDelivered = Send-CodexNotification -Phase 'START' -Message $startMessage
if (-not $startDelivered) { Write-Warning "Build-start notification could not be delivered. The wrapper will still build and retry the completion notification. Log: $notificationLogPath" }

$buildExitCode = 101
$buildFailure = $null
$locationPushed = $false
try {
    $skipCargo = $false
    if ($checkGameBinary) {
        $binaryPath = Join-Path $repo 'target\debug\dishonored2-rust.exe'
        if (Test-Path -LiteralPath $binaryPath) {
            $newestInput = Get-NewestTrackedInput
            $binary = Get-Item -LiteralPath $binaryPath
            if ($newestInput -and $binary.LastWriteTimeUtc -lt $newestInput.LastWriteTimeUtc) {
                "STALE DEBUG ARTIFACT: cleaning dishonored2-rust before build; binary=$($binary.LastWriteTimeUtc.ToString('o')) source=$($newestInput.LastWriteTimeUtc.ToString('o')) path=$($newestInput.FullName)" | Add-Content -LiteralPath $logPath
                Push-Location $repo
                $locationPushed = $true
                try {
                    $previousErrorAction = $ErrorActionPreference
                    $hasNativeErrorPreference = $null -ne (Get-Variable PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue)
                    $previousNativeErrorPreference = if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference } else { $false }
                    $ErrorActionPreference = 'Continue'
                    if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $false }
                    try {
                        $cleanOutput = & cargo clean -p dishonored2-rust 2>&1
                        $cleanExitCode = $LASTEXITCODE
                    } finally {
                        if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $previousNativeErrorPreference }
                        $ErrorActionPreference = $previousErrorAction
                    }
                    if ($cleanOutput) { $cleanOutput | Add-Content -LiteralPath $logPath }
                    if ($cleanExitCode -ne 0) {
                        $buildFailure = "cargo clean -p dishonored2-rust failed with exit code $cleanExitCode"
                        $skipCargo = $true
                    }
                } finally {
                    Pop-Location
                    $locationPushed = $false
                }
            }
        }
    }
    if (-not $skipCargo) {
        Push-Location $repo
        $locationPushed = $true
        try {
            $previousErrorAction = $ErrorActionPreference
            $hasNativeErrorPreference = $null -ne (Get-Variable PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue)
            $previousNativeErrorPreference = if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference } else { $false }
            $ErrorActionPreference = 'Continue'
            if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $false }
            try {
                & cargo @normalizedCargoArguments *>&1 | Tee-Object -FilePath $logPath -Append
                $buildExitCode = $LASTEXITCODE
            } finally {
                if ($hasNativeErrorPreference) { $PSNativeCommandUseErrorActionPreference = $previousNativeErrorPreference }
                $ErrorActionPreference = $previousErrorAction
            }
        } finally {
            Pop-Location
            $locationPushed = $false
        }
    } elseif ($buildExitCode -eq 101) {
        Add-Content -LiteralPath $logPath -Value "BUILD NOT RUN: $buildFailure"
    }

    if ($buildExitCode -eq 0 -and $checkGameBinary) {
        $binaryPath = Join-Path $repo 'target\debug\dishonored2-rust.exe'
        if (-not (Test-Path -LiteralPath $binaryPath)) {
            Add-Content -LiteralPath $logPath -Value "ERROR: requested debug binary is missing: $binaryPath"
            $buildExitCode = 101
        } else {
            $newestInput = Get-NewestTrackedInput
            $binary = Get-Item -LiteralPath $binaryPath
            if ($newestInput -and $binary.LastWriteTimeUtc -lt $newestInput.LastWriteTimeUtc) {
                Add-Content -LiteralPath $logPath -Value ("ERROR: requested binary is stale: {0:o} < newest source {1:o} ({2})" -f $binary.LastWriteTimeUtc, $newestInput.LastWriteTimeUtc, $newestInput.FullName)
                $buildExitCode = 101
            }
        }
    }
}
catch {
    $buildExitCode = 101
    $buildFailure = $_.Exception.Message
    Add-Content -LiteralPath $logPath -Value "WRAPPER ERROR: $buildFailure"
}
finally {
    if ($locationPushed) { Pop-Location }
}

$result = if ($buildExitCode -eq 0) { 'succeeded' } else { 'failed' }
$finishedAt = (Get-Date).ToUniversalTime().ToString('o')
$completionMessage = @"
$ResumePrompt

BUILD FINISHED: $result (exit code $buildExitCode)
Started: $startedAt
Finished: $finishedAt
Repository: $repo
Commit: $commit
Cargo: cargo $commandText
Build log: $logPath
Notification log: $notificationLogPath
Do not start another build just to check this result. Continue with useful work.
"@
$finishDelivered = Send-CodexNotification -Phase 'FINISH' -Message $completionMessage
if (-not $finishDelivered) { Write-Error "Build completed with exit code $buildExitCode, but the completion notification could not be delivered. Read $notificationLogPath" }
exit $buildExitCode

