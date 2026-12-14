use naga::{
    back::{hlsl, pipeline_constants::process_overrides, PipelineConstants},
    valid::{Capabilities, ModuleInfo, ValidationFlags, Validator},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

mod composed;
mod inventory;
#[path = "../src/rendering/particles/program.rs"]
mod particle_program;
#[path = "../src/rendering/bevy_backend/shader_sources.rs"]
mod shader_sources;
#[path = "../src/rendering/bevy_backend/shadow_program.rs"]
mod shadow_program;
#[path = "../src/rendering/material_surface/program.rs"]
mod surface_program;

struct Module {
    sources: String,
    trusted: bool,
    ir: naga::Module,
    info: ModuleInfo,
}

impl Module {
    fn parse(name: &str, source: &str) -> Self {
        let ir = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&ir)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        Self {
            sources: name.to_owned(),
            trusted: false,
            ir,
            info,
        }
    }
    fn index(&self, name: &str) -> usize {
        self.ir
            .entry_points
            .iter()
            .position(|ep| ep.name == name)
            .unwrap_or_else(|| panic!("missing entry {name}"))
    }
    fn bindings(&self, name: &str, groups: &mut Bindings) {
        let info = self.info.get_entry_point(self.index(name));
        for (h, v) in self.ir.global_variables.iter() {
            if info[h].is_empty() {
                continue;
            }
            let Some(b) = v.binding.as_ref() else {
                continue;
            };
            let class = match v.space {
                naga::AddressSpace::Uniform => 'b',
                naga::AddressSpace::Storage { access }
                    if access.contains(naga::StorageAccess::STORE) =>
                {
                    'u'
                }
                _ => match self.ir.types[v.ty].inner {
                    naga::TypeInner::Sampler { .. } => 's',
                    naga::TypeInner::Image {
                        class: naga::ImageClass::Storage { .. },
                        ..
                    } => 'u',
                    _ => 't',
                },
            };
            if let Some(previous) = groups.insert((b.group, b.binding), class) {
                assert_eq!(previous, class, "stage layout conflict in {name} at {b:?}");
            }
        }
    }
    fn lower(
        &self,
        entry: &str,
        fragment: Option<&hlsl::FragmentEntryPoint>,
        options: &hlsl::Options,
        constants: &[(&str, u32)],
    ) -> Stage {
        coverage::record(&self.sources, entry, constants);
        let stage = self.ir.entry_points[self.index(entry)].stage;
        let values: PipelineConstants = constants
            .iter()
            .map(|(k, v)| (k.to_string(), f64::from(*v)))
            .collect();
        let (module, info) =
            process_overrides(&self.ir, &self.info, Some((stage, entry)), &values).unwrap();
        let pipeline = hlsl::PipelineOptions {
            entry_point: Some((stage, entry.into())),
        };
        let mut source = String::new();
        let reflection = hlsl::Writer::new(&mut source, options, &pipeline)
            .write(&module, &info, fragment)
            .unwrap();
        let ep = reflection
            .entry_point_names
            .into_iter()
            .next()
            .unwrap()
            .unwrap_or_else(|e| panic!("{entry}: {e:?}"));
        Stage {
            kind: stage.to_hlsl_str(),
            entry: ep,
            source,
        }
    }
}
type Bindings = BTreeMap<(u32, u32), char>;
fn binding_layout(bindings: &Bindings) -> String {
    let mut groups = Vec::<Vec<char>>::new();
    for (&(group, binding), &class) in bindings {
        groups.resize_with(group as usize + 1, Vec::new);
        let slots = &mut groups[group as usize];
        slots.resize(binding as usize + 1, '-');
        slots[binding as usize] = class;
    }
    groups
        .into_iter()
        .map(|g| g.into_iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("/")
}
// DX12 root signature order in wgpu-hal::dx12::Device::create_pipeline_layout.
// Static buffers/textures first, sampler index table next, dynamic uniforms last.
fn options(bindings: Bindings, immediate: bool) -> hlsl::Options {
    let mut out = hlsl::Options {
        shader_model: hlsl::ShaderModel::V6_0,
        fake_missing_bindings: false,
        ..Default::default()
    };
    out.sampler_heap_target.comparison_samplers = hlsl::BindTarget {
        register: 2048,
        ..Default::default()
    };
    let (mut cb, mut srv, mut uav) = (u32::from(immediate), 0, 0);
    if immediate {
        out.immediates_target = Some(Default::default());
    }
    for group in bindings.keys().map(|k| k.0).collect::<BTreeSet<_>>() {
        let mut sampler = 0;
        let mut offsets = 0;
        for dynamic in [false, true] {
            for (&(g, binding), &kind) in &bindings {
                if g != group || dynamic != (kind == 'd') {
                    continue;
                }
                let counter = match kind {
                    'b' | 'd' => &mut cb,
                    't' | 'T' => &mut srv,
                    'u' | 'U' => &mut uav,
                    's' => &mut sampler,
                    _ => unreachable!(),
                };
                out.binding_map.insert(
                    naga::ResourceBinding { group, binding },
                    hlsl::BindTarget {
                        dynamic_storage_buffer_offsets_index: if matches!(kind, 'T' | 'U') {
                            offsets += 1;
                            Some(offsets - 1)
                        } else {
                            None
                        },
                        register: *counter,
                        space: if kind == 's' {
                            255
                        } else {
                            u8::from(immediate && matches!(kind, 'b' | 'd'))
                        },
                        restrict_indexing: dynamic,
                        ..Default::default()
                    },
                );
                *counter += 1;
            }
            if !dynamic && sampler != 0 {
                out.sampler_buffer_binding_map.insert(
                    hlsl::SamplerIndexBufferKey { group },
                    hlsl::BindTarget {
                        register: srv,
                        ..Default::default()
                    },
                );
                srv += 1;
            }
        }
        if offsets > 0 {
            out.dynamic_storage_buffer_offsets_targets.insert(
                group,
                hlsl::OffsetsBindTarget {
                    register: cb,
                    space: u8::from(immediate),
                    size: offsets,
                },
            );
            cb += 1;
        }
    }
    out.special_constants_binding = Some(hlsl::BindTarget {
        register: cb,
        space: u8::from(immediate),
        ..Default::default()
    });
    out
}
fn layout_options(layout: &str, trusted: bool) -> hlsl::Options {
    let mut bindings = Bindings::new();
    for (g, group) in layout.trim_start_matches('+').split('/').enumerate() {
        for (b, k) in group.chars().enumerate() {
            if k != '-' {
                bindings.insert((g as u32, b as u32), k);
            }
        }
    }
    let mut opts = options(bindings, layout.starts_with('+'));
    if trusted {
        opts.force_loop_bounding = false;
        opts.restrict_indexing = false;
        opts.zero_initialize_workgroup_memory = false;
        opts.ray_query_initialization_tracking = false;
    }
    opts
}
#[derive(Default)]
struct Inventory {
    records: BTreeMap<String, Stage>,
    rows: BTreeSet<String>,
}
#[derive(Debug, PartialEq)]
struct Stage {
    kind: &'static str,
    entry: String,
    source: String,
}
impl Inventory {
    fn add(&mut self, key: Stage) -> String {
        let id = blake3::Hash::from(library::shader_id(key.kind, &key.entry, &key.source))
            .to_hex()
            .to_string();
        if let Some(old) = self.records.get(&id) {
            assert_eq!(old, &key, "shader key collision")
        } else {
            self.records.insert(id.clone(), key);
        }
        id
    }
    fn pipeline(
        &mut self,
        label: &str,
        vs: &Module,
        vertex: &str,
        fs: &Module,
        fragment: &str,
        layout: &str,
        defs: &[(&str, u32)],
    ) {
        let inferred;
        let layout = if layout == "auto" {
            let mut bindings = Bindings::new();
            vs.bindings(vertex, &mut bindings);
            if !fragment.is_empty() {
                fs.bindings(fragment, &mut bindings);
            }
            inferred = binding_layout(&bindings);
            &inferred
        } else {
            layout
        };
        let mut opts = layout_options(layout, vs.trusted);
        if label.starts_with("validate_") {
            opts.special_constants_binding = None;
        }
        let frag = (!fragment.is_empty())
            .then(|| hlsl::FragmentEntryPoint::new(&fs.ir, fragment).unwrap());
        let v = self.add(vs.lower(vertex, frag.as_ref(), &opts, defs));
        let f = frag.map(|_| self.add(fs.lower(fragment, None, &opts, defs)));
        let f = f.unwrap_or_default();
        let defs = defs
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(",");
        self.rows.insert(format!(
            "{label}|{vertex}|{fragment}|{layout}|{defs}|{v}|{f}"
        ));
    }
    fn pair(&mut self, name: &str, m: &Module, v: &str, f: &str, layout: &str) {
        self.pipeline(name, m, v, m, f, layout, &[]);
    }
}
fn source(names: &str) -> String {
    names
        .split_whitespace()
        .map(|n| {
            let name = if n.starts_with("depth_copy") || n == "position_depth" {
                n.into()
            } else {
                format!("dh2_{n}")
            };
            coverage::include(&name);
            fs::read_to_string(format!("assets/shaders/{name}.wgsl"))
                .unwrap_or_else(|e| panic!("{name}: {e}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn module(names: &str) -> Module {
    Module::parse(names, &source(names))
}
mod coverage;
mod dxc;
#[path = "../vendor/wgpu-hal-29.0.4/src/dx12/library.rs"]
mod library;
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    for path in [
        "shader_build",
        "assets/shaders",
        "src",
        "vendor/bevy_render-0.19.1/src",
        "vendor/bevy_pbr-0.19.1/src",
        "vendor/bevy_core_pipeline-0.19.1/src",
        "vendor/wgpu-core-29.0.4/src/indirect_validation",
        "vendor/wgpu-hal-29.0.4/src/dx12",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let mut inv = Inventory::default();
    inventory::register(&mut inv);
    composed::register(&mut inv);
    coverage::check(&mut inv);
    let target = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::create_dir_all(&target).unwrap();
    let rows = inv.rows.into_iter().collect::<Vec<_>>();
    // Each declared input must identify one and only one pair of stage keys.
    // Report missing dimensions even when both outputs compiled successfully.
    let mut variants = BTreeSet::new();
    for row in &rows {
        let variant = row.rsplitn(3, '|').nth(2).unwrap();
        assert!(
            variants.insert(variant),
            "ambiguous shader variant {variant}"
        );
    }
    fs::write(target.join("inventory.txt"), rows.join("\n") + "\n").unwrap();
    let records = dxc::compile(&inv.records, &target);
    assert_eq!(inv.records.len(), records.len());
    let bytes = pack(&records);
    fs::write(target.join("shaders.dxil"), &bytes).unwrap();
    let count = library::install_shaders(bytes.leak());
    assert_eq!(count, records.len());
    for (id, blob) in records {
        assert_eq!(library::find(&id), Some(blob.as_slice()));
    }
    assert_eq!(library::shader_lookups(), (count, 0));
    println!(
        "cargo:warning={} D3D12 permutations, {count} verified shader records",
        rows.len()
    );
}

fn pack(records: &BTreeMap<[u8; 32], Vec<u8>>) -> Vec<u8> {
    // Distinct HLSL inputs can optimize to byte-identical DXIL. Keep all
    // lookup keys, but store each distinct output once, in stable key order.
    let index_size = 4 + records.len() * 40;
    let mut packed = (records.len() as u32).to_le_bytes().to_vec();
    packed.resize(index_size, 0);
    let mut ranges = std::collections::HashMap::new();
    for (i, (id, bytes)) in records.iter().enumerate() {
        let (start, end) = ranges.entry(bytes.as_slice()).or_insert_with(|| {
            let start = u32::try_from(packed.len()).unwrap();
            packed.extend_from_slice(bytes);
            (start, u32::try_from(packed.len()).unwrap())
        });
        let at = 4 + 40 * i;
        packed[at..at + 32].copy_from_slice(id);
        packed[at + 32..at + 36].copy_from_slice(&start.to_le_bytes());
        packed[at + 36..at + 40].copy_from_slice(&end.to_le_bytes());
    }
    packed
}
