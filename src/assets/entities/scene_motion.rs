//! Authored motion-only scene loops and the entity graphs that start them.
use std::sync::Arc;

use hashbrown::HashMap;

use super::{float, parse_declaration, vector, Document, Value};
use crate::archive::Catalog;

pub type Fields = Vec<(String, Value)>;
#[derive(Clone, Copy, Debug)]
pub enum Interpolation {
    Constant,
    Linear,
    CatmullRom,
    Bezier,
}
#[derive(Clone, Debug)]
pub struct CurveKey {
    pub time_ms: i32,
    pub position: [f32; 3],
    pub orientation: [f32; 3],
    pub tangent_in: [f32; 3],
    pub tangent_out: [f32; 3],
    pub angle_in: [f32; 3],
    pub angle_out: [f32; 3],
}
#[derive(Clone, Debug)]
pub struct MotionCurve {
    pub interpolation: Interpolation,
    pub keys: Vec<CurveKey>,
}
pub use super::event_graph::{atom, child, items};
fn object(f: &[(String, Value)]) -> &[(String, Value)] {
    child(f, "m_object")
}
fn number(f: &[(String, Value)], k: &str, d: f32) -> Result<f32, String> {
    float(f, k, d)
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("invalid {k}"))
}
fn angles(f: &[(String, Value)]) -> Result<[f32; 3], String> {
    Ok([
        number(f, "pitch", 0.)?,
        number(f, "yaw", 0.)?,
        number(f, "roll", 0.)?,
    ])
}
#[derive(Clone, Debug)]
pub struct MotionGroup {
    pub uid: u32,
    pub name: String,
    pub curve: MotionCurve,
}
#[derive(Clone, Debug)]
pub struct MotionClip {
    pub length_ms: i32,
    pub groups: Vec<MotionGroup>,
}

/// Accept a whole supported graph, rather than treating any scene containing a
/// motion key as an autonomous animation. Other cinematic resources stay owned
/// by their future scene runtime. No filename or entity-name exceptions.
pub fn parse_clip(text: &str) -> Result<MotionClip, String> {
    parse_clip_tracks(text, false).map(|(clip, _, _, _)| clip)
}

#[derive(Clone, Debug)]
pub struct AnimatedMotionClip {
    pub motion: MotionClip,
    pub animations: HashMap<u32, Vec<super::midnight::AnimKey>>,
    pub motion_groups: hashbrown::HashSet<u32>,
    pub blend_out_seconds: f32,
}

/// Prepare the same looping graph with both motion and skeletal tracks.
/// Admission is separate until the scene-driven skeleton owner is connected.
pub fn parse_animated_clip(text: &str) -> Result<AnimatedMotionClip, String> {
    let (motion, animations, motion_groups, blend_out_seconds) = parse_clip_tracks(text, true)?;
    Ok(AnimatedMotionClip {
        motion,
        animations,
        motion_groups,
        blend_out_seconds,
    })
}

fn parse_clip_tracks(
    text: &str,
    animated: bool,
) -> Result<
    (
        MotionClip,
        HashMap<u32, Vec<super::midnight::AnimKey>>,
        hashbrown::HashSet<u32>,
        f32,
    ),
    String,
