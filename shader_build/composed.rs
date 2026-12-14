use super::*;
#[path = "host.rs"]
mod host;
use naga_oil::compose::{
    get_preprocessor_data, ComposableModuleDescriptor, Composer, NagaModuleDescriptor,
    ShaderDefValue as Def,
};
use std::collections::HashMap;
struct Library {
    composer: Composer,
    modules: HashMap<String, String>,
}
impl Library {
    fn new() -> Self {
        let mut lib = Self {
            composer: Composer::non_validating().with_capabilities(Capabilities::all()),
            modules: HashMap::new(),
        };
        for base in [
            "vendor/bevy_render-0.19.1/src",
            "vendor/bevy_core_pipeline-0.19.1/src",
            "vendor/bevy_pbr-0.19.1/src",
            "assets/shaders",
            "shader_build/effect_stack",
        ] {
            lib.read(Path::new(base));
        }
        for (name, parts) in [
            ("dh2_shadow", "shadow"),
            ("dh2_animate_vegetation", "animate_vegetation"),
            ("dh2_material_fog", "fog_math fog_alpha fog_material"),
        ] {
            lib.modules.insert(
                name.into(),
                format!("#define_import_path {name}\n{}", source(parts)),
            );
        }
        lib.modules
            .insert("dh2_indirect".into(), source("probe_weights indirect"));
        lib.modules.insert(
            "dh2_area_light_opaque".into(),
            source("area_light_opaque area_light"),
        );
        lib
    }
    fn read(&mut self, root: &Path) {
        for entry in fs::read_dir(root).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                self.read(&p);
                continue;
            }
            if !p.extension().is_some_and(|s| s == "wgsl") {
                continue;
            }
            let src = fs::read_to_string(&p).unwrap();
            if let Some(name) = get_preprocessor_data(&src).0 {
                self.modules.insert(name, src);
            }
        }
    }
    fn imports(&mut self, src: &str) {
        for import in get_preprocessor_data(src).1 {
            let name = &import.import;
            if self.composer.contains_module(name) {
                continue;
            }
            let text = self
                .modules
                .remove(name)
                .unwrap_or_else(|| panic!("missing import {name}"));
            self.imports(&text);
            let mut shader_defs = HashMap::new();
            if name == "bevy_pbr::mesh_view_types" {
                for (n, v) in [
                    ("MAX_CASCADES_PER_LIGHT", 4),
                    ("MAX_DIRECTIONAL_LIGHTS", 10),
                    ("MAX_RECT_LIGHTS", 128),
                ] {
                    shader_defs.insert(n.to_string(), Def::UInt(v));
                }
            }
            if let Err(e) = self
                .composer
                .add_composable_module(ComposableModuleDescriptor {
                    source: &text,
                    file_path: name,
                    shader_defs,
                    ..Default::default()
                })
            {
                panic!("{}", e.emit_to_string(&self.composer));
            }
        }
    }
    fn compose(&mut self, name: &str, src: &str, flags: &str) -> Module {
        self.imports(src);
        let mut shader_defs: HashMap<_, _> = flags
            .split_whitespace()
            .map(|n| (n.to_string(), Def::Bool(true)))
            .collect();
        shader_defs.insert("AVAILABLE_STORAGE_BUFFER_BINDINGS".into(), Def::UInt(32));
        shader_defs.insert("MATERIAL_BIND_GROUP".into(), Def::UInt(3));
        shader_defs.insert(
            "SCREEN_SPACE_SPECULAR_TRANSMISSION_BLUR_TAPS".into(),
            Def::Int(8),
        );
        shader_defs.insert("TONEMAPPING_LUT_TEXTURE_BINDING_INDEX".into(), Def::UInt(3));
        shader_defs.insert("TONEMAPPING_LUT_SAMPLER_BINDING_INDEX".into(), Def::UInt(4));
        let ir = self
            .composer
            .make_naga_module(NagaModuleDescriptor {
                source: src,
                file_path: name,
                shader_defs,
                ..Default::default()
            })
            .unwrap_or_else(|e| panic!("{name} {flags}: {}", e.emit_to_string(&self.composer)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&ir)
            .unwrap_or_else(|e| panic!("{name} {flags}: {e:?}"));
        Module {
            sources: name.to_owned(),
            trusted: true,
            ir,
            info,
        }
    }
}
pub(super) fn register(i: &mut Inventory) {
    let mut lib = Library::new();
    let m = lib.compose("exposure", &source("exposure_math exposure"), "");
    for e in ["histogram", "update_exposure"] {
        i.pair("exposure", &m, e, "", "bbtuuU");
    }
    host::register(i, &mut lib);
    meshes(i, &mut lib);
}

