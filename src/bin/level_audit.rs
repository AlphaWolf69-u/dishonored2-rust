//! Compare installed levels by authored entity/component diversity.
use std::{collections::BTreeMap, env, path::Path};

use dishonored2_rust::{archive, entities};
use hashbrown::HashSet;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .map(Ok)
        .unwrap_or_else(dishonored2_rust::assets::installation::game_base)?;
    let catalog = archive::Catalog::open(Path::new(&base))?;
    if let Some(flag) = env::args().nth(2) {
        let rest: Vec<String> = env::args().skip(3).collect();
        if let Some(run) = scene_command(&flag) {
            return run(&base, &rest);
        }
        if flag.starts_with("--") && flag != "--sources" {
            return Err(format!("unknown or unavailable audit {flag}. Scene audits require --features game").into());
        }
    }
    if env::args().nth(2).as_deref() == Some("--sources") {
        for world in catalog.paths_with_suffix(".bwm") {
            let level = dishonored2_rust::assets::level::LevelResources::resolve(&catalog, &world)?;
            println!(
                "{} entities={} tome={} physics={:?}",
                level.world,
                catalog.contains(&level.entities),
                catalog.contains(&level.tome),
                level.physics
            );
        }
        return Ok(());
    }
    let mut levels = Vec::new();
    let mut class_totals = BTreeMap::<String, usize>::new();
    for path in catalog.paths_with_suffix(".entities") {
        let Some(bytes) = catalog.read(&path)? else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let document = entities::parse(&text).map_err(|error| format!("{path}: {error}"))?;
        let mut classes = HashSet::<String>::new();
        let mut interactive = 0usize;
        let mut components = HashSet::<String>::new();
        let mut entities = 0usize;
        for definition in &document.definitions {
            if definition.kind == "entity" {
                entities += 1;
                if let Some(entities::Value::Atom(name)) = definition
                    .fields
                    .iter()
                    .find(|(key, _)| key == "class")
                    .map(|(_, value)| value)
                {
                    let name = name.trim_matches('"').to_string();
                    if matches!(
                        name.as_str(),
                        "arkDoor" | "arkPickup" | "arkNPC" | "arkMover"
                    ) {
                        interactive += 1;
                    }
                    *class_totals.entry(name.clone()).or_default() += 1;
                    classes.insert(name);
                }
            } else if definition.kind == "component" {
                components.insert(definition.class.clone());
            }
        }
        levels.push((
            path,
            entities,
            classes.len(),
            components.len(),
            interactive,
            entities::player_start(&document).is_some(),
            bytes.len(),
        ));
    }
    levels.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1)));
    println!(
        "{} levels; {} distinct entity classes across all levels",
        levels.len(),
        class_totals.len()
    );
    println!("entities | classes | component types | selected interactives | start | MiB | level");
    for (path, entity_count, classes, components, interactive, start, bytes) in &levels {
        println!(
            "{:>8} | {:>7} | {:>15} | {:>21} | {:>5} | {:>4.1} | {path}",
            entity_count,
            classes,
            components,
            interactive,
            start,
            *bytes as f64 / (1024.0 * 1024.0)
        );
    }
    println!("Most common classes:");
    let mut totals: Vec<_> = class_totals.into_iter().collect();
    totals.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (name, count) in totals.into_iter().take(30) {
        println!("{count:>6} {name}");
    }
    Ok(())
}

type SceneFn = fn(&std::path::Path, &[String]) -> Result<(), Box<dyn std::error::Error>>;

/// Scene inspection commands that need the live client (`game` feature).
#[cfg(feature = "game")]
fn scene_command(flag: &str) -> Option<SceneFn> {
    use dishonored2_rust::app::{
        inspect_audiograph_resources, inspect_cpu_preparation, inspect_runtime_lifecycles,
        inspect_scene_gpu_resources, inspect_scene_preparation, inspect_scene_publication,
        inspect_ui_bitmap_ownership,
    };
    let command: SceneFn = match flag {
        "--scene-preparation" => |b, a| inspect_scene_preparation(b, a),
        "--scene-publication" => |b, a| inspect_scene_publication(b, a),
        "--scene-gpu-resources" => |b, a| inspect_scene_gpu_resources(b, a),
        "--cpu-preparation" => |b, a| inspect_cpu_preparation(b, a),
        "--runtime-lifecycles" => |b, a| inspect_runtime_lifecycles(b, a),
        "--ui-bitmap-ownership" => |b, a| inspect_ui_bitmap_ownership(b, a),
        "--audiographs" => |b, a| inspect_audiograph_resources(b, a).map_err(Into::into),
        _ => return None,
    };
    Some(command)
}

#[cfg(not(feature = "game"))]
fn scene_command(_flag: &str) -> Option<SceneFn> {
    None
}