> {
    let fields = parse_declaration(text)?;
    let edit = child(&fields, "edit");
    let blend_out = if animated {
        number(child(edit, "m_settings"), "m_blendOutTime", 0.3)?
    } else {
        0.3
    };
    let scenes: Vec<_> = items(child(edit, "m_scenes")).collect();
    if scenes.len() != 1 {
        return Err("requires one scene".into());
    }
    let scene = object(scenes[0]);
    let uid = atom(child(scene, "m_objUID"), "m_objUID").unwrap_or("0");
    let first = child(edit, "m_firstElement");
    if atom(first, "m_nextType") != Some("EAMNT_SCENE")
        || atom(child(first, "m_nextCPoint"), "sceneUID") != Some(uid)
    {
        return Err("first element does not enter the motion scene".into());
    }
    let next = child(scene, "m_nextElement");
    if atom(next, "m_nextType") != Some("EAMNT_NODE") {
        return Err("scene is not a graph loop".into());
    }
    let node_uid = atom(child(next, "m_nextCPoint"), "nodeUID");
    let loop_node = items(child(edit, "m_nodes"))
        .map(object)
        .find(|n| atom(child(n, "m_uid"), "m_objUID") == node_uid)
        .ok_or("missing loop node")?;
    let props = object(child(loop_node, "m_properties"));
    let looping = child(loop_node, "m_nextLooping");
    if atom(loop_node, "m_nodeType") != Some("EMNT_LOOP")
        || atom(props, "m_nbLoop") != Some("-1")
        || atom(looping, "m_nextType") != Some("EAMNT_SCENE")
        || atom(child(looping, "m_nextCPoint"), "sceneUID") != Some(uid)
    {
        return Err("requires an infinite self loop".into());
    }
    let length = number(child(scene, "m_properties"), "m_length", 0.)? as i32;
    if length <= 0 {
        return Err("invalid scene length".into());
    }
    let infos: Vec<_> = items(child(edit, "m_groupsInfo")).collect();
    let mut groups = Vec::new();
    let mut animations = HashMap::new();
    let mut motion_groups = hashbrown::HashSet::new();
    for wrapper in items(child(scene, "m_groups")) {
        let group = object(wrapper);
        if atom(group, "m_isDisabled") == Some("true") {
            continue;
        }
        let id = atom(child(group, "m_handle"), "groupUID").ok_or("missing group UID")?;
        let info = infos
            .iter()
            .copied()
            .find(|i| atom(child(i, "m_UID"), "m_objUID") == Some(id))
            .ok_or("missing group info")?;
        // Constructor8b5290: local motion axis=1, clamp loop=0, Bezier=4.
        if atom(info, "m_motionAxis").is_some() {
            return Err("explicit motion axis needs decoding".into());
        }
        if atom(info, "m_motionLoopMode").is_some() {
            return Err("explicit curve loop mode needs decoding".into());
        }
        let interpolation =
            match atom(info, "m_motionInterpolationMode").unwrap_or("ECI_BEZIER_TANGENT") {
                "ECI_CONST" => Interpolation::Constant,
                "ECI_LINEAR" => Interpolation::Linear,
                "ECI_CATMULLROMSPLINE" => Interpolation::CatmullRom,
                "ECI_BEZIER_TANGENT" => Interpolation::Bezier,
                other => return Err(format!("unsupported interpolation {other}")),
            };
        let tracks: Vec<_> = items(child(group, "m_lTracks")).map(object).collect();
        let motion_tracks: Vec<_> = tracks
            .iter()
            .copied()
            .filter(|t| atom(t, "m_trackType") == Some("EMTT_MOTION"))
            .collect();
        if motion_tracks.len() > 1
            || (!animated && motion_tracks.len() != 1)
            || tracks.iter().any(|t| {
                let kind = atom(t, "m_trackType");
                kind != Some("EMTT_MOTION") && !(animated && kind == Some("EMTT_ANIM"))
            })
        {
            return Err("scene has non-motion tracks".into());
        }
        let mut animation = Vec::new();
        for track in tracks
            .iter()
            .copied()
            .filter(|t| atom(t, "m_trackType") == Some("EMTT_ANIM"))
        {
            for key in items(child(track, "m_keys")) {
                if atom(key, "m_type") != Some("EMKT_CLIP")
                    || atom(child(key, "m_keyProp"), "m_class") != Some("arkMidnightKeyPropAnim")
                    || atom(key, "m_playingDirection").is_some_and(|direction| {
                        direction != "EMPD_BOTH" && direction != "EMPD_FORWARD"
                    })
                {
                    return Err("unsupported animation key".into());
                }
                let key = super::midnight::anim_key(key)?;
                if key.anim.is_empty() || key.duration_ms <= 0 {
                    return Err("invalid animation clip".into());
                }
                animation.push(key);
            }
        }
        let mut keys = Vec::new();
        for key in motion_tracks
            .first()
            .into_iter()
            .flat_map(|track| items(child(track, "m_keys")))
        {
            if atom(key, "m_type") != Some("EMKT_POINT") {
                return Err("non-point motion key".into());
            }
            let prop = child(key, "m_keyProp");
            if atom(prop, "m_class") != Some("arkMidnightKeyPropMotion") {
                return Err("non-motion property".into());
            }
            let p = object(prop);
            let pos =
                |name| vector(child(p, name), [0.; 3]).ok_or_else(|| format!("invalid {name}"));
            keys.push(CurveKey {
                time_ms: number(key, "m_startTime", 0.)? as i32,
                position: pos("m_position")?,
                orientation: angles(child(p, "m_orientation"))?,
                tangent_in: pos("m_tangentIn")?,
                tangent_out: pos("m_tangentOut")?,
                angle_in: angles(child(p, "m_tangentInOr"))?,
                angle_out: angles(child(p, "m_tangentOutOr"))?,
            });
        }
        if (!motion_tracks.is_empty() && keys.is_empty())
            || keys.windows(2).any(|p| p[0].time_ms >= p[1].time_ms)
            || (motion_tracks.is_empty() && animation.is_empty())
        {
            return Err("invalid motion key times".into());
        }
        let uid = id.parse().map_err(|_| "invalid group UID")?;
        if !motion_tracks.is_empty() {
            motion_groups.insert(uid);
        }
        if !animation.is_empty() {
            animations.insert(uid, animation);
        }
        groups.push(MotionGroup {
            uid,
            name: atom(info, "m_name").unwrap_or("").into(),
            curve: MotionCurve {
                interpolation,
                keys,
            },
        });
    }
    if groups.is_empty() {
        return Err("no motion groups".into());
    }
    Ok((
        MotionClip {
            length_ms: length,
            groups,
        },
        animations,
        motion_groups,
        blend_out,
    ))
}

