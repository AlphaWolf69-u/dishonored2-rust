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
    & cargo @CargoArguments *>&1 | Tee-Object -FilePath $logPath
    $buildExitCode = $LASTEXITCODE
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
    $codexHome = if ([string]::IsNullOrWhiteSpace($env:CODEX_HOME)) {
        Join-Path $env:USERPROFILE '.codex'
    } else {
        $env:CODEX_HOME
    }
    $lockPath = Join-Path (Join-Path $codexHome 'thread-writer-locks') "$ThreadId.lock"
    $waitDeadline = (Get-Date).AddMinutes(30)
    while ((Get-Date) -lt $waitDeadline) {
        $writerAvailable = $true
        if (Test-Path -LiteralPath $lockPath) {
            try {
                $lockStream = [System.IO.File]::Open(
                    $lockPath,
                    [System.IO.FileMode]::Open,
                    [System.IO.FileAccess]::ReadWrite,
                    [System.IO.FileShare]::None
                )
                $lockStream.Dispose()
            }
            catch {
                $writerAvailable = $false
            }
        }
        if ($writerAvailable) { break }
        Start-Sleep -Seconds 2
    }
    if (-not $writerAvailable) {
        Write-Error "The build finished, but thread $ThreadId stayed busy for 30 minutes."
        exit 1
    }
    & codex exec resume $ThreadId $prompt --json *> $resumeLogPath
    $resumeExitCode = $LASTEXITCODE
    if ($resumeExitCode -ne 0) {
        Write-Error "The build finished, but Codex could not resume thread $ThreadId. Resume log: $resumeLogPath"
        exit $resumeExitCode
    }
    exit $buildExitCode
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
