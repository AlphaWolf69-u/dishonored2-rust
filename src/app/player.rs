//! Host integration of the first-person player (`gameplay::player`): loads it
//! from the installed declarations, turns Bevy keyboard/mouse input into the
//! engine's bound action events (the IN_GAME binding set), answers its world
//! queries from the level collision, updates it on simulated game-clock
//! frames and places the Bevy camera at its view.
use hashbrown::{HashMap, HashSet};
use super::{game_to_view, view_to_game, BenchmarkSeconds, CursorGrabMode, CursorOptions, NavigationWorld, Projection};
use crate::archive::Catalog;
use crate::assets::animation_rig::{anim_basic, Clips, Rig};
use crate::gameplay::game_clock_runtime::{ClockRuntime, GamePaused};
use crate::gameplay::collision_filter::QueryFilter;
use crate::gameplay::navigation::CollisionWorld;
use crate::gameplay::options::DifficultyManager;
use crate::gameplay::pause_state::Character;
use crate::gameplay::player::body::{Body, BodySkeleton};
use crate::gameplay::player::camera::CameraDecl;
use crate::gameplay::player::character_proxy::{PlayerWorld, RayHit, WorldHit};
use crate::gameplay::player::controller::{ActionEvent, LookSettings, MOUSE_MOVE_KEY};
use crate::gameplay::player::midnight::{prepare_sounds_owned, PreparedScene};
use crate::gameplay::player::states::{scene_paths, Scenes};
use crate::gameplay::player::{decls, Player, PlayerSetup};
use crate::gameplay::shape_cast;
use crate::platform::{bindings, console};
use crate::rendering::bevy_backend::camera_projection::GameProjection;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseButtonInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use std::collections::{};

fn to_view(v: Vec3) -> Vec3 {
    game_to_view(v.to_array())
}

fn to_game(v: Vec3) -> Vec3 {
    Vec3::from(view_to_game(v))
}

/// The level collision in game coordinates (Z up). Level triangles are one
/// static body; placed colliders are bodies of their owner.
pub(in crate::app) mod collision;

pub(super) struct GameCollision<'a>(pub &'a CollisionWorld);

impl PlayerWorld for GameCollision<'_> {
    fn physics_material(&self, hit: &WorldHit)
        -> Option<&crate::assets::entities::physics_material::PhysicsMaterial> {
        self.0.physics_material(hit.key)
    }
    fn material(&self, hit: &WorldHit) -> Option<&str> {
        self.0.physics_material(hit.key).map(|material| material.name.as_str())
    }

    // The triangle's arkPhysicsMaterial; colliders without a resolved
    // material (placed models, entities) keep the material ctor's flags 3
    // (FUN_14008b640: mantle and vault allowed).
    fn surface(&self, hit: &WorldHit) -> crate::gameplay::player::character_proxy::SurfaceFlags {
        let material = self.0.physics_material(hit.key);
        crate::gameplay::player::character_proxy::SurfaceFlags {
            allow_mantle: material.is_none_or(|m| m.allow_mantle()),
            allow_vault: material.is_none_or(|m| m.allow_vault()),
        }
    }

    fn cast_shape(&self, filter: QueryFilter,
        shape: &[Vec3],
        rotation: Mat3,
        from: Vec3,
        displacement: Vec3,
        tolerance: f32,
        cast: &mut Vec<WorldHit>,
        start: Option<&mut Vec<WorldHit>>,
    ) {
        self.cast_shape_where(filter, shape, rotation, from, displacement, tolerance, cast, start, |_| true);
    }
    fn cast_shape_filtered(&self, filter: QueryFilter, shape: &[Vec3], rotation: Mat3,
        from: Vec3, displacement: Vec3, tolerance: f32, cast: &mut Vec<WorldHit>,
        start: Option<&mut Vec<WorldHit>>, _accepts_body: &mut dyn FnMut(u32,bool)->bool) {
        // Navigation owner indices are not WorldStorage body identities.
        self.cast_shape(filter,shape,rotation,from,displacement,tolerance,cast,start);
    }
    fn cast_ray(&self, filter: QueryFilter, from: Vec3, direction: Vec3, length: f32) -> Option<RayHit> {
        self.cast_ray_where(filter, from, direction, length, |_| true)
    }
}
impl GameCollision<'_> {
    fn cast_shape_where(&self, filter: QueryFilter,
        shape: &[Vec3],
        rotation: Mat3,
        from: Vec3,
        displacement: Vec3,
        tolerance: f32,
        cast: &mut Vec<WorldHit>,
        start: Option<&mut Vec<WorldHit>>,
        mut accepts_owner: impl FnMut(u32) -> bool,
    ) {
        let points: Vec<Vec3> = shape.iter().map(|p| to_view(from + rotation * *p)).collect();
        let motion = to_view(displacement);
        let (mut min, mut max) = (points[0], points[0]);
        for &p in &points {
            min = min.min(p).min(p + motion);
            max = max.max(p).max(p + motion);
        }
        let margin = Vec3::splat(tolerance.max(0.0) + 0.01);
        let mut start = start;
        let mut moved = Vec::new();
        for (key, triangle, owner) in self.0.triangles_in(min - margin, max + margin, filter) {
            if !accepts_owner(owner) { continue; }
            let body = if owner == u32::MAX { 0 } else { owner + 1 };
            let initial = shape_cast::closest(&points, &triangle);
            if let Some((fraction, contact)) = shape_cast::cast_from_contact(&points, motion, &triangle, 0.001, initial, &mut moved) {
                cast.push(WorldHit { user_data: 0, body_flags: 1, material_id: self.0.interaction_box_material_id(key), position: to_game(contact.position), normal: to_game(contact.normal), value: fraction, body, key });
            }
            if let Some(start) = start.as_deref_mut().filter(|_| tolerance > 0.0) {
                let contact = initial;
                if contact.distance <= tolerance {
                    start.push(WorldHit { user_data: 0, body_flags: 1, material_id: self.0.interaction_box_material_id(key), position: to_game(contact.position), normal: to_game(contact.normal), value: contact.distance, body, key });
                }
            }
        }
    }

    fn cast_ray_where(&self, filter: QueryFilter, from: Vec3, direction: Vec3, length: f32, accepts_owner: impl FnMut(u32) -> bool) -> Option<RayHit> {
        let start = to_view(from);
        let end = to_view(from + direction * length);
        let (distance, key, owner, [a, b, c]) = self.0.first_hit_details_where(start, end, filter, accepts_owner)?;
        let mut normal = to_game((b - a).cross(c - a).normalize_or_zero());
        if normal.dot(direction) > 0.0 {
            normal = -normal;
        }
        let body = if owner == u32::MAX { 0 } else { owner + 1 };
        Some(RayHit { user_data: 0, body_flags: 1, material_id: self.0.interaction_box_material_id(key), distance, position: from + direction * distance, normal, body, key })
    }
}

pub(super) fn character_name(character: Character) -> &'static str {
    match character {
        Character::Corvo => "corvo",
        Character::Emily => "emily",
    }
}

/// Only these rig fields remain necessary when resolving arm scene clips.
type ArmSceneRig = std::sync::Arc<Rig>;

fn text_of(catalog: &Catalog, path: &str) -> Result<Option<String>, String> {
    Ok(catalog.read(path).map_err(|e| e.to_string())?.map(crate::entities::owned_declaration_text))
}