pub use super::event_graph::{Node, Port};
#[derive(Clone, Debug)]
pub struct Graph {
    pub owner: String,
    pub nodes: Vec<Node>,
    pub clips: HashMap<String, Arc<crate::assets::midnight_scene::MotionScene>>,
    pub animated_clips: HashMap<String, Arc<crate::assets::midnight_scene::AnimatedScene>>,
}
/// Host leases replace the declaration pointers copied by1405329c0 and used
/// by140533460. A graph and its independent playbacks share immutable curves.
pub(crate) fn retain_clip(
    clip: &Arc<crate::assets::midnight_scene::MotionScene>,
) -> Arc<crate::assets::midnight_scene::MotionScene> {
    Arc::clone(clip)
}

/// The startup scene owner admits loops entered directly from LoadingEnd.
/// Later event-driven Stop/replay requires the general cinematic owner.
pub(crate) fn autonomous_scene_action(nodes: &[Node], node: &Node) -> bool {
    if node.class != "arkKisculeNodeActionMidnightControl" {
        return false;
    }
    let Some(play) = node
        .ports
        .iter()
        .find(|port| port.name == "Play" && port.kind.starts_with("Input"))
    else {
        return false;
    };
    if play.links.is_empty()
        || node.ports.iter().any(|port| {
            port.kind.starts_with("Input")
                && matches!(port.name.as_str(), "Stop" | "Break Loop")
                && !port.links.is_empty()
        })
    {
        return false;
    }
    play.links.iter().all(|(id, port)| {
        nodes
            .iter()
            .find(|source| source.id == *id)
            .is_some_and(|source| {
                source.class == "arkKisculeNodeLoadingEnd"
                    && source.ports.iter().any(|output| {
                        output.id == *port
                            && output.name == "LevelLoadedFirstTime"
                            && output.kind.starts_with("Output")
                    })
            })
    })
}
pub fn load(catalog: &Catalog, document: &Document) -> Result<Vec<Graph>, String> {
    load_cancellable(catalog, document, None)
}
pub(crate) fn load_cancellable(
    catalog: &Catalog,
    document: &Document,
    cancelled: Option<&dyn Fn() -> bool>,
) -> Result<Vec<Graph>, String> {
    use crate::assets::midnight_scene::{self, Error};
    fn selected<T>(value: Result<Arc<T>, Error>) -> Result<Option<Arc<T>>, String> {
        match value {
            Ok(value) => Ok(Some(value)),
            Err(Error::Projection(_) | Error::Absent(_)) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }
    let _tag = crate::platform::allocation_tags::tag("Motion scene resources");
    let mut cache = HashMap::new();
    let mut animated_cache = HashMap::new();
    let mut result = Vec::new();
    for entity in document.definitions.iter().filter(|d| d.kind == "entity") {
        let list = child(child(child(&entity.fields, "edit"), "m_kiscule"), "m_nodes");
        if !items(list).any(|n| {
            matches!(
                atom(n, "m_name"),
                Some(
                    "arkKisculeNodeActionMidnightKeyframeControl"
                        | "arkKisculeNodeActionMidnightControl"
                        | "arkKisculeNodeActionAngularPhysicsMotorControl"
                )
            )
        }) {
            continue;
        }
        let nodes = items(list)
            .map(super::event_graph::parse_node)
            .collect::<Result<Vec<_>, _>>()?;
        let mut clips = HashMap::new();
        let mut animated_clips = HashMap::new();
        for node in &nodes {
            let motion = node.class == "arkKisculeNodeActionMidnightKeyframeControl";
            let skeletal = autonomous_scene_action(&nodes, node);
            if !motion && !skeletal {
                continue;
            }
            if let Some(path) = atom(&node.params, "m_declMdnt").filter(|p| *p != "NULL") {
                if motion {
                    if !cache.contains_key(path) {
                        cache.insert(
                            path.to_owned(),
                            selected(midnight_scene::acquire_motion(catalog, path, cancelled))?,
                        );
                    }
                    if let Some(clip) = &cache[path] {
                        clips.insert(path.to_owned(), retain_clip(clip));
                    }
                }
                if skeletal {
                    if !animated_cache.contains_key(path) {
                        animated_cache.insert(
                            path.to_owned(),
                            selected(midnight_scene::acquire_animated(catalog, path, cancelled))?,
                        );
                    }
                    if let Some(clip) = &animated_cache[path] {
                        animated_clips.insert(path.to_owned(), Arc::clone(clip));
                    }
                }
            }
        }
        if !clips.is_empty()
            || !animated_clips.is_empty()
            || nodes
                .iter()
                .any(|n| n.class == "arkKisculeNodeActionAngularPhysicsMotorControl")
        {
            result.push(Graph {
                owner: entity.id.clone(),
                nodes,
                clips,
                animated_clips,
            });
        }
    }
    Ok(result)
}
