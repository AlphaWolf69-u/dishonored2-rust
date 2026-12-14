//! Reject unregistered entry points, overrides and bypasses at build time.
use super::*;

thread_local! {
    static LOWERED: std::cell::RefCell<BTreeMap<String, BTreeSet<String>>> = Default::default();
    static FILES: std::cell::RefCell<BTreeSet<String>> = Default::default();
}
pub(super) fn include(name: &str) {
    FILES.with_borrow_mut(|files| {
        files.insert(name.into());
    });
}

// Scope entries and overrides to the WGSL units linked into each stage.
// Two independent programs can both export "vertex" or "fragment".
pub(super) fn record(names: &str, entry: &str, constants: &[(&str, u32)]) {
    LOWERED.with_borrow_mut(|map| {
        for name in names.split_whitespace() {
            let seen = map.entry(name.to_owned()).or_default();
            seen.insert(entry.to_owned());
            seen.extend(constants.iter().map(|(key, _)| format!("override {key}")));
        }
    });
}

fn sources(root: &Path, ext: &str, paths: &mut Vec<PathBuf>) {
    for item in fs::read_dir(root).unwrap() {
        let path = item.unwrap().path();
        if path.is_dir() {
            sources(&path, ext, paths)
        } else if path.extension().is_some_and(|s| s == ext) {
            paths.push(path);
        }
    }
}

// Plain files have one unambiguous default layout. Compound programs and
// overrides must declare their legal combinations in the family inventory.
fn standalone(i: &mut Inventory, label: &str, src: &str) {
    let m = Module::parse(label, src);
    assert!(
        m.ir.overrides.is_empty(),
        "register override combinations for {label}"
    );
    let names = |stage| {
        m.ir.entry_points
            .iter()
            .filter(move |e| e.stage == stage)
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>()
    };
    use naga::ShaderStage::*;
    for entry in names(Compute) {
        i.pair(label, &m, entry, "", "auto");
    }
    match (names(Vertex).as_slice(), names(Fragment).as_slice()) {
        ([], []) => {}
        ([v], []) => i.pair(label, &m, v, "", "auto"),
        ([v], [f]) => i.pair(label, &m, v, f, "auto"),
        _ => panic!("register stage pairings for {label}"),
    }
}

fn entry_points(src: &str) -> Vec<&str> {
    src.match_indices('@')
        .filter_map(|(idx, _)| {
            let s = &src[idx + 1..];
            ["vertex", "fragment", "compute"]
                .iter()
                .any(|prefix| s.starts_with(prefix))
                .then(|| {
                    s.split_once("fn ")
                        .unwrap()
                        .1
                        .split('(')
                        .next()
                        .unwrap()
                        .trim()
                })
        })
        .collect()
}

// Distinguish built-in engine stages from optional Bevy features which
// have no producer in this client. New files or entries require a decision.
fn check_host() {
    for owner in ["render", "core_pipeline", "pbr", "post", "ui"] {
        let root = match owner {
            "post" => PathBuf::from("shader_build/effect_stack"),
            "ui" => PathBuf::from("shader_build/ui"),
            _ => PathBuf::from(format!("vendor/bevy_{owner}-0.19.1/src")),
        };
        let mut files = Vec::new();
        sources(&root, "wgsl", &mut files);
        for file in files {
            let path = file.strip_prefix(&root).unwrap().with_extension("");
            let name = format!("{owner}/{}", path.to_string_lossy().replace('\\', "/"));
            // Meshlet visibility buffers are excluded by Cargo features.
            if name.starts_with("pbr/meshlet/") {
                continue;
            }
            let src = fs::read_to_string(&file).unwrap();
            for entry in entry_points(&src) {
                if LOWERED
                    .with_borrow(|seen| seen.get(&name).is_some_and(|keys| keys.contains(entry)))
                {
                    continue;
                }
                match (name.as_str(), entry) {
                    // The client uses its own materials, AO and sky passes.
                    ("pbr/render/mesh" | "pbr/prepass/prepass" | "pbr/render/pbr" | "pbr/render/pbr_prepass", "fragment")
                    | ("pbr/ssao/ssao", "ssao")
                    | ("core_pipeline/skybox/skybox", "skybox_vertex" | "skybox_fragment")
                    | ("pbr/atmosphere/render_sky", "main")
                    // No Bevy deferred, motion vectors, OIT, SSR, fog or wireframe views.
                    | ("core_pipeline/prepass/background_motion_vectors" | "core_pipeline/oit/resolve/oit_resolve" | "pbr/ssr/ssr", "fragment")
                    | ("pbr/deferred/deferred_lighting" | "pbr/render/wireframe" | "pbr/volumetric_fog/volumetric_fog", "vertex" | "fragment") => {}
                    _ => panic!("missing engine entry point {name}::{entry}"),
                }
            }
        }
    }
}