/// One arm part (FUN_140770560 spawn + bind, FUN_140771a00 start): its
/// entity def's render model, the body tag it binds to, and its tree from
/// the shared locomotion decl in the "Empty" equip state.
fn load_arm(
    catalog: &Catalog,
    side: usize,
    part: &(Option<String>, String, bool),
    body: &Rig,
    camera: &CameraDecl,
    locomotion: &[(String, crate::entities::Value)],
    body_decl: &[(String, crate::entities::Value)],
) -> Result<(crate::gameplay::player::arms::Arm, ArmSceneRig), String> {
    use crate::gameplay::player::animation::{LocoData, LocoNode, SpeedSet, Transition};
    use crate::gameplay::player::arms::{Arm, ArmSkeleton};
    const EQUIP: &str = "Empty";
    let (Some(def), tag, visible) = part else { return Err(format!("arm part {side} has no entity")) };
    let read = |path: &str| text_of(catalog, path);
    let entity = crate::entities::player::resolved_decl("entitydef", def, read)?;
    let model = crate::entities::scene_motion::atom(crate::entities::scene_motion::child(&entity, "renderModelInfo"), "model")
        .ok_or_else(|| format!("{def} has no render model"))?
        .to_owned();
    let rig = Rig::acquire(catalog, &model)?;
    let (bind_joint, bind_t, bind_r) = body.tag(tag)?;
    let mut clips = Clips { catalog, rig: &rig, rest: &rig.skeleton.rest, animations: Vec::new(), loaded: HashMap::new() };
    let mut data = LocoData::default();
    data.idle_blend = decls::loco_idle_blend(locomotion)?;
    if let Some(alias) = decls::loco_arm_idle(locomotion, "Swimming", side, EQUIP) {
        data.swimming_idle = Some(clips.clip(&alias)?);
    }
    for (stance, speeds) in decls::loco_stances(locomotion, [EQUIP; 2])? {
        if let Some(alias) = decls::loco_arm_idle(locomotion, &stance, side, EQUIP) {
            data.idle_clips.insert(stance.clone(), clips.clip(&alias)?);
        }
        let mut sets: [Option<SpeedSet>; 4] = Default::default();
        for entry in speeds {
            if entry.speed >= 4 {
                continue;
            }
            if let Some(names) = &entry.arms[side] {
                // 703460 -> 243cd0 -> 243980 requires the selected set's
                // generated movement; the source then overrides average
                // speeds with this stance's three authored values.
                for name in names { rig.movement(name)?; }
                sets[entry.speed] = Some(SpeedSet { clips: [clips.clip(&names[0])?, clips.clip(&names[1])?, clips.clip(&names[2])?, clips.clip(&names[3])?], speeds: entry.speeds });
            }
        }
        data.stances.insert(stance, sets);
    }
    for (from, to, alias, blend_in, blend_out) in decls::loco_arm_transitions(locomotion, side, EQUIP)? {
        data.transitions.insert((from, to), Transition { clip: clips.clip(&alias)?, blend_in, blend_out });
    }
    let additives_name = rig.decl("animBasicDecl").ok_or_else(|| format!("{model} has no animBasicDecl"))?;
    let additives_fields = crate::entities::player::resolved_decl("animbasic", &additives_name, read)?;
    let additives = anim_basic(&mut clips, &additives_fields)?;
    let jump_items = decls::arm_jump_aliases(body_decl, side, EQUIP).map(|alias| alias.and_then(|a| additives.index_of(&a)));
    let skeleton = ArmSkeleton {
        data: rig.skeleton.clone(),
        root: rig.root.clone(),
        shoulder: rig.joint(&camera.arm_joints[side])?,
    };
    let animation_aliases = clips.loaded;
    let animations = clips.animations;
    let mut arm = Arm::new(model, *visible, bind_joint, (bind_t, bind_r), skeleton, animations, LocoNode::new(data), additives, jump_items);
    arm.entity_declaration = def.clone();
    arm.entity_class = crate::entities::player::entity_chain(def,&mut |path:&str|text_of(catalog,path))?
        .iter().rev().find_map(|layer|crate::entities::scene_motion::atom(layer,"class").map(str::to_owned))
        .ok_or_else(|| format!("arm {def} has no actual entity class"))?;
    if let Some(child)=crate::entities::scene_motion::atom(&entity,"m_carryAbleAudiocardPlayerDef")
        .filter(|value|!value.is_empty()&&!value.eq_ignore_ascii_case("NULL")) {
        return Err(format!("arm {def}: arkPlayer Spawn audiocard child {child} requires its actual constructor owner"));
    }
    arm.bind_tag = tag.clone();
    arm.rig = Some(rig.clone());
    arm.ai_tampering_declared = crate::entities::player::entity_component(def,"cpntaitampering",read)?.is_some();
    arm.animation_aliases = animation_aliases;
    arm.sound_settings = crate::entities::player::entity_component(def, "cpntaudio", read)?
        .map(|fields| crate::gameplay::sound::component::Settings::read(&fields)).transpose()?;
    Ok((arm, rig))
}

/// The body skeleton, its animsets' aliases and the stance clips
/// (`gameplay::player::body`).
fn load_body(
    catalog: &Catalog,
    body_model: &str,
    camera: &CameraDecl,
    locomotion: &[(String, crate::entities::Value)],
    body_decl: &[(String, crate::entities::Value)],
    additives: &[(String, crate::entities::Value)],
    scene_paths: &[String],
    listener: Option<crate::gameplay::sound::listener::Settings>,
    cancelled: Option<&dyn Fn() -> bool>,
) -> Result<(Body, Scenes), String> {
    let rig = Rig::acquire(catalog, body_model)?;
    let body_skeleton = BodySkeleton {
        data: rig.skeleton.clone(),
        root: rig.root.clone(),
        camera: rig.joint(&camera.camera_joint)?,
        controls: [rig.joint(&camera.head_joint)?, rig.joint(&camera.neck_joint)?, rig.joint(&camera.arms_joint)?],
        anchor: rig.skeleton.joint_names.iter().position(|n| n == "anchor_jnt"),
    };
    let mut clips = Clips { catalog, rig: &rig, rest: &body_skeleton.rest, animations: Vec::new(), loaded: HashMap::new() };
    let mut clip = |alias: &str| clips.clip(alias);
    use crate::gameplay::player::animation::{LocoData, SpeedSet, Transition};
    let mut body_data = LocoData::default();
    let mut bob_data = LocoData::default();
    for (stance, speeds) in decls::loco_stances(locomotion, ["Empty"; 2])? {
        let (mut body_sets, mut bob_sets): ([Option<SpeedSet>; 4], [Option<SpeedSet>; 4]) = Default::default();
        for entry in speeds {
            if entry.speed >= 4 {
                continue;
            }
            let set = |names: &[String; 4], clip: &mut dyn FnMut(&str) -> Result<usize, String>| -> Result<SpeedSet, String> {
                // 243980 validates the generated record before 243cd0
                // applies the selected stance's authored speed override.
                for name in names { rig.movement(name)?; }
                Ok(SpeedSet { clips: [clip(&names[0])?, clip(&names[1])?, clip(&names[2])?, clip(&names[3])?], speeds: entry.speeds })
            };
            if let Some(names) = &entry.body {
                body_sets[entry.speed] = Some(set(names, &mut clip)?);
            }
            if let Some(names) = &entry.bob {
                bob_sets[entry.speed] = Some(set(names, &mut clip)?);
            }
        }
        body_data.stances.insert(stance.clone(), body_sets);
        bob_data.stances.insert(stance, bob_sets);
    }
    for (from, to, alias, blend_in, blend_out) in decls::loco_transitions(locomotion)? {
        if !alias.is_empty() {
            body_data.transitions.insert((from, to), Transition { clip: clip(&alias)?, blend_in, blend_out });
        }
    }
    let mut lean_clips = [None; 2];
    for (slot, alias) in lean_clips.iter_mut().zip(decls::lean_aliases(body_decl)) {
        if let Some(alias) = alias {
            *slot = Some(clip(&alias)?);
        }
    }
    let node = anim_basic(&mut clips, additives)?;
    let mut clip = |alias: &str| clips.clip(alias);
    let jump_items = decls::camera_jump_aliases(body_decl).map(|alias| alias.and_then(|a| node.index_of(&a)));
    let parts = decls::arm_parts(body_decl)?;
    let mut arms = Vec::new();
    let mut arm_rigs = Vec::new();
    let separate_rigs = catalog.has_overlays()
        || std::env::var("DH2_DEBUG_SEPARATE_PLAYER_RIGS").as_deref() == Ok("1");
    for (side, part) in parts.iter().enumerate() {
        let (arm, arm_rig) = load_arm(catalog, side, part, &rig, camera, locomotion, body_decl)?;
        arms.push(arm);
        arm_rigs.push(arm_rig);
    }
    // 1400607f0 reuses the acquired definition; scene clips need the same rig.
    // Mutable overlays and the diagnostic retain the former read order.
    if separate_rigs {
        arm_rigs.clear();
        for arm in &arms { arm_rigs.push(std::sync::Arc::new(Rig::load(catalog, &arm.model)?)); }
    }
    use crate::gameplay::sound::Emitter;
    let arm_models: Vec<String> = arms.iter().map(|arm| arm.model.clone()).collect();
    let casting = [
        ("PlayerBody", body_model, Emitter::PlayerBody),
        ("PlayerCamera", body_model, Emitter::PlayerBody),
        ("PlayerLeftArm", arm_models[0].as_str(), Emitter::PlayerLeftArm),
        ("PlayerRightArm", arm_models[1].as_str(), Emitter::PlayerRightArm),
    ];
    // The states' midnight scenes: the player group's clips of every scene
    // the graph reaches for this body md6.
    let mut scenes = Scenes::new();
    // The arm groups resolve through each arm's own animsets.
    let mut arm_clips: Vec<Clips> = arms
        .iter_mut()
        .zip(&arm_rigs)
        .map(|(arm, rig)| Clips { catalog, rig, rest: &rig.skeleton.rest, animations: std::mem::take(&mut arm.animations), loaded: std::mem::take(&mut arm.animation_aliases) })
        .collect();
    for path in scene_paths {
        let resource = format!("generated/decls/midnightscene/{path}.decl");
        let decl = crate::assets::midnight_scene::acquire_player(catalog, path, cancelled)
            .map_err(|error| format!("{resource}: {error}"))?;
        let sounds = prepare_sounds_owned(catalog, &decl, &casting)?;
        let count = decl.scenes.len();
        let mut prepared = PreparedScene { clips: vec![Vec::new(); count], arm_clips: [vec![Vec::new(); count], vec![Vec::new(); count]],
            equipment_clips: [vec![Vec::new(); count], vec![Vec::new(); count]], decl, sounds,
            animation_sounds: Default::default() };
        for index in super::player_actions::scene_indices(&prepared, [body_model, &arm_models[0], &arm_models[1], "", ""])
            .map_err(|e| format!("{resource}: {e}"))? {
            if let Some(g) = prepared.group_for_model(index, 0, body_model).map_err(|e| format!("{resource}: {e}"))? {
                let keys = &prepared.decl.scenes[index].groups[g].anim_keys;
                prepared.clips[index] = keys.iter().map(|k| clip(&k.anim)).collect::<Result<_, _>>()?;
                for (key, &index) in keys.iter().zip(&prepared.clips[index]) {
                    prepared.animation_sounds.prepare(0, index, &rig, &key.anim)?;
                }
            }
            for (side, clips) in arm_clips.iter_mut().enumerate() {
                if let Some(g) = prepared.group_for_model(index, side + 1, &arm_models[side]).map_err(|e| format!("{resource}: {e}"))? {
                    let keys = &prepared.decl.scenes[index].groups[g].anim_keys;
                    prepared.arm_clips[side][index] = keys.iter().map(|k| clips.clip(&k.anim)).collect::<Result<_, _>>()?;
                    for (key, &index) in keys.iter().zip(&prepared.arm_clips[side][index]) {
                        prepared.animation_sounds.prepare(side + 1, index, clips.rig, &key.anim)?;
                    }
                }
            }
        }
        scenes.insert(path.clone(), std::sync::Arc::new(prepared));
    }
    for (arm, clips) in arms.iter_mut().zip(arm_clips) {
        arm.animations = clips.animations;
        arm.animation_aliases = clips.loaded;
    }
    for (arm,rig) in arms.iter_mut().zip(&arm_rigs) {
        for (alias,&clip) in &arm.animation_aliases {arm.animation_sounds.prepare(0,clip,rig,alias)?;}
    }
    let animation_aliases = clips.loaded;
    let animations = clips.animations;
    let body_node = crate::gameplay::player::animation::LocoNode::new(body_data);
    let bob_node = crate::gameplay::player::animation::LocoNode::new(bob_data);
    let mut body = Body::new(body_skeleton, animations, Default::default(), body_node, bob_node);
    body.animation_aliases = animation_aliases;
    for (alias,&clip) in &body.animation_aliases {body.animation_sounds.prepare(0,clip,&rig,alias)?;}
    for name in rig.tag_names() {
        if !body.tags.contains_key(name) {
            body.tags.insert(name.to_owned(), rig.tag(name)?);
        }
    }
    body.sound_listener = listener.map(|settings| crate::gameplay::sound::listener::Binding::resolve(settings, &rig.skeleton.joint_names));
    body.footstep_settings = decls::footstep_settings(body_decl)?;
    body.arms = arms;

    body.lean_clips = lean_clips;
    body.hit_items = decls::hit_reaction_aliases(body_decl).map(|alias| alias.and_then(|name| node.index_of(name)));
    body.additives = node;
    body.jump_items = jump_items;
    Ok((body, scenes))
}

