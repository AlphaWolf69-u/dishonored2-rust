param(
    [string]$SourceDirectory = (Split-Path -Parent $PSScriptRoot),
    [string]$OutputPath = (Join-Path (Split-Path -Parent $PSScriptRoot) 'assets\shaders\shader-variant-manifest.txt')
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath($SourceDirectory)
$rows = [Collections.Generic.List[string]]::new()
$rows.Add('# Generated from every renderer pipeline admission site.')
$rows.Add('# kind|source|line|label')
$directConstructors = Get-ChildItem -LiteralPath (Join-Path $root 'src\rendering') -Recurse -Filter '*.rs' |
    Where-Object { $_.FullName -notlike '*bevy_backend\pipeline_preparation.rs' } |
    Select-String -Pattern 'create_(render|compute)_pipeline|queue_(render|compute)_pipeline'
if ($directConstructors) {
    $locations = ($directConstructors | ForEach-Object { "$($_.Path):$($_.LineNumber)" }) -join ', '
    throw "Direct pipeline construction bypasses the preparation owner: $locations"
}
$families = @{
    'src/rendering/bevy_backend/alpha_depth_scene.rs|109' = 'family:alpha_lit;axes=route,colour_format,depth_format'
    'src/rendering/bevy_backend/alpha_depth_scene.rs|170' = 'family:alpha_depth;axes=pass,material_flags,depth_format,render_state'
    'src/rendering/bevy_backend/alpha_depth_scene.rs|238' = 'family:alpha_hair;axes=kind'
    'src/rendering/bevy_backend/ambient_occlusion/mod.rs|176' = 'family:ao_stage;axes=stage_entry,target_format,depth_source'
    'src/rendering/bevy_backend/auto_exposure.rs|167' = 'family:exposure;axes=histogram,update_exposure'
    'src/rendering/bevy_backend/flash_ui.rs|314' = 'family:flash_transfer;axes=entry,target_format'
    'src/rendering/bevy_backend/fog_pipeline.rs|50' = 'family:fog;axes=name,vertex,fragment,format,interior'
    'src/rendering/bevy_backend/fog_rays.rs|137' = 'family:fog_ray;axes=visibility,turbulence,depth_format'
    'src/rendering/bevy_backend/lens_flare.rs|72' = 'family:lens_flare;axes=threshold,generate,blur'
    'src/rendering/bevy_backend/ocean_waves/surfaces.rs|62' = 'family:ocean_wave;axes=source,entry'
    'src/rendering/bevy_backend/particle_pass.rs|1922' = 'family:particle;axes=strip,phase,vertex_constants'
    'src/rendering/bevy_backend/screen_shadow_pipeline.rs|202' = 'family:screen_shadow;axes=entry,target,depth'
    'src/rendering/bevy_backend/underwater_scattering.rs|223' = 'family:underwater;axes=entry,target_format,blend,write_mask'
    'src/rendering/bevy_backend/water_foam_depth.rs|79' = 'family:water_foam;axes=label,source'
    'src/rendering/bevy_backend/water_hdr.rs|181' = 'family:water_hdr;axes=entry,target'
}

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
            $relative = $path.Substring($root.Length) -replace '^[\\/]+', ''
            $relative = $relative.Replace([char]92, [char]47)
            $family = $families["$relative|$line"]
            $label = if ($labelMatch.Success) { $labelMatch.Groups[1].Value } elseif ($family) { $family } else { throw "Unclassified dynamic pipeline at $relative`:$line" }
            $rows.Add("$($match.Groups[1].Value)|$relative|$line|$label")
        }
    }

$rows.Add("# entries=$($rows.Count - 2)")
$parent = Split-Path -Parent $OutputPath
New-Item -ItemType Directory -Force -Path $parent | Out-Null
[IO.File]::WriteAllLines($OutputPath, $rows, [Text.UTF8Encoding]::new($false))
Write-Output "Shader variant inventory: $($rows.Count - 2) admission sites -> $OutputPath"