pub(super) fn check(i: &mut Inventory) {
    check_host();
    let mut paths = Vec::new();
    sources(Path::new("assets/shaders"), "wgsl", &mut paths);
    for path in paths {
        let text = fs::read_to_string(&path).unwrap();
        let name = path.file_stem().unwrap().to_str().unwrap();
        let src = text
            .lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let entries = entry_points(&src);
        if entries.is_empty() {
            continue;
        }
        if !FILES.with_borrow(|files| files.contains(name)) {
            standalone(i, name.strip_prefix("dh2_").unwrap_or(name), &src);
        }
        let lowered = |key: &str| {
            LOWERED.with_borrow(|seen| {
                seen.get(name.strip_prefix("dh2_").unwrap_or(name))
                    .is_some_and(|keys| keys.contains(key))
            })
        };
        for ep in entries {
            assert!(lowered(ep), "missing entry point {name}::{ep}");
        }
        for line in src
            .lines()
            .filter_map(|s| s.trim().strip_prefix("override "))
        {
            let key = line.split([':', ' ']).next().unwrap();
            assert!(
                lowered(&format!("override {key}")),
                "missing override {name}::{key}"
            );
        }
    }
    let switches = i
        .rows
        .iter()
        .flat_map(|row| row.split([' ', ',', '|', '=']))
        .filter(|s| s.starts_with("DH2_"))
        .collect::<BTreeSet<_>>();
    let mut paths = Vec::new();
    for dir in ["assets/shaders", "vendor/bevy_pbr-0.19.1/src"] {
        sources(Path::new(dir), "wgsl", &mut paths);
    }
    for path in paths {
        let src = fs::read_to_string(&path).unwrap();
        for line in src
            .lines()
            .map(str::trim_start)
            .filter(|s| s.starts_with('#'))
        {
            for flag in line
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .filter(|s| s.starts_with("DH2_"))
            {
                assert!(
                    switches.contains(flag),
                    "{} uses undeclared switch {flag}",
                    path.display()
                );
            }
        }
    }
    let entries = i
        .rows
        .iter()
        .flat_map(|row| row.split('|').skip(1).take(2))
        .collect::<BTreeSet<_>>();
    let mut paths = Vec::new();
    sources(Path::new("src"), "rs", &mut paths);
    for path in paths {
        let src = fs::read_to_string(&path).unwrap();
        // Every rewrite entry must live in a file checked above. This also
        // covers generated programs whose optional parts are added in Rust.
        for marker in ["@vertex", "@fragment", "@compute"] {
            assert!(
                !src.contains(marker),
                "move inline {marker} in {} to assets/shaders",
                path.display()
            );
        }
        for tail in src.split("entry_point").skip(1) {
            let Some(name) = tail
                .trim_start()
                .strip_prefix(':')
                .and_then(|s| s.trim_start().strip_prefix("Some"))
                .and_then(|s| s.trim_start().strip_prefix('('))
                .and_then(|s| s.trim_start().strip_prefix('"'))
                .and_then(|s| s.split_once('"').map(|(name, _)| name))
            else {
                continue;
            };
            assert!(
                entries.contains(name),
                "{} references unregistered stage {name}",
                path.display()
            );
        }
        if !path.ends_with("src/rendering/bevy_backend/pipeline_preparation.rs") {
            let compact = src.split_whitespace().collect::<String>();
            for call in [
                ".create_render_pipeline(",
                ".create_compute_pipeline(",
                ".queue_render_pipeline(",
                ".queue_compute_pipeline(",
            ] {
                assert!(
                    !compact.contains(call) && !compact.contains(&call.replace('.', "::")),
                    "{} bypasses pipeline preparation with {call}",
                    path.display()
                );
            }
        }
        if src.contains("shader_defs") {
            for flag in src.split('"').filter(|s| {
                s.starts_with("DH2_")
                    && s.chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            }) {
                if src.contains(&format!("\"{flag}\".into()"))
                    || src.contains(&format!("(\"{flag}\","))
                {
                    assert!(
                        switches.contains(flag),
                        "{} has unregistered shader switch {flag}",
                        path.display()
                    );
                }
            }
        }
    }
}