pub(super) fn load_player_setup(catalog: &Catalog, character: Character) -> Result<PlayerSetup, String> {
    load_player_setup_with_source(catalog, character, &mut Default::default())
}

pub(super) fn load_player_setup_with_source(catalog: &Catalog, character: Character,
    source: &mut crate::entities::player::DeclarationSource) -> Result<PlayerSetup, String> {
    load_player_setup_with_source_cancellable(catalog, character, source, None)
}

pub(super) fn load_player_setup_with_source_cancellable(catalog: &Catalog, character: Character,
    source: &mut crate::entities::player::DeclarationSource,
    cancelled: Option<&dyn Fn() -> bool>) -> Result<PlayerSetup, String> {
    let declarations = source.full(catalog, character_name(character))?;
    let camera = decls::camera(&declarations.camera)?;
    let states = decls::states(&declarations)?;
    let swimming_equipment = decls::swimming_equipment_states(&declarations)?;
    let slash_rules = states.iter().find_map(|state| match &state.kind {
        crate::gameplay::player::states::Kind::Slash(declaration) => Some(declaration.rule_handler.as_str()),
        _ => None,
    }).map(|name| crate::assets::slash_rules::Definition::acquire(catalog, name)).transpose()?;
    let mut scene_paths = scene_paths(&states);
    let hit_reactions = crate::gameplay::player::hit_reaction::read(&declarations.controller)?;
    for (name, reaction) in &hit_reactions {
        if matches!(name.as_str(), "PLAYER_HITREACT_STUMBLE" | "PLAYER_HITREACT_KNOCKDOWN") { continue; }
        for path in reaction.scenes.iter().flatten() {
            if !scene_paths.iter().any(|existing| existing.as_str() == path.as_ref()) {
                scene_paths.push(path.to_string());
            }
        }
    }
    for path in crate::gameplay::player::states::scene_paths(&swimming_equipment) {
        if !scene_paths.contains(&path) { scene_paths.push(path); }
    }
    let listener = if catalog.has_overlays() || std::env::var_os("DH2_PLAYER_DECL_READ_BASELINE").is_some() {
        let trace = std::env::var_os("DH2_PLAYER_DECL_READ_TRACE").is_some();
        crate::entities::player::entity_component(
            &format!("models/characters/player/{}/body.def", character_name(character)), "cpntaudiolistener",
            |path| {
                if trace && crate::entities::player::player_listener_trace_path(path) {
                    eprintln!("PLAYER_DECL_READ owner=listener character={} path={path}", character_name(character));
                }
                text_of(catalog, path)
            },
        )?.map(|fields| crate::gameplay::sound::listener::Settings::read(&fields)).transpose()?
    } else { declarations.audio_listener.clone().transpose()? };
    let (mut body, scenes) =
        load_body(catalog, &declarations.body_model, &camera, &declarations.locomotion, &declarations.body, &declarations.additives, &scene_paths, listener, cancelled)?;
    body.sound_settings = crate::gameplay::sound::component::Settings::read(&declarations.audio)?;
    //State-declaration references are acquired on this EXISTING player worker,
    //before publication. No contact-frame archive read or all-DB pair preload.
    let mut contact_names = Vec::<String>::new();
    for state in &states {
        for step in [
            &state.navigation.footstep,
            &state.navigation.footstep_upstairs,
            &state.navigation.footstep_downstairs,
        ] {
            if let Some(name) = &step.material {
                contact_names.push(name.clone());
            }
        }
        match &state.kind {
            crate::gameplay::player::states::Kind::Falling(decl) => {
                contact_names.extend(
                    [
                        decl.landing_material.as_deref(),
                        decl.dead_landing_material.as_deref(),
                    ]
                    .into_iter()
                    .flatten()
                    .map(str::to_owned),
                );
            }
            crate::gameplay::player::states::Kind::Sliding(decl) => {
                contact_names.extend(decl.contact_material.as_deref().map(str::to_owned));
            }
            _ => {}
        }
    }
    contact_names.sort_unstable();
    contact_names.dedup();
    body.contact_materials = contact_names
        .into_iter()
        .map(|name| {
            crate::assets::entities::physics_material::resources::acquire_with(
                catalog,
                &name,
                |path| text_of(catalog, path),
            )
        })
        .collect::<Result<Vec<_>, String>>()?
        .into();
    let attributes = decls::attributes(&declarations.attributes)?;
    let health = decls::health(&declarations.health)?;
    let drowning_damage = decls::drowning_damage_decl(&declarations.breath);
    let accepts_water_damage = match drowning_damage {
        Some(name) => {
            let damage = crate::entities::player::resolved_decl("damage", name, |path| text_of(catalog, path))?;
            decls::accepts_water_damage(&declarations.health, &damage)?
        }
        None => false,
    };
    Ok(PlayerSetup {
        pickup_components: declarations.pickup_components,
        ai_tampering_declared: declarations.ai_tampering_declared,
        chaos: crate::gameplay::player::chaos::Definition::acquire(catalog,&declarations.chaos)?,
        combat_fx: crate::gameplay::player::combat_fx::Definition::acquire(catalog, &declarations.fx)?,
        physics: decls::physics(&declarations.physics)?,
        camera,
        mapping: decls::states_mapping(&declarations.controller)?,
        states,
        rules: decls::rules(&declarations.mode)?,
        default_state: decls::default_state(&declarations.mode),
        attributes,
        ranged_target: crate::gameplay::player::weapons::shooting::RangedTargetDecl::read(&declarations.ranged_target_sensor)?,
        rune_charms: std::sync::Arc::new(crate::gameplay::player::weapons::heart::sensor::Definition::read(&declarations.rune_charms_sensor)?),
        body,
        autocrouch: decls::autocrouch_sensor(&declarations.autocrouch_sensor)?,
        lean: decls::lean_sensor(&declarations.lean_sensor)?,
        mantle: decls::mantle_sensor(&declarations.mantle_sensor)?,
        slipping: decls::slipping_thresholds(&declarations.controller)?,
        scenes,
        md6: declarations.body_model.clone(),
        health,
        damage_receiver: crate::gameplay::damage::Receiver::read(&declarations.health)?,
        hit_reactions,
        fall_damage: decls::fall_damage_decl(&declarations)
            .map(|path| crate::assets::damage::Declaration::acquire(catalog, path)).transpose()?,
        drowning_damage: drowning_damage.map(|path| crate::assets::damage::Declaration::acquire(catalog, path)).transpose()?,
        inventory_health_damage: crate::assets::damage::Declaration::acquire_inventory_health(catalog)?,
        slash_rules,
        mana: decls::mana(&declarations.mana)?,
        mana_regen_sound: crate::assets::entities::scene_motion::atom(&declarations.mana,"m_beginRegenSoundEvent")
            .filter(|name|!name.is_empty()&&!name.eq_ignore_ascii_case("NULL"))
            .map(|name|crate::assets::wwise::event_resources::acquire_with(catalog,name,|path|
                crate::assets::declaration_texts::read_common_or_catalog(catalog,path))).transpose()?,
        adrenaline: decls::adrenaline(&declarations.adrenaline)?,
        swimming_settings: crate::gameplay::player::swimming::SwimmingSettings::read(&declarations.controller)?,
        swimming_states: decls::swimming_states(&declarations)?,
        swimming_equipment,
        swimming_rules: decls::rules(&declarations.swimming_mode)?,
        swimming_default_state: decls::default_state(&declarations.swimming_mode),
        swimming_has_mantle: declarations.swimming_states.iter().any(|(kind, _)| kind == "playerstateswimmantle"),
        swimming_read_note: decls::swimming_read_note(&declarations)?,
        swimming_death: decls::swimming_death(&declarations)?,
        breath: {
            let mut breath = decls::breath(&declarations.breath)?;
            breath.audio = crate::gameplay::player::breath_audio::Runtime::acquire(catalog, &declarations.breath)?;
            breath
        },
        accepts_water_damage,
        drowning_damage_enabled: drowning_damage.is_some(),
    })
}

