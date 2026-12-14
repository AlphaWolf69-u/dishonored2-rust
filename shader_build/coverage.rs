//! Reject unregistered entry points, overrides and bypasses at build time.
use super::*;

thread_local! {
    static FILES:std::cell::RefCell<BTreeSet<String>>=Default::default();
}
pub(super) fn include(name: &str) {
    FILES.with_borrow_mut(|files| {
        files.insert(name.into());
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
fn standalone(i: &mut Inventory, path: &Path, src: &str) {
    let label = path.to_str().unwrap();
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

pub(super) fn check(i: &mut Inventory) {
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
        let entries = src
            .match_indices('@')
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
            .collect::<Vec<_>>();
        if entries.is_empty() {
            continue;
        }
        if !FILES.with_borrow(|files| files.contains(name)) {
            standalone(i, &path, &src);
        }
        for ep in entries {
            assert!(
                i.rows
                    .iter()
                    .any(|r| r.split('|').skip(1).take(2).any(|s| s == ep)),
                "missing entry point {name}::{ep}"
            );
        }
        for line in src
            .lines()
            .filter_map(|s| s.trim().strip_prefix("override "))
        {
            let key = line.split([':', ' ']).next().unwrap();
            assert!(
                i.rows.iter().any(|r| r.contains(&format!("{key}="))),
                "missing override {name}::{key}"
            );
        }
    }
    let mut paths = Vec::new();
    sources(Path::new("src"), "rs", &mut paths);
    for path in paths {
        let src = fs::read_to_string(&path).unwrap();
        if !path.ends_with("pipeline_preparation.rs") {
            for call in [
                ".create_render_pipeline(",
                ".create_compute_pipeline(",
                ".queue_render_pipeline(",
                ".queue_compute_pipeline(",
            ] {
                assert!(
                    !src.contains(call),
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
                if src.contains(&format!("\"{flag}\".into()")) {
                    assert!(
                        i.rows
                            .iter()
                            .any(|row| row.split([' ', ',', '|', '=']).any(|v| v == flag)),
                        "{} has unregistered shader switch {flag}",
                        path.display()
                    );
                }
            }
        }
    }
}
