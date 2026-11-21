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
if (-not [string]::IsNullOrWhiteSpace($ThreadId)) {
    & node (Join-Path $repo 'tools\codex-resume-thread.mjs') --thread-id $ThreadId --message $prompt --cwd $repo
    if ($LASTEXITCODE -ne 0) {
        Write-Warning 'App-server injection failed. Retrying through codex exec resume after the active writer is released.'
        & codex exec resume $ThreadId $prompt --json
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