/// The player, or why it is unavailable (no collision, no player start or
/// declarations that failed to load).
#[derive(Resource)]
pub(super) struct PlayerState {
    pub(super) player: Option<Player>,
    /// Host diagnostic free camera (G); the player does not simulate.
    pub(super) debug_free_fly: bool,
    /// The difficulty manager the body's lean limits read.
    pub(super) difficulty: Option<DifficultyManager>,
}

/// The installed difficulty manager as the game creates it (FUN_140648590):
/// the current preset from `ark_difficulty_current` and the profile's
/// custom values.
pub(super) fn load_difficulty(catalog: &Catalog) -> Option<DifficultyManager> {
    let mut manager = DifficultyManager::acquire(catalog, &mut |path| catalog.read(path).ok().flatten())
        .map_err(|error| eprintln!("Difficulty manager unavailable, lean unlimited: {error}"))
        .ok()?;
    manager.current = console::shared().read().cvars.int("ark_difficulty_current").unwrap_or(0);
    let profile = crate::gameplay::save_list::Saves::locate()
        .and_then(|s| crate::gameplay::save_list::read_profile(&s.folder))
        .unwrap_or_default();
    manager.read_custom(&profile);
    Some(manager)
}

/// Bound action events since the last simulated frame, the mouse sample
/// ring (FUN_1400d23a0) and the held actions for the debug free camera.
#[derive(Resource, Default)]
pub(super) struct PlayerInput {
    events: Vec<ActionEvent>,
    ring: [[f32; 2]; 16],
    index: usize,
    mouse_moving: bool,
    cleared: bool,
    wheel_blocked: bool,
    pub(super) held: HashSet<i32>,
}

impl PlayerInput {
    fn push(&mut self, event: ActionEvent) {
        if event.flags & 2 == 0 {
            if event.flags & 1 != 0 {
                self.held.insert(event.action);
            } else {
                self.held.remove(&event.action);
            }
        }
        self.events.push(event);
    }
}

pub(super) fn look_settings() -> LookSettings {
    let console = console::shared().read();
    let cvars = &console.cvars;
    let d = LookSettings::default();
    LookSettings {
        mouse_clamp: cvars.float("g_mouseClamp").unwrap_or(d.mouse_clamp),
        mouse_sensitivity: cvars.float("g_mouseSensitivity").unwrap_or(d.mouse_sensitivity),
        invert_mouse_y: cvars.int("g_invertMouseYAxis").is_some_and(|v| v != 0),
        invert_look_y: cvars.int("g_invertLookYAxis").is_some_and(|v| v != 0),
        fix_mouse_sensibility: cvars.int("g_fixMouseSensibility").is_none_or(|v| v != 0),
        look_stick_sensitivity: [
            cvars.float("g_lookStickSensitivityX").unwrap_or(1.0),
            cvars.float("g_lookStickSensitivityY").unwrap_or(1.0),
        ],
        sprint_toggle: cvars.int("g_sprintToggle").is_none_or(|v| v != 0),
        lean_toggle: cvars.int("g_leanToggle").is_none_or(|v| v != 0),
    }
}

/// `ark_playerSmoothedLoco` and the head-bob option `ark_playerBobAmount`.
pub(super) fn body_settings(difficulty: Option<&DifficultyManager>) -> (crate::gameplay::player::body::BodySettings, i32) {
    let console = console::shared().read();
    let current = console.cvars.int("ark_difficulty_current").unwrap_or(0);
    (crate::gameplay::player::body::BodySettings {
        smoothed_loco: console.cvars.int("ark_playerSmoothedLoco").is_none_or(|v| v != 0),
        bob_amount: console.cvars.float("ark_playerBobAmount").unwrap_or(1.0),
        small_fall_cooldown: console.cvars.float("ark_playerSmallFallCooldown").unwrap_or(0.5),
        lean_limits: difficulty.map_or([1.0; 2], |manager| manager.lean_limits(current)),
    }, current)
}

fn base_fov() -> f32 {
    console::shared().read().cvars.float("ark_fieldOfView").unwrap_or(80.0)
}

/// DirectInput buttons 0..6 are engine codes 0xe0..0xe6.
pub(super) fn mouse_button_key(button: MouseButton) -> Option<u32> {
    Some(match button {
        MouseButton::Left => 0xe0,
        MouseButton::Right => 0xe1,
        MouseButton::Middle => 0xe2,
        MouseButton::Back => 0xe3,
        MouseButton::Forward => 0xe4,
        MouseButton::Other(n) if n < 7 => 0xe0 + n as u32,
        _ => return None,
    })
}

/// FUN_14003ab70: a bound key becomes `{action, key, v0, v1, flags}`;
/// command bindings (action 0) are not player input.
fn bound(key: u32) -> i32 {
    console::shared().read().bindings.sets[bindings::IN_GAME]
        .get(key as usize)
        .map_or(0, |binding| binding.action)
}

pub(super) fn sample_player_input(
    mut keys: MessageReader<KeyboardInput>,
    mut buttons: MessageReader<MouseButtonInput>,
    mut gamepad: MessageReader<bevy::input::gamepad::GamepadButtonStateChangedEvent>,
    motion: Res<AccumulatedMouseMotion>,
    cursor: Single<&CursorOptions>,
    paused: Res<GamePaused>,
    wheel: Option<Res<super::power_wheel::State>>,
    physical: (Option<Res<ButtonInput<KeyCode>>>, Option<Res<ButtonInput<MouseButton>>>, Query<&bevy::input::gamepad::Gamepad>),
    mut input: ResMut<PlayerInput>,
) {
    if wheel.as_ref().is_some_and(|wheel|wheel.blocks_input()) {
        keys.clear();buttons.clear();gamepad.clear();
        input.events.clear();input.held.clear();input.ring.fill([0.;2]);
        input.mouse_moving=false;input.cleared=true;
        input.wheel_blocked = true;
        return;
    }
    if paused.0 {
        keys.clear();
        buttons.clear();
        gamepad.clear();
        return;
    }
    for event in keys.read() {
        if event.repeat {
            continue;
        }
        let Some(key) = super::engine_keys::engine_key(event.key_code) else { continue };
        let action = bound(key);
        if action != 0 {
            input.push(ActionEvent { action, key, value: [0.0; 2], flags: (event.state == ButtonState::Pressed) as u32 });
        }
    }
    for event in buttons.read() {
        let Some(key) = mouse_button_key(event.button) else { continue };
        let action = bound(key);
        if action != 0 {
            input.push(ActionEvent { action, key, value: [0.0; 2], flags: (event.state == ButtonState::Pressed) as u32 });
        }
    }
    for event in gamepad.read() {
        let Some(key) = super::engine_keys::gamepad_key(event.button) else { continue };
        let action = bound(key);
        if action != 0 {
            input.push(ActionEvent { action, key, value: [0.0; 2], flags: (event.state == ButtonState::Pressed) as u32 });
        }
    }
    // The wheel owns button edges while open. On relinquishing input, sample
    // the physically held movement bindings once (4f7530 resumes gameplay).
    if std::mem::take(&mut input.wheel_blocked) {
        use crate::gameplay::player::controller::{
            ACTION_MOVE_BACKWARD, ACTION_MOVE_FORWARD, ACTION_MOVE_LEFT, ACTION_MOVE_RIGHT,
            ACTION_SPRINT,
        };
        let (keyboard, mouse, gamepads) = physical;
        let held_keys = keyboard.iter().flat_map(|keys| keys.get_pressed().copied().filter_map(super::engine_keys::engine_key));
        let held_mouse = mouse.iter().flat_map(|keys| keys.get_pressed().copied().filter_map(mouse_button_key));
        let held_gamepad = gamepads.iter().flat_map(|pad| pad.get_pressed().copied().filter_map(super::engine_keys::gamepad_key));
        for key in held_keys.chain(held_mouse).chain(held_gamepad) {
            let action = bound(key);
            if matches!(
                action,
                ACTION_MOVE_FORWARD
                    | ACTION_MOVE_BACKWARD
                    | ACTION_MOVE_LEFT
                    | ACTION_MOVE_RIGHT
                    | ACTION_SPRINT
            )
                && !input.held.contains(&action)
            {
                input.push(ActionEvent { action, key, value: [0.; 2], flags: 1 });
            }
        }
    }
    // The mouse only drives look while the window owns it.
    let delta = if cursor.grab_mode == CursorGrabMode::Locked { motion.delta } else { Vec2::ZERO };
    let index = input.index;
    input.ring[index] = [delta.x, delta.y];
    input.index = (index + 1) & 15;
    let samples = console::shared().read().cvars.float("g_mouseSmooth").unwrap_or(1.0) as usize;
    let samples = samples.clamp(1, 15);
    let mut average = [0.0f32; 2];
    for k in 0..samples {
        let sample = input.ring[(index + 16 - k) & 15];
        average[0] += sample[0];
        average[1] += sample[1];
    }
    average = average.map(|v| v / samples as f32);
    let action = bound(MOUSE_MOVE_KEY);
    if average[0] * average[0] + average[1] * average[1] > f32::EPSILON {
        input.mouse_moving = true;
        if action != 0 {
            input.push(ActionEvent { action, key: MOUSE_MOVE_KEY, value: average, flags: 3 });
        }
    } else if input.mouse_moving {
        input.mouse_moving = false;
        if action != 0 {
            input.push(ActionEvent { action, key: MOUSE_MOVE_KEY, value: [0.0; 2], flags: 2 });
        }
    }
}

