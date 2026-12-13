param(
    [string]$SourceDirectory = (Split-Path -Parent $PSScriptRoot),
    [string]$OutputPath = (Join-Path (Split-Path -Parent $PSScriptRoot) 'assets\shaders\shader-variant-manifest.txt')
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath($SourceDirectory)
$rows = [Collections.Generic.List[string]]::new()
$rows.Add('# Generated from every renderer pipeline admission site.')
$rows.Add('# kind|source|line|label')

Get-ChildItem -LiteralPath (Join-Path $root 'src\rendering\bevy_backend') -Recurse -Filter '*.rs' |
    Sort-Object FullName |
    ForEach-Object {
        $path = $_.FullName
        $text = [IO.File]::ReadAllText($path)
        foreach ($match in [regex]::Matches($text, 'pipeline_preparation::(render|compute|queue_render|queue_compute)\s*\(')) {
            $line = 1 + ([regex]::Matches($text.Substring(0, $match.Index), "`n")).Count
            $tailLength = [Math]::Min(2500, $text.Length - $match.Index)
            $tail = $text.Substring($match.Index, $tailLength)
            $labelMatch = [regex]::Match($tail, 'label:\s*Some\("([^"]+)"\)')
            $label = if ($labelMatch.Success) { $labelMatch.Groups[1].Value } else { '<dynamic>' }
            $relative = $path.Substring($root.Length) -replace '^[\\/]+', ''
            $relative = $relative.Replace([char]92, [char]47)
            $rows.Add("$($match.Groups[1].Value)|$relative|$line|$label")
        }
    }

$rows.Add("# entries=$($rows.Count - 2)")
$parent = Split-Path -Parent $OutputPath
New-Item -ItemType Directory -Force -Path $parent | Out-Null
[IO.File]::WriteAllLines($OutputPath, $rows, [Text.UTF8Encoding]::new($false))
Write-Output "Shader variant inventory: $($rows.Count - 2) admission sites -> $OutputPath"