// Variations in blend, culling, depth comparison and target write masks reuse
// bytecode. Only interfaces, resource layouts and shader defs enter this table.
fn meshes(i: &mut Inventory, lib: &mut Library) {
    let mesh = fs::read_to_string("vendor/bevy_pbr-0.19.1/src/render/mesh.wgsl").unwrap();
    let pre = fs::read_to_string("vendor/bevy_pbr-0.19.1/src/prepass/prepass.wgsl").unwrap();
    let mut programs = HashMap::new();
    for n in ["probe", "probe_prepass", "decal", "alpha_depth"] {
        programs.insert(n, source(n));
    }
    let mut stages = HashMap::<String, Module>::new();
    let mut fragments = HashMap::new();
    let mut vertices = HashMap::new();
    let mut emit = |name: &str, v: String, f: String, entry: &str, l: &str| {
        let depth = name == "probe_prepass";
        let vk = format!("{} {v}", if depth { "prepass" } else { "mesh" });
        let fk = format!("{name} {f}");
        stages.entry(vk.clone()).or_insert_with(|| {
            lib.compose(
                if depth {
                    "pbr/prepass/prepass"
                } else {
                    "pbr/render/mesh"
                },
                if depth { &pre } else { &mesh },
                &v,
            )
        });
        if !entry.is_empty() {
            stages
                .entry(fk.clone())
                .or_insert_with(|| lib.compose(name, &programs[name], &f));
        }
        let vs = &stages[&vk];
        let fs = if entry.is_empty() { vs } else { &stages[&fk] };
        let opts = layout_options(l, true);
        let frag =
            (!entry.is_empty()).then(|| hlsl::FragmentEntryPoint::new(&fs.ir, entry).unwrap());
        // VS output pruning depends only on the FS input locations.
        let interface = if entry.is_empty() {
            vec![]
        } else {
            fs.ir.entry_points[fs.index(entry)]
                .function
                .arguments
                .iter()
                .flat_map(|arg| {
                    if let naga::TypeInner::Struct { members, .. } = &fs.ir.types[arg.ty].inner {
                        members
                            .iter()
                            .filter_map(|m| {
                                if let Some(naga::Binding::Location { location, .. }) = m.binding {
                                    Some(location)
                                } else {
                                    None
                                }
                            })
                            .collect()
                    } else {
                        Vec::new()
                    }
                })
                .collect::<Vec<_>>()
        };
        let a = vertices
            .entry((vk, l.to_string(), interface))
            .or_insert_with(|| i.add(vs.lower("vertex", frag.as_ref(), &opts, &[])));
        let b = if entry.is_empty() {
            String::new()
        } else {
            let id = fragments
                .entry((fk, l.to_string(), entry.to_string()))
                .or_insert_with(|| i.add(fs.lower(entry, None, &opts, &[])));
            format!("{id}")
        };
        i.rows
            .insert(format!("{name}|vertex|{entry}|{l}|vs={v},ps={f}|{a}|{b}"));
    };
    use surface_program::Program;
    let programs = Program::ALL
        .iter()
        .map(|&p| {
            assert_eq!(Program::from_uniform(p as u32), p);
            p.stages().forward(false, true)
        })
        .collect::<BTreeSet<_>>();
    let base =
        "VERTEX_OUTPUT_INSTANCE_INDEX VERTEX_POSITIONS VERTEX_UVS VERTEX_UVS_A DEPTH_PREPASS";
    let main="MESH_PIPELINE VERTEX_NORMALS VERTEX_TANGENTS AREA_LIGHT_LUTS VIEW_PROJECTION_NONSTANDARD SHADOW_FILTER_METHOD_GAUSSIAN";
    for color in ["", "VERTEX_COLORS"] {
        for skin in ["", "SKINNED", "SKINNED DH2_SKIN8"] {
            let joints = !skin.is_empty();
            for inst in ["", "DH2_PARTICLE_INSTANCES"] {
                let particles = !inst.is_empty();
                if particles && joints {
                    continue;
                }
                let shared = format!("{base} VERTEX_UVS_B {color} {inst}");
                let depth = format!("{shared} PREPASS_PIPELINE VIEW_PROJECTION_NONSTANDARD");
                let dl = mesh_layout(true, joints, false, particles);
                let layout = mesh_layout(false, joints, false, particles);
                for hack in ["", "DH2_MODEL_DEPTH_HACK"] {
                    for wind in ["", "DH2_VEGETATION_WIND"] {
                        if !wind.is_empty() && joints {
                            continue;
                        }
                        let v = format!("{depth} {skin} {hack} {wind}");
                        emit(
                            "probe_prepass",
                            v.clone(),
                            format!("{depth} DH2_SURFACE_ENABLED"),
                            "fragment",
                            &dl,
                        );
                        emit(
                            "probe_prepass",
                            v.clone(),
                            format!("{depth} DH2_SURFACE_ENABLED MAY_DISCARD"),
                            "fragment",
                            &dl,
                        );
                        emit("probe_prepass", v.clone(), String::new(), "", &dl);
                        if !particles && wind.is_empty() {
                            emit(
                                "probe_prepass",
                                v,
                                String::new(),
                                "",
                                dl.rsplit_once('/').unwrap().0,
                            );
                        }
                    }
                    for basis in ["", "DH2_DERIVED_BITANGENT"] {
                        let shared = format!("{shared} {main} DH2_AUTHORED_BASIS");
                        let vertex = format!("{shared} {skin} {hack} DH2_NORMAL_W {basis}");
                        for &stages in &programs {
                            let program = stages.vertex;
                            let extra = stages.fragment;
                            for fog in ["", "DH2_FOG_VERTEX"] {
                                let fs=format!("{shared} DH2_LOCAL_SHADOWS DH2_SURFACE_ENABLED {program} {extra} {fog}");
                                for opt in ["", "DH2_FAR_DEPTH", "DH2_VEGETATION_WIND"] {
                                    if opt == "DH2_FAR_DEPTH"
                                        && !Program::ALL
                                            .iter()
                                            .any(|p| p.sky() && p.stages() == stages)
                                    {
                                        continue;
                                    }
                                    if opt == "DH2_VEGETATION_WIND"
                                        && (joints || stages != Program::Vegetation.stages())
                                    {
                                        continue;
                                    }
                                    let vs = format!("{vertex} {program} {fog} {opt}");
                                    emit("probe", vs.clone(), fs.clone(), "fragment", &layout);
                                    emit(
                                        "probe",
                                        vs.clone(),
                                        format!("{fs} MAY_DISCARD"),
                                        "fragment",
                                        &layout,
                                    );
                                    if stages == Program::InGameIggy.stages() {
                                        emit(
                                            "probe",
                                            vs.clone(),
                                            format!(
                                                "{fs} PREMULTIPLY_ALPHA BLEND_PREMULTIPLIED_ALPHA"
                                            ),
                                            "fragment",
                                            &layout,
                                        );
                                    }
                                    if stages == Program::Skin.stages() {
                                        emit(
                                            "probe",
                                            vs.clone(),
                                            format!("{fs} MAY_DISCARD DH2_SSS_TARGETS"),
                                            "fragment",
                                            &layout,
                                        );
                                        emit(
                                            "probe",
                                            vs.clone(),
                                            format!("{fs} DH2_SSS_TARGETS"),
                                            "fragment",
                                            &layout,
                                        );
                                    }
                                    if stages == Program::Hair.stages() {
                                        emit(
                                            "probe",
                                            vs.clone(),
                                            format!("{fs} DH2_OIT DH2_HAIR_LIST"),
                                            "fragment",
                                            &layout,
                                        );
                                    }
                                    emit(
                                        "probe",
                                        vs.clone(),
                                        format!("{fs} DH2_OIT"),
                                        "fragment",
                                        &layout,
                                    );
                                    if fog.is_empty() {
                                        for (ep, refract) in [
                                            ("full", ""),
                                            ("full", "DH2_REFRACTION"),
                                            ("reduced", ""),
                                        ] {
                                            for discard in ["", "MAY_DISCARD"] {
                                                emit(
                                                    "alpha_depth",
                                                    vs.clone(),
                                                    format!(
                                                        "{fs} DH2_ALPHA_DEPTH {refract} {discard}"
                                                    ),
                                                    ep,
                                                    &layout,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for projection in [
                "",
                "DH2_DECAL_NONE",
                "DH2_DECAL_PROJECTS_UV",
                "DH2_DECAL_PROJECTS_UV DH2_DECAL_DEPTH_BOX",
            ] {
                let inst = !projection.is_empty();
                let depth_box = projection.contains("DEPTH_BOX");
                if depth_box && (joints || !color.is_empty()) {
                    continue;
                }
                let layout = mesh_layout(false, joints, true, inst);
                for fx in ["", "DH2_DECAL_FX"] {
                    if !inst && !fx.is_empty() {
                        continue;
                    }
                    for fog in ["", "DH2_FOG_VERTEX"] {
                        let shape = if depth_box {
                            ""
                        } else {
                            "VERTEX_UVS_B DH2_AUTHORED_BASIS"
                        };
                        let instances = if inst { "DH2_DECAL_INSTANCES" } else { "" };
                        let probe = Program::Default.stages().forward(true, true).vertex;
                        let flags = format!("{base} {main} {color} {shape} {instances} {projection} {fx} {fog} {probe}");
                        for basis in ["DH2_NORMAL_W", "DH2_NORMAL_W DH2_DERIVED_BITANGENT"] {
                            let attrs = if depth_box { "" } else { basis };
                            let vs = format!("{flags} {skin} {attrs} DH2_DECAL");
                            let fs = format!("{flags} DH2_LOCAL_SHADOWS DH2_SURFACE_ENABLED");
                            emit(
                                "decal",
                                vs.clone(),
                                format!("{fs} MAY_DISCARD"),
                                "fragment",
                                &layout,
                            );
                            emit("decal", vs.clone(), fs, "fragment", &layout);
                            if fog.is_empty() {
                                for (ep, refract) in
                                    [("full", ""), ("full", "DH2_REFRACTION"), ("reduced", "")]
                                {
                                    for discard in ["", "MAY_DISCARD"] {
                                        emit("alpha_depth",vs.clone(),format!("{flags} DH2_LOCAL_SHADOWS DH2_SURFACE_ENABLED DH2_ALPHA_DEPTH {discard} {refract}"),ep,&layout);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
fn mesh_layout(prepass: bool, skin: bool, decal: bool, instances: bool) -> String {
    let mut view = vec!['-'; 70];
    let entries = if prepass {
        vec![(0, 'd'), (1, 'b'), (14, 't')]
    } else {
        vec![
            (0, 'd'),
            (1, 'd'),
            (2, 't'),
            (3, 's'),
            (5, 't'),
            (6, 's'),
            (8, 't'),
            (9, 't'),
            (10, 't'),
            (11, 'b'),
            (12, 'd'),
            (14, 't'),
            (20, 't'),
            (24, 't'),
            (25, 's'),
            (35, 't'),
            (36, 's'),
            (64, 't'),
            (65, 't'),
            (66, 's'),
            (67, 't'),
            (68, 't'),
            (69, 'b'),
        ]
    };
    for (b, k) in entries {
        view[b] = k;
    }
    let mut mat = vec!['-'; 177];
    mat[..13].copy_from_slice(&[
        'b', 't', 's', 't', 's', 't', 's', 't', 's', 't', 's', 't', 's',
    ]);
    let rust = include_str!("../src/app/materials.rs");
    let name = if decal {
        "struct DecalExtension {"
    } else {
        "struct ProbeExtension {"
    };
    for line in rust
        .split_once(name)
        .unwrap()
        .1
        .split_once('}')
        .unwrap()
        .0
        .lines()
    {
        let Some((kind, rest)) = line
            .trim()
            .strip_prefix("#[")
            .and_then(|l| l.split_once('('))
        else {
            continue;
        };
        let k = match kind {
            "storage" | "texture" => 't',
            "sampler" => 's',
            "uniform" => 'b',
            _ => continue,
        };
        let b: usize = rest.split([',', ')']).next().unwrap().parse().unwrap();
        mat[b] = k;
    }
    format!(
        "{}{}//{}/{}{}",
        if instances { "+" } else { "" },
        view.into_iter().collect::<String>(),
        if skin { "tt" } else { "t" },
        mat.into_iter().collect::<String>(),
        if !instances {
            ""
        } else if decal {
            "/tttts"
        } else {
            "/tt"
        }
    )
}