/// DH2_BENCHMARK_WALK=1 with DH2_BENCHMARK_PATH: the benchmark keeps the
/// player and walks it along the waypoints' ground positions, holding the
/// forward action, so player movement is measured. debug_ steering: at the
/// start and at each turn the player is teleported in place to face the
/// next waypoint, there and back along the list.
#[derive(Default)]
pub(super) struct DebugBenchmarkWalk {
    targets: Vec<Vec3>,
    next: usize,
    step: isize,
    started: bool,
    stalled: f32,
    last: Vec3,
}

pub(super) fn debug_benchmark_walk_enabled() -> bool {
    std::env::var("DH2_BENCHMARK_WALK").as_deref() == Ok("1")
}

impl DebugBenchmarkWalk {
    fn targets() -> Vec<Vec3> {
        std::env::var("DH2_BENCHMARK_PATH").ok().map_or_else(Vec::new, |value| value.split(';').filter_map(|point| {
            let v: Vec<f32> = point.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (v.len() >= 3).then(|| Vec3::new(v[0], v[1], v[2] - super::controls::DEBUG_CAMERA_EYE_HEIGHT))
        }).collect())
    }

    /// The forward press to add this frame, after steering the player.
    fn steer(&mut self, player: &mut Player, dt: f32) -> Option<ActionEvent> {
        let forward = |down: bool| ActionEvent { action: crate::gameplay::player::controller::ACTION_MOVE_FORWARD,
            key: 0, value: [0.0; 2], flags: down as u32 };
        if !self.started {
            self.targets = Self::targets();
            if self.targets.len() < 2 { return None; }
            self.started = true;
            self.next = 1;
            self.step = 1;
            let start = self.targets[0];
            let to = self.targets[1] - start;
            player.teleport(start, to.y.atan2(to.x));
            self.last = start;
            println!("BENCHMARK walking {} waypoints", self.targets.len());
            return Some(forward(true));
        }
        if self.targets.len() < 2 { return None; }
        let feet = player.feet();
        let moved = (feet - self.last).truncate().length();
        self.last = feet;
        self.stalled = if moved < 0.5 * dt { self.stalled + dt } else { 0.0 };
        let reached = (self.targets[self.next] - feet).truncate().length() < 1.5;
        if !reached && self.stalled < 1.0 { return None; }
        let last = self.targets.len() as isize - 1;
        let mut next = self.next as isize + self.step;
        if next < 0 || next > last { self.step = -self.step; next = self.next as isize + self.step; }
        self.next = next as usize;
        self.stalled = 0.0;
        let to = self.targets[self.next] - feet;
        println!("BENCHMARK walk turn feet={feet:?} reached={reached} next={} target={:?}", self.next, self.targets[self.next]);
        player.teleport(feet, to.y.atan2(to.x));
        Some(forward(true))
    }
}

/// Source8ad260's Midnight/message phase precedes player component updates.
pub(super) fn prepare_animation_frame(world: &mut World) -> Result<(), String> {
    if world.get_resource::<GamePaused>().is_none_or(|paused| paused.0) { return Ok(()); }
    let Some(clock) = world.get_resource::<ClockRuntime>().filter(|clock| clock.advanced()) else { return Ok(()); };
    let marker = clock.clock().map_err(str::to_owned)?.frame_marker();
    let dt = clock.player_delta().map_err(str::to_owned)?;
    let now = clock.player_time().map_err(str::to_owned)?;
    let Some(state) = world.get_resource::<PlayerState>() else { return Ok(()); };
    if state.player.is_none() || state.debug_free_fly
        || world.contains_resource::<BenchmarkSeconds>() && !debug_benchmark_walk_enabled()
        || !world.contains_resource::<NavigationWorld>()
        || !world.contains_resource::<super::physics_scene::PhysicsScene>()
        || !world.contains_resource::<super::interaction_focus::DiscoveredDocuments>() { return Ok(()); }
    world.resource_scope(|world, mut state: Mut<PlayerState>| {
        let player = state.player.as_mut().ok_or("player animation owner disappeared")?;
        let mut inventory = world.get_resource_mut::<super::interaction_focus::DiscoveredDocuments>()
            .ok_or("player animation inventory owner disappeared")?;
        super::player_actions::prepare_animation_frame(player, &mut inventory, marker, dt, now);
        Ok(())
    })
}

