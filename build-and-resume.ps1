param(
    [string[]] $CargoArguments = @('build', '--release', '--locked', '--features', 'game', '--bin', 'dishonored2-rust'),
    [string] $SessionId,
    [string] $ThreadId,
    [string] $ResumePrompt = 'The build you started has finished. Inspect the recorded result and continue the task without repeating the build.'
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $MyInvocation.MyCommand.Path
$logDirectory = Join-Path $repo 'logs'
$logPath = Join-Path $logDirectory 'build-and-resume.log'
$resumeLogPath = Join-Path $logDirectory 'build-and-resume-chat.log'

New-Item -ItemType Directory -Force -Path $logDirectory | Out-Null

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
        & cargo @CargoArguments *>&1 | Tee-Object -FilePath $logPath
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
        Write-Warning "Native Codex notification failed for thread $ThreadId; falling back to session resume. Log: $resumeLogPath"
    }
}

$resumeArguments = @('exec', 'resume')
$SessionId = if ([string]::IsNullOrWhiteSpace($SessionId)) {
    $env:CODEX_RESUME_SESSION_ID
} else {
    $SessionId
}
if ([string]::IsNullOrWhiteSpace($SessionId)) {
    $resumeArguments += '--last'
}
else {
    $resumeArguments += $SessionId
}
$resumeArguments += $prompt

& codex @resumeArguments
exit $buildExitCode