/// The simulated frame (input dispatch happens only on simulated frames;
/// unsimulated frames keep accumulating events), then the view.
pub(super) fn update_player(
    clock: Res<ClockRuntime>,
    paused: Res<GamePaused>,
    benchmark: Option<Res<BenchmarkSeconds>>,
    collision: Option<Res<NavigationWorld>>,
    mut state: ResMut<PlayerState>,
    mut input: ResMut<PlayerInput>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut sound_events: MessageWriter<super::audio::SoundEvent>,
    mut contact_sounds: MessageWriter<super::audio::ContactSound>,
    query: (Local<DebugBenchmarkWalk>, Local<std::cell::RefCell<collision::Scratch>>,
        Option<Res<super::physics_scene::PhysicsScene>>,
        Option<ResMut<crate::rendering::bevy_backend::camera_scene::FxSimulation>>,
        ResMut<super::audio::ContactSources>, Option<Res<crate::frame_profile::CpuFrameProfile>>),
    water: Res<crate::rendering::bevy_backend::water_scene::WaterSceneFrame>,
    swimming_surface: Res<crate::rendering::bevy_backend::water_scene::SwimmingSurfaceMailbox>,
    water_scene: Option<Res<super::water_scene::WaterScene>>,
    inventory: Option<ResMut<super::interaction_focus::DiscoveredDocuments>>,
    mut actions: Option<ResMut<super::player_actions::PlayerActions>>,
    logic: Option<Res<crate::gameplay::game_logic::GameLogic>>,
) -> Result<(), bevy::ecs::error::BevyError> {
    let (mut walk, query_scratch, scene, mut simulation, mut contact_sources, profile) = query;
    let _span = profile.as_ref().map(|p| p.measure(crate::frame_profile::PLAYER_UPDATE));
    let walking = benchmark.is_some() && debug_benchmark_walk_enabled();
    if (benchmark.is_some() && !walking) || state.debug_free_fly {
        input.events.clear();
        return Ok(());
    }
    let PlayerState {
        player, difficulty, ..
    } = &mut *state;
    let (Some(player), Some(collision)) = (player.as_mut(), collision) else {
        return Ok(());
    };
    if paused.0 {
        // In a non-game logic state the input components are cleared.
        input.events.clear();
        if !input.cleared {
            player.controller.clear();
            player.clear_power_inputs();
            input.held.clear();
            input.cleared = true;
        }
        return Ok(());
    }
    input.cleared = false;
    let Some(scene)=scene.as_deref() else{return Ok(());};
    let query_owner = match scene.point_queries() {
        Ok(owner) => owner,
        Err(error) => return Err(error.into()),
    };
    let query_world = match query_owner.read() {
        Ok(world) => world,
        Err(_) => return Err("Player canonical query owner is poisoned".into()),
    };
    let world = collision::Collision::new(&collision.0,scene,&query_world,&query_scratch);
    player.swimming_contact = water.0.as_ref().and_then(|water| {
        let plane = water.head_water_surface?;
        let current = water_scene.as_ref()?.swimming_current()?;
        let surface = swimming_surface
            .latest()
            .filter(|surface| surface.plane == Some(plane));
        Some(crate::gameplay::player::swimming::SwimmingContact {
            plane,
            head: surface.and_then(|surface| surface.head).unwrap_or(plane),
            body: surface.and_then(|surface| surface.body).unwrap_or(plane),
            ocean_level: surface.and_then(|surface| surface.ocean_level),
            samples: surface.and_then(|surface| surface.samples),
            current: Vec3::from_array(current),
        })
    });
    let base = base_fov();
    if let Ok(game_clock) = clock.clock() {
        if clock.advanced() {
            let dt = clock.player_delta().unwrap_or(0.0);
            let frame_delta = game_clock.delta(0).unwrap_or(0.0);
            player.set_entity_event_time(game_clock.time(2).expect("five clock groups"));
            let mut events = std::mem::take(&mut input.events);
            if walking {
                events.extend(walk.steer(player, dt));
            }
            let (body_settings, current) = body_settings(difficulty.as_ref());
            player.body_settings = body_settings;
            // Incoming hits must use the current preset even at full health;
            // conditioning these factors on existing injury misses the first
            // hit after a difficulty change.
            player.incoming_damage_factor = difficulty
                .as_ref()
                .map_or(1.0, |manager| manager.incoming_damage_factor(current));
            player.incoming_damage_back_factor = difficulty.as_ref().map_or(1.0, |manager| {
                manager.incoming_damage_factor_for_hit(current, 1.0)
            });
            player.health_regen_factor = difficulty
                .as_ref()
                .map_or(1.0, |manager| manager.health_regen_factor(current));
            player.health_heal_factor = difficulty
                .as_ref()
                .map_or(1.0, |manager| manager.health_heal_factor(current));
            player.mana_replenishes = difficulty
                .as_ref()
                .is_none_or(|manager| manager.mana_replenishes(current));
            let now = clock.player_time().unwrap_or(0.0);
            if let Some(mut inventory) = inventory {
                if let Some(mut actions) = actions.as_deref_mut() {
                    super::player_actions::dispatch_shortcuts(
                        player,
                        &events,
                        &mut inventory,
                        &mut actions,
                        frame_delta,
                    );
                    super::player_actions::dispatch_potions(
                        player,
                        &events,
                        &mut inventory,
                        &mut actions,
                        difficulty.as_ref(),
                        current,
                        logic.as_deref(),
                        &mut sound_events,
                    );
                }
                super::player_actions::player_frame(
                    player,
                    &world,
                    &events,
                    &look_settings(),
                    dt,
                    frame_delta,
                    now,
                    base,
                    &mut inventory,
                    game_clock.frame_marker(),
                );
                if let Some(actions) = actions.as_deref_mut() {
                    super::player_actions::dispatch_automatic_potion(player, &mut inventory, actions,
                        difficulty.as_ref(), current, logic.as_deref(), &mut sound_events);
                }
            } else {
                player.frame(
                    &world,
                    &events,
                    &look_settings(),
                    dt,
                    frame_delta,
                    now,
                    base,
                );
            }
            scene.update_player_contact_damage(player, &clock)?;
            //Same accepted player tick, before camera/equipment publication.
            //Borrow the actual FX owner, never a copied/default random state.
            if player.combat_fx.is_some() {
                let simulation=simulation.as_mut().ok_or("Player screen environment has no shared FX random owner")?;
                simulation.with_effect_random(|seed|player.advance_screen_environment(dt,seed))?;
            }
        }
    }
    if let Some(error) = world.take_error() {
        return Err(format!("Player canonical collision query failed: {error}").into());
    }
    for event in player.machine.take_sound_events() {
        sound_events.write(super::audio::SoundEvent(
            crate::gameplay::sound::Request::Post {
                event,
                emitter: crate::gameplay::sound::Emitter::PlayerBody,
            },
        ));
    }
    for request in player.body.midnight.take_sound_requests() {
        sound_events.write(super::audio::SoundEvent(request));
    }
    let lower_ready=actions.as_deref().map_or([false;3],|actions|actions.animation_audio.ready(player.lower_animation_sound_revision()));
    player.publish_lower_animation_sounds(lower_ready);
    for request in player.body.take_sound_requests() {
        sound_events.write(super::audio::SoundEvent(request));
    }
    let contacts_enabled = player
        .managed_entity()
        .map(|owner| scene.contact_effect_enabled(owner))
        .transpose()?
        .unwrap_or(false);
    let ground_hit = player
        .physics
        .ground_material_hit
        .as_ref()
        .filter(|_| contacts_enabled);
    let materials = &query_world.storage.materials;
    let ground = match ground_hit.and_then(|hit| hit.material_id) {
        Some(id) => Some(materials.definition_for_id(id)?),
        None => ground_hit
            .and_then(|hit| world.material(hit))
            .map(|name| materials.contact_definition_named(name))
            .transpose()?,
    };
    contact_sources.observe_ground(ground, &player.body.contact_materials);
    while let Some(contact) = player.body.next_contact_request() {
        let owner = player
            .managed_entity()
            .ok_or("material contact source actor is not published")?;
        let source = player
            .body
            .contact_materials
            .iter()
            .find(|definition| definition.name.eq_ignore_ascii_case(&contact.source))
            .ok_or("player contact declaration was not acquired with its source state")?
            .clone();
        //The accepted packet retains the actual ground declaration from this
        //query/material owner, independently of later camera/player movement.
        let target = if let Some(id) = contact.target_material_id {
            query_world.storage.materials.definition_for_id(id)?.clone()
        } else {
            query_world
                .storage
                .materials
                .contact_definition_named(&contact.target)?
                .clone()
        };
        let contact = player
            .body
            .accept_contact_request()
            .ok_or("accepted contact packet disappeared")?;
        contact_sounds.write(super::audio::ContactSound {
            contact,
            owner,
            source,
            target,
        });
    }
    let view = player.view();
    let Ok((mut transform, mut projection)) = cameras.single_mut() else {
        return Ok(());
    };
    let origin = to_view(view.origin);
    *transform = Transform::from_translation(origin)
        .looking_to(to_view(view.axis.x_axis), to_view(view.axis.z_axis));
    if let Projection::Custom(custom) = &*projection {
        if let Some(game) = custom.get::<GameProjection>() {
            if (game.reference_horizontal_degrees - player.camera.fov).abs() > 1e-4 {
                let (near, far) = (game.near, game.far);
                *projection = Projection::custom(GameProjection::new(player.camera.fov, near, far));
            }
        }
    }
    Ok(())
}

/// Send the dead state's authored screen FX to the shared level FX owner.
/// Keep the request until that owner exists; level teardown owns retirement.
pub(super) fn publish_drowning_fx(
    mut state: ResMut<PlayerState>,
    effects: Option<ResMut<super::usable_effects::EffectRequests>>,
) {
    let Some(mut effects) = effects else { return };
    if !state.player.as_ref().is_some_and(|player| player.drowning_fx_requested()) { return; }
    if let Some(path) = state.player.as_mut().and_then(|player| player.take_drowning_fx_request()) {
        effects.start_player("drowning", &path);
    }
}

/// `DH2_NAV_PROBE` / `DH2_NAV_POINT`: drive the player headlessly at the
/// game's 1/120 s step and print its motion (settle; with `full`, also run,
/// sneak, sprint and jump on bound actions).
pub(super) fn probe_player(catalog: &Catalog, world: &CollisionWorld, feet: Vec3, yaw: f32, full: bool) -> Result<(), String> {
    use crate::gameplay::player::controller::{ACTION_CROUCH, ACTION_JUMP, ACTION_MOVE_FORWARD, ACTION_SPRINT};
    let setup = load_player_setup(catalog, super::pause_menu::debug_character())?;
    let mut player = Player::new(setup, feet, yaw, base_fov())?;
    let world = GameCollision(world);
    let settings = look_settings();
    let dt = 1.0 / 120.0;
    let probe_time = std::cell::Cell::new(0.0f64);
    let key = |action: i32, down: bool| ActionEvent { action, key: 0, value: [0.0; 2], flags: down as u32 };
    let run = |player: &mut Player, frames: usize, events: Vec<ActionEvent>| {
        let mut peak = player.feet().z;
        for frame in 0..frames {
            let events = if frame == 0 { events.clone() } else { Vec::new() };
            probe_time.set(probe_time.get() + f64::from(dt));
            player.frame(&world, &events, &settings, dt, dt, probe_time.get(), 80.0);
            peak = peak.max(player.feet().z);
        }
        peak
    };
    let report = |label: &str, player: &Player, from: Vec3, seconds: f32| {
        let feet = player.feet();
        let horizontal = (feet - from).truncate().length();
        println!(
            "NAV PROBE {label}: feet={feet:?} moved={:.3}m ({:.3} m/s) velocity={:?} support={:?} states={:?} eye={:?}",
            horizontal,
            horizontal / seconds,
            player.physics.velocity,
            player.physics.ground.state,
            player.machine.active_states(),
            player.camera.pitch,
        );
    };
    run(&mut player, 360, Vec::new());
    let settled = player.feet();
    report("settle 3s", &player, feet, 3.0);
    println!("NAV PROBE spawn drop {:.3}m, eye {:?}", feet.z - settled.z, player.view().origin);
    let arm_report = |player: &mut Player, label: &str| {
        let eye = player.view().origin;
        let axis = player.axis();
        for (side, arm) in player.arms().iter().enumerate() {
            let at = |j: usize| {
                let m = arm.joints[j];
                let d = Vec3::new(m[0][3], m[1][3], m[2][3]) - eye;
                (d.dot(axis.x_axis), d.dot(axis.y_axis), d.dot(axis.z_axis))
            };
            let front = (0..arm.joints.len()).max_by(|a, b| at(*a).0.total_cmp(&at(*b).0)).unwrap();
            println!("NAV PROBE arm {label} {side} {} joints={} root={:?} j1={:?} last={:?} front j{front}={:?}", arm.model, arm.joints.len(), at(0), at(1), at(arm.joints.len() - 1), at(front));
        }
    };
    arm_report(&mut player, "idle");
    if !full {
        // DH2_NAV_YAW + DH2_NAV_JUMP (frame): hold forward, press jump at
        // that frame and trace states, the mantle sensor and the proxy.
        if let (Some(degrees), Some(jump_frames)) = (
            std::env::var("DH2_NAV_YAW").ok().and_then(|v| v.parse::<f32>().ok()),
            std::env::var("DH2_NAV_JUMP").ok(),
        ) {
          let start = player.feet();
          for jump_frame in jump_frames.split(',').filter_map(|v| v.parse::<usize>().ok()) {
            let setup = load_player_setup(catalog, super::pause_menu::debug_character())?;
            player = Player::new(setup, start, degrees.to_radians(), base_fov())?;
            println!("NAV PROBE jumpto attempt jump at {jump_frame}");
            for frame in 0..360 {
                // After the jump, press jump again (every other frame) while
                // the mantle sensor offers a destination.
                let again = frame > jump_frame + 1 && player.mantle_sensor.can_mantle() && !player.machine.active_states().iter().any(|s| s.0 == 8);
                let events = match frame {
                    0 => vec![key(ACTION_MOVE_FORWARD, true)],
                    f if f == jump_frame => vec![key(ACTION_JUMP, true)],
                    f if f == jump_frame + 1 => vec![key(ACTION_JUMP, false)],
                    f if again && f % 2 == 0 => vec![key(ACTION_JUMP, true)],
                    f if f % 2 == 1 && f > jump_frame + 1 => vec![key(ACTION_JUMP, false)],
                    _ => Vec::new(),
                };
                probe_time.set(probe_time.get() + f64::from(dt));
                player.frame(&world, &events, &settings, dt, dt, probe_time.get(), 80.0);
                if frame % 5 == 0 || player.machine.active_states().iter().any(|s| s.0 == 8) && frame % 2 == 0 {
                    let eye = player.view().origin.z;
                    let m = &player.mantle_sensor;
                    println!(
                        "NAV PROBE jumpto {frame}: states={:?} feet={:?} eye={:.3} vel={:?} support={:?} can_mantle={} dest={:?} collisions={:?} ceil={:.3} penetrating={} posture={}",
                        player.machine.active_states(),
                        player.feet(),
                        eye,
                        player.physics.velocity,
                        player.physics.ground.state,
                        m.can_mantle(),
                        m.destination,
                        m.collisions,
                        player.physics.ceil_distance,
                        player.physics.penetrating,
                        player.physics.posture,
                    );
                }
            }
          }
            return Ok(());
        }
        // DH2_NAV_YAW (degrees): hold forward and trace the proxy.
        if let Some(degrees) = std::env::var("DH2_NAV_YAW").ok().and_then(|v| v.parse::<f32>().ok()) {
            player.teleport(player.feet(), degrees.to_radians());
            run(&mut player, 1, vec![key(ACTION_MOVE_FORWARD, true)]);
            for step in 0..12 {
                run(&mut player, 10, Vec::new());
                println!(
                    "NAV PROBE push +{}: feet={:?} velocity={:?} support={:?} states={:?} penetrating={} ground={:.3}",
                    (step + 1) * 10,
                    player.feet(),
                    player.physics.velocity,
                    player.physics.ground.state,
                    player.machine.active_states(),
                    player.physics.penetrating,
                    player.physics.ground_distance,
                );
                for (position, normal, distance, key) in player.physics.proxy.contacts() {
                    println!("    contact tri {key} at {position:?} n={normal:?} d={distance:.4}");
                }
            }
            let feet = player.feet();
            for (key, triangle, owner) in world.0.triangles_in(to_view(feet) - Vec3::splat(0.7), to_view(feet) + Vec3::splat(0.7), QueryFilter::ALL) {
                println!("    nearby tri {key} owner {owner}: {:?}", triangle.map(to_game));
            }
        }
        return Ok(());
    }
    // Lean right (toggle mode by default): hold, release, then walk away.
    {
        use crate::gameplay::player::controller::ACTION_LEAN_RIGHT;
        let lean_step = |player: &mut Player, label: &str, frames: usize, events: Vec<ActionEvent>| {
            for frame in 0..frames {
                let events = if frame == 0 { events.clone() } else { Vec::new() };
                probe_time.set(probe_time.get() + f64::from(dt));
                player.frame(&world, &events, &settings, dt, dt, probe_time.get(), 80.0);
                player.view();
            }
            let axis = player.axis();
            let eye = player.view().origin - player.feet();
            let lean = player.body.lean;
            println!(
                "NAV PROBE lean {label}: states={:?} left={:.3} up={:.3} blend={:.3} limits=({:.3},{:.3}) offset={:?} eye fwd={:.4} right={:.4} up={:.4}",
                player.machine.active_states(),
                lean.left,
                lean.up,
                lean.blend,
                player.lean_sensor.left_limit,
                player.lean_sensor.right_limit,
                player.physics.lean_offset,
                eye.dot(axis.x_axis),
                -eye.dot(axis.y_axis),
                eye.dot(axis.z_axis),
            );
        };
        lean_step(&mut player, "neutral", 1, Vec::new());
        lean_step(&mut player, "E held 0.1s", 12, vec![key(ACTION_LEAN_RIGHT, true)]);
        lean_step(&mut player, "E held 0.3s", 24, Vec::new());
        lean_step(&mut player, "E released +0.25s", 30, vec![key(ACTION_LEAN_RIGHT, false)]);
        // Turn 70° while holding E, release, turn back, then press E again.
        lean_step(&mut player, "E held again", 1, vec![key(ACTION_LEAN_RIGHT, true)]);
        for _ in 0..30 {
            player.physics.add_yaw(70f32.to_radians() / 30.0);
            probe_time.set(probe_time.get() + f64::from(dt));
            player.frame(&world, &[], &settings, dt, dt, probe_time.get(), 80.0);
            player.view();
        }
        lean_step(&mut player, "turning 70°", 0, Vec::new());
        lean_step(&mut player, "E released after turn", 1, vec![key(ACTION_LEAN_RIGHT, false)]);
        for _ in 0..30 {
            player.physics.add_yaw(-70f32.to_radians() / 30.0);
            probe_time.set(probe_time.get() + f64::from(dt));
            player.frame(&world, &[], &settings, dt, dt, probe_time.get(), 80.0);
            player.view();
        }
        lean_step(&mut player, "turning back 70°", 0, Vec::new());
        lean_step(&mut player, "E pressed after turn +0.3s", 36, vec![key(ACTION_LEAN_RIGHT, true)]);
        lean_step(&mut player, "E released", 1, vec![key(ACTION_LEAN_RIGHT, false)]);
        lean_step(&mut player, "walk +0.5s", 60, vec![key(ACTION_MOVE_FORWARD, true)]);
        lean_step(&mut player, "stop +0.5s", 60, vec![key(ACTION_MOVE_FORWARD, false)]);
    }
    run(&mut player, 60, vec![key(ACTION_MOVE_FORWARD, true)]);
    let from = player.feet();
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for _ in 0..120 {
        run(&mut player, 1, Vec::new());
        let eye = player.view().origin.z - player.feet().z;
        low = low.min(eye);
        high = high.max(eye);
    }
    report("run 1s after 0.5s", &player, from, 1.0);
    arm_report(&mut player, "run");
    println!("NAV PROBE run eye height {low:.4}..{high:.4} m (body speed {:.3})", player.body.speed);
    run(&mut player, 1, vec![key(ACTION_CROUCH, true)]);
    run(&mut player, 1, vec![key(ACTION_CROUCH, false)]);
    run(&mut player, 60, Vec::new());
    let from = player.feet();
    run(&mut player, 120, Vec::new());
    report("sneak 1s", &player, from, 1.0);
    run(&mut player, 1, vec![key(ACTION_CROUCH, true)]);
    run(&mut player, 1, vec![key(ACTION_CROUCH, false)]);
    run(&mut player, 60, Vec::new());
    // Face the longest clear run (rays at 0.5 m and 1.7 m) for the sprint and slide.
    let feet = player.feet();
    let clear = |yaw: f32| {
        let direction = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
        [0.5f32, 1.7]
            .iter()
            .map(|h| world.cast_ray(QueryFilter::ALL, feet + Vec3::Z * *h, direction, 40.0).map_or(40.0, |hit| hit.distance))
            .fold(40.0f32, f32::min)
    };
    let yaw = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.0).max_by(|a, b| clear(*a).total_cmp(&clear(*b))).unwrap();
    println!("NAV PROBE sprint direction yaw={yaw:.3} clear={:.2}m", clear(yaw));
    player.teleport(feet, yaw);
    run(&mut player, 60, Vec::new());
    for frame in 0..8 {
        let events = match frame {
            0 => vec![key(ACTION_SPRINT, true)],
            1 => vec![key(ACTION_SPRINT, false)],
            _ => Vec::new(),
        };
        run(&mut player, 1, events);
        println!("NAV PROBE sprint frame {frame}: states={:?} speed={:.3}", player.machine.active_states(), player.physics.velocity.truncate().length());
    }
    for step in 0..5 {
        run(&mut player, 10, Vec::new());
        println!(
            "NAV PROBE sprint +{}: feet={:?} velocity={:?} support={:?} contacts={} gravity={:?} states={:?}",
            (step + 1) * 10,
            player.feet(),
            player.physics.velocity,
            player.physics.ground.state,
            player.physics.proxy.contact_count(),
            player.physics.gravity_velocity,
            player.machine.active_states(),
        );
    }
    run(&mut player, 1, vec![key(ACTION_CROUCH, true)]);
    run(&mut player, 1, vec![key(ACTION_CROUCH, false)]);
    for step in 0..24 {
        run(&mut player, 15, Vec::new());
        println!(
            "NAV PROBE slide t={:.3}s: states={:?} speed={:.3} posture={} feet={:?}",
            (step + 1) as f32 * 15.0 / 120.0,
            player.machine.active_states(),
            player.physics.velocity.truncate().length(),
            player.physics.posture,
            player.feet(),
        );
    }
    let from = player.feet();
    run(&mut player, 120, Vec::new());
    report("after slide 1s", &player, from, 1.0);
    run(&mut player, 1, vec![key(ACTION_MOVE_FORWARD, false)]);
    run(&mut player, 240, Vec::new());
    let ground = player.feet().z;
    let standing = player.view().origin.z - player.feet().z;
    run(&mut player, 1, vec![key(ACTION_JUMP, true)]);
    run(&mut player, 1, vec![key(ACTION_JUMP, false)]);
    // The jump/land camera additive: eye above the feet every 0.05 s.
    let mut peak = player.feet().z;
    let mut trace = Vec::new();
    for frame in 0..240 {
        run(&mut player, 1, Vec::new());
        peak = peak.max(player.feet().z);
        if frame % 6 == 5 {
            let eye = player.view().origin.z - player.feet().z - standing;
            trace.push(format!("{:.2}s {:?} {:?} {:+.4}", (frame + 1) as f32 / 120.0, player.machine.active_states(), player.body.additives.playing(), eye));
        }
    }
    println!("NAV PROBE jump eye offset from standing {standing:.4}: {}", trace.join(", "));
    println!("NAV PROBE jump: peak +{:.3}m above {ground:.3}, then feet={:?} states={:?}", peak - ground, player.feet(), player.machine.active_states());
    Ok(())
}

/// `DH2_ANIM_PROBE`: catfall, mantle, stair sliding and vault on synthetic
/// collision, with arm joint reach and visibility traced headlessly.
pub(super) fn probe_animation(catalog: &Catalog) -> Result<(), String> {
    use crate::gameplay::player::controller::{ACTION_JUMP, ACTION_MOVE_FORWARD, ACTION_SPRINT};
    let quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [[to_view(a), to_view(b), to_view(c)], [to_view(a), to_view(c), to_view(d)]];
    let block = |min: Vec3, max: Vec3| {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let (a, b) = (min, max);
        let mut t = Vec::new();
        t.extend(quad(p(a.x, a.y, b.z), p(b.x, a.y, b.z), p(b.x, b.y, b.z), p(a.x, b.y, b.z)));
        t.extend(quad(p(a.x, a.y, a.z), p(a.x, a.y, b.z), p(a.x, b.y, b.z), p(a.x, b.y, a.z)));
        t.extend(quad(p(b.x, a.y, a.z), p(b.x, b.y, a.z), p(b.x, b.y, b.z), p(b.x, a.y, b.z)));
        t.extend(quad(p(a.x, a.y, a.z), p(b.x, a.y, a.z), p(b.x, a.y, b.z), p(a.x, a.y, b.z)));
        t.extend(quad(p(a.x, b.y, a.z), p(a.x, b.y, b.z), p(b.x, b.y, b.z), p(b.x, b.y, a.z)));
        t
    };
    let floor = quad(Vec3::new(-60.0, -60.0, 0.0), Vec3::new(60.0, -60.0, 0.0), Vec3::new(60.0, 60.0, 0.0), Vec3::new(-60.0, 60.0, 0.0)).to_vec();
    let settings = look_settings();
    let dt = 1.0 / 120.0;
    let key = |action: i32, down: bool| ActionEvent { action, key: 0, value: [0.0; 2], flags: down as u32 };
    let trace = |player: &mut Player, line: &str, t: f32| {
        let eye = player.view().origin;
        let axis = player.physics.axis();
        let reach: Vec<_> = player.arms().iter().map(|arm| {
            arm.joints.iter().map(|joint| (Vec3::new(joint[0][3], joint[1][3], joint[2][3]) - eye).dot(axis.x_axis)).fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), x| (min.min(x), max.max(x)))
        }).collect();
        println!(
            "ANIM PROBE {line} t={t:.3}: states={:?} feet={:?} eye-feet={:.3} mode={}/{} pitch={:.3} yaw={:.3} scene={:?} arms={}{} hand={:?} reach={:?} catfall_hits={:?} shown={:?} legs={}/{} normal={:?}",
            player.machine.active_states(),
            player.feet(),
            eye.z - player.feet().z,
            player.camera.current_mode,
            player.camera.target_mode,
            player.camera.pitch,
            player.physics.yaw,
            player.body.midnight.playing(),
            player.body.midnight.drives(1) as u8,
            player.body.midnight.drives(2) as u8,
            player.arms().get(1).and_then(|a| a.joints.last()).map(|m| {
                let d = Vec3::new(m[0][3], m[1][3], m[2][3]) - eye;
                let axis = player.physics.axis();
                (d.dot(axis.x_axis), d.dot(axis.y_axis), d.dot(axis.z_axis))
            }),
            reach,
            (player.catfall_sensor.enabled, player.catfall_sensor.left_hit, player.catfall_sensor.right_hit),
            player.body.arms_shown,
            player.body.legs_visible,
            player.body.desired_legs,
            player.physics.ground_ray_normal_average,
        );
    };
    let scenario = |label: &str, box_triangles: Vec<[Vec3; 3]>, start: Vec3, seconds: f32, input: &dyn Fn(usize, &Player) -> Vec<ActionEvent>| -> Result<(), String> {
        let mut triangles = floor.clone();
        triangles.extend(box_triangles);
        let world = CollisionWorld::new(triangles);
        let collision = GameCollision(&world);
        let setup = load_player_setup(catalog, super::pause_menu::debug_character())?;
        let mut player = Player::new(setup, start, 0.0, base_fov())?;
        for frame in 0..(seconds / dt) as usize {
            let events = input(frame, &player);
            player.frame(&collision, &events, &settings, dt, dt, (frame + 1) as f64 * f64::from(dt), 80.0);
            player.view();
            if frame % 6 == 5 {
                trace(&mut player, label, (frame + 1) as f32 * dt);
            }
        }
        Ok(())
    };
    // Walk off a pillar.
    let walk = |frame: usize, _: &Player| if frame == 30 { vec![key(ACTION_MOVE_FORWARD, true)] } else { Vec::new() };
    scenario("catfall 7m", block(Vec3::new(-2.0, -2.0, 0.0), Vec3::new(0.6, 2.0, 7.0)), Vec3::new(0.0, 0.0, 7.0), 3.0, &walk)?;
    scenario("catfall 12m", block(Vec3::new(-2.0, -2.0, 0.0), Vec3::new(0.6, 2.0, 12.0)), Vec3::new(0.0, 0.0, 12.0), 3.5, &walk)?;
    let climb = |frame: usize, _: &Player| match frame {
        60 => vec![key(ACTION_MOVE_FORWARD, true), key(ACTION_JUMP, true)],
        _ => Vec::new(),
    };
    scenario("mantle high", block(Vec3::new(1.2, -5.0, 0.0), Vec3::new(6.0, 5.0, 1.7)), Vec3::new(0.0, 0.0, 0.0), 2.5, &climb)?;
    scenario("mantle mid", block(Vec3::new(1.2, -5.0, 0.0), Vec3::new(6.0, 5.0, 1.0)), Vec3::new(0.0, 0.0, 0.0), 2.5, &climb)?;
    let mut stairs = Vec::new();
    for step in 0..10 {
        let x = 8.0 + step as f32 * 0.5;
        stairs.extend(block(Vec3::new(x, -2.0, 0.0), Vec3::new(x + 0.5, 2.0, (step + 1) as f32 * 0.18)));
    }
    let slide = |frame: usize, _: &Player| match frame {
        30 => vec![key(ACTION_MOVE_FORWARD, true)],
        90 => vec![key(ACTION_SPRINT, true)],
        91 => vec![key(ACTION_SPRINT, false)],
        120 => vec![key(crate::gameplay::player::controller::ACTION_CROUCH, true)],
        121 => vec![key(crate::gameplay::player::controller::ACTION_CROUCH, false)],
        _ => Vec::new(),
    };
    scenario("slide stairs", stairs, Vec3::new(0.0, 0.0, 0.0), 4.0, &slide)?;
    let vault = |frame: usize, player: &Player| {
        let mut events = Vec::new();
        match frame {
            30 => events.push(key(ACTION_MOVE_FORWARD, true)),
            90 => events.push(key(ACTION_SPRINT, true)),
            91 => events.push(key(ACTION_SPRINT, false)),
            _ => {}
        }
        if player.vault_sensor.can_vault && frame % 2 == 0 {
            events.push(key(ACTION_JUMP, true));
        } else if frame % 2 == 1 {
            events.push(key(ACTION_JUMP, false));
        }
        events
    };
    scenario("vault", block(Vec3::new(10.0, -5.0, 0.0), Vec3::new(10.4, 5.0, 0.9)), Vec3::new(0.0, 0.0, 0.0), 4.0, &vault)?;
    Ok(())
}
