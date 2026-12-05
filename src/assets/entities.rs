//! Parser for textual `.entities` files. Unknown fields remain in the tree.
pub mod blueprint;
mod light_sources;
use hashbrown::{HashMap, HashSet};

use crate::render_light::ScatteringParameters;
pub(crate) mod carrying;
pub mod character_selection;
pub(crate) mod components;
mod processed_decl;
pub mod spawn;
pub(crate) use components::overlay_owned;
pub use components::scheduling_bindings as component_scheduling;
pub mod audio;
pub mod contacts;
pub mod effects;
pub mod event_graph;
pub mod machinery;
pub mod midnight;
pub mod physics_material;
pub mod player;
mod pose;
pub mod scene_motion;
pub mod triggers;
pub mod usable;
pub mod water;
pub mod wind;
pub use pose::spawn_frame;
pub mod physics;

/// FUN_140135f70 uses SIGNED byte comparisons for unquoted whitespace
/// (140135ff0/140136028: CMP byte,0x20; JG/JLE). Treating a raw 0xa0 as
/// invalid UTF-8 instead changes an installed MAIN name into `arkDefault�`.
/// Preserve quoted content and comment boundaries before decoding the text.
pub fn declaration_text(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    if !bytes.iter().copied().any(normalized_whitespace) {
        return String::from_utf8_lossy(bytes);
    }
    let mut bytes = bytes.to_vec();
    normalize_declaration_text(&mut bytes);
    std::borrow::Cow::Owned(decode_utf8_lossy(bytes))
}

pub(crate) fn owned_declaration_text(mut bytes: Vec<u8>) -> String {
    if bytes.iter().copied().any(normalized_whitespace) {
        normalize_declaration_text(&mut bytes);
    }
    decode_utf8_lossy(bytes)
}

pub(crate) fn decode_utf8_lossy(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn normalized_whitespace(byte: u8) -> bool {
    byte >= 0x80 || (byte <= 32 && !byte.is_ascii_whitespace())
}

fn normalize_declaration_text(bytes: &mut Vec<u8>) {
    #[derive(Clone, Copy)]
    enum State {
        Plain,
        Quoted(u8),
        LineComment,
        BlockComment,
    }
    let mut state = State::Plain;
    let mut escaped = false;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        match state {
            State::Quoted(quote) => {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == quote {
                    state = State::Plain;
                }
            }
            State::LineComment => {
                if byte == b'\n' {
                    state = State::Plain;
                }
            }
            State::BlockComment => {
                if byte == b'*' && bytes.get(at + 1) == Some(&b'/') {
                    state = State::Plain;
                    at += 1;
                }
            }
            State::Plain => {
                if byte == 0 {
                    bytes.truncate(at);
                    break;
                }
                if normalized_whitespace(byte) {
                    bytes[at] = b' ';
                } else if byte == b'"' || byte == b'\'' {
                    state = State::Quoted(byte);
                } else if byte == b'/' {
                    match bytes.get(at + 1) {
                        Some(b'/') => {
                            state = State::LineComment;
                            at += 1;
                        }
                        Some(b'*') => {
                            state = State::BlockComment;
                            at += 1;
                        }
                        _ => {}
                    }
                }
            }
        }
        at += 1;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Atom(&'a str),
    Open,
    Close,
    Equals,
    Semicolon,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Atom(String),
    Scope(Vec<(String, Value)>),
}

#[derive(Debug)]
pub struct Definition {
    pub kind: String,
    pub class: String,
    pub id: String,
    pub fields: Vec<(String, Value)>,
}

#[derive(Debug)]
pub struct Document {
    pub version: u32,
    pub definitions: Vec<Definition>,
}

/// Optional map-entry metadata, indexed into `Document::definitions`.
/// Entries without authored layers or groups occupy no storage here.
#[derive(Debug, Default)]
pub struct MapMetadata {
    pub entries: Vec<MapEntryMetadata>,
}

#[derive(Debug)]
pub struct MapEntryMetadata {
    pub definition_index: usize,
    pub layers: Vec<String>,
    pub groups: Vec<String>,
}

/// Authored visuals shadow preset. `cull_distance` is `m_shadowCullDistance`,
/// loaded into `r_shadowCullDistance` by FUN_14050ff40 (registered default
/// 25.0f by FUN_141372f00); it is distinct from the per-entry receiver distance
/// until a producer for `plVar20[1]+0xafc` is proven. Missing partial-update
/// overrides stay unresolved; never substitute them for inherited settings.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowQualitySettings {
    pub cull_distance: f32,
    pub parallel_partial_dynamic_update: Option<bool>,
    pub local_partial_dynamic_threshold: f32,
    pub local_partial_squared_distance: f32,
    pub parallel_resolution_divider: u32,
    pub local_low_resolution_divider: bool,
    pub depth_32_bits: bool,
    pub parallel_slice_count: u32,
    pub cascade_fars: [f32; 4],
}

/// Seven native `arkDeclMenuSectionOptionVisuals` LOD rows initialized by
/// FUN_140509ae0; the runtime row-ID mapping remains unknown.
pub const DEFAULT_LOD_DISTANCE_ROWS: [[f32; 4]; 7] = [[3.0, 6.0, 12.0, 20.0]; 7];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentBinding {
    pub entity_id: String,
    pub declaration_id: String,
    pub class: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RigidBodySettings {
    pub entity_id: String,
    pub declaration_id: String,
    pub shape_type: Option<String>,
    pub physics_behavior: Option<String>,
    pub extra_hd_material: Option<String>,
    pub collision_layer: Option<String>,
    pub material: Option<String>,
    pub mass_override: Option<f32>,
    /// FUN_140808ea0 uses any positive mass override; otherwise shape volume times material density.
    pub descriptor_mass_override: Option<f32>,
    pub density_override: Option<f32>,
    pub start_asleep: Option<bool>,
    pub angular_damping: Option<f32>,
    /// `m_windSpeedFactor` (decl +0x6c, zero in 806eb0): positive values
    /// register the body with the wind manager (809d80 -> 64ecd0).
    pub wind_speed_factor: Option<f32>,
    pub damage: Option<String>,
    pub velocity_damage_threshold: Option<f32>,
    pub velocity_damage_threshold_when_dropped: Option<f32>,
    pub contact_impulse_max_damage: Option<f32>,
    pub min_contact_impulse_for_damage: Option<f32>,
    pub max_contact_impulse_for_damage: Option<f32>,
    pub lock_rotation: [bool; 3],
    /// m_collisionSettings (decl +0x7c, FUN_140088f70 default); `None` when
    /// malformed.
    pub collision: Option<crate::gameplay::collision_settings::CollisionSettings>,
    /// m_canTouchTrigger (decl +0xc4 bit 0, clear in 806eb0).
    pub can_touch_trigger: bool,
}

impl RigidBodySettings {
    /// The body's filter word as arkCpntRigidBody builds it (FUN_14080a720):
    /// the layer's word, the block flags, then the TRIGGER bit for bodies
    /// that touch triggers or feel wind. `None` for an unknown layer name or
    /// malformed block flags.
    pub fn collision_filter(&self) -> Option<u32> {
        use crate::gameplay::collision_filter as filter;
        let layer = match self.collision_layer.as_deref() {
            Some(name) => filter::layer_index(name)?,
            None => filter::layer::RIGID_BODY,
        };
        let word = crate::gameplay::shape_tags::material_filter(
            filter::filter_info(layer),
            self.collision?.flags,
        );
        let trigger = 1 << (filter::layer::TRIGGER + 5);
        Some(
            if self.can_touch_trigger || self.wind_speed_factor.unwrap_or(0.0) > 0.0 {
                word | trigger
            } else {
                word & !trigger
            },
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintLink {
    pub entity_id: String,
    pub entity_a_id: Option<String>,
    pub entity_b_id: Option<String>,
    pub declaration_id: String,
    pub joint_a_id: Option<String>,
    pub joint_b_id: Option<String>,
    pub disable_collision: Option<bool>,
    pub linear_type: Option<String>,
    pub linear_axis: Option<String>,
    pub linear_min_length: Option<f32>,
    pub linear_max_length: Option<f32>,
    pub angular_type: Option<String>,
    pub angular_axis: Option<String>,
    pub cone_angle_degrees: Option<f32>,
    pub angular_min_degrees: Option<f32>,
    pub angular_max_degrees: Option<f32>,
    pub angular_friction: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
pub struct PlayerStart {
    pub position: [f32; 3],
    pub forward_xy: [f32; 2],
}

#[derive(Debug, Clone)]
pub struct PlacedModel {
    pub id: String,
    pub resource_path: String,
    pub position: [f32; 3],
    pub scale: [f32; 3],
    pub rotation: [[f32; 3]; 3],
    pub custom_materials: Vec<Option<String>>,
    /// Explicit renderModelInfo.maxVisibleRange (floatDist, meters).
    /// Missing/inherited values remain unresolved, not assigned a guessed range.
    pub max_visible_range: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pickup {
    pub entity_id: String,
    pub position: [f32; 3],
    pub item_path: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightType {
    Point,
    HalfPoint,
    Spot,
    Area,
    Parallel,
}

/// FUN_141a33520; FUN_14087f310 defaults to static position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightCulling {
    StaticPosition,
    DynamicPosition,
}

/// FUN_1401431a0: case-sensitive, zero-terminated byte hash, wrapping at 32 bits.
pub fn declaration_name_hash(name: &[u8]) -> u32 {
    name.iter()
        .copied()
        .take_while(|&byte| byte != 0)
        .fold(0u32, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(u32::from(byte))
        })
}

#[derive(Debug, Clone)]
pub struct PlacedLight {
    pub id: String,
    /// Hash of the parsed name; original spawn-name binding remains unverified.
    pub definition_name_hash: u32,
    pub culling: LightCulling,
    pub kind: LightType,
    pub position: [f32; 3],
    pub rotation: [[f32; 3]; 3],
    pub orientation_authored: bool,
    pub color: [f32; 3],
    pub indirect_lighting_boost: Option<[f32; 3]>,
    pub back_reflection: Option<f32>,
    /// Engine light decay blend: 1 is quadratic and 0 is no distance decay.
    pub decay: f32,
    /// Artist specular contribution; idLight::m_specularAttn.
    pub specular_attenuation: f32,
    pub distance_cutoff: f32,
    pub distance_falloff: f32,
    pub max_visible_range: f32,
    pub angular_cutoff: f32,
    pub angular_falloff: f32,
    pub area_size: [f32; 2],
    pub area_texture: Option<String>,
    pub area_diffusion: f32,
    pub area_projection_direction: [f32; 2],
    pub area_shadow_source_offset: [f32; 2],
    pub area_shadow_blur: f32,
    pub area_shadow_hardening: f32,
    pub area_shadow_range: f32,
    pub area_energy_conservative: bool,
    pub no_shadows: bool,
    pub cast_volumetric_shadows: bool,
    pub dont_alter_volumetric_dynamic_shadow: bool,
    pub scatter_only: bool,
    pub scattering: ScatteringParameters,
    /// Retained authored field; its renderer/particle linkage is not yet known.
    pub scatter_only_with_particle: bool,
    pub shadow_near_plane: Option<f32>,
    pub spot_shadow_quality: Option<String>,
    pub visible: bool,
    pub preset: Option<String>,
    pub reflector_preset: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvironmentLighting {
    pub ambient_high: Option<[f32; 3]>,
    pub ambient_low: Option<[f32; 3]>,
    pub ambient_high_scalar: Option<f32>,
    pub ambient_low_scalar: Option<f32>,
    pub indirect_ambient: Option<[f32; 3]>,
    pub bounce_static: Option<[f32; 3]>,
    pub bounce_sun: Option<[f32; 3]>,
    pub bounce_sky_horizon: Option<[f32; 3]>,
    pub bounce_sky_zenith: Option<[f32; 3]>,
    pub bounce_dynamic: Option<[f32; 3]>,
    pub parallel_light_extend: Option<f32>,
    pub sun_color: Option<[f32; 3]>,
    pub sun_theta_degrees: Option<f32>,
    pub sun_phi_degrees: Option<f32>,
    pub auto_exposure_ev: Option<f32>,
    pub auto_exposure_min_luminance: Option<f32>,
    pub auto_exposure_max_luminance: Option<f32>,
    pub auto_exposure_adapt_speed_up: Option<f32>,
    pub auto_exposure_adapt_speed_down: Option<f32>,
}

/// Raw render-parameter entries retained in one authored environment layer.
/// Keys and values stay as declared until the corresponding render pass is ported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentRenderParameterLayer {
    pub resource: String,
    pub parameters: Vec<(String, String)>,
}

/// Current environment first, followed by its inherited declaration layers.
/// This preserves source values and order without guessing pass-specific semantics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvironmentRenderParameters {
    pub layers: Vec<EnvironmentRenderParameterLayer>,
}

impl EnvironmentRenderParameters {
    pub fn parameter(&self, name: &str) -> Option<&str> {
        self.layers.iter().find_map(|layer| {
            layer
                .parameters
                .iter()
                .rev()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.as_str())
        })
    }
    /// GetVector uses the same layer precedence as GetFloat, including scalar
    /// replication. Keep the declaration lexer for braces, signs and commas.
    pub fn vector_parameter(&self, name: &str) -> Result<Option<[f32; 4]>, String> {
        let Some(value) = self.parameter(name) else {
            return Ok(None);
        };
        let values = material_float_parameters(&format!("{{ value {value} }}"), |n| n == "value")?;
        let words = values
            .first()
            .ok_or_else(|| format!("missing vector {name}"))?
            .1;
        Ok(Some(words.map(f32::from_bits)))
    }
    /// Resolve an authored scalar: current layer precedes inherited layers,
    /// and later assignments within that layer replace earlier ones. Native
    /// registered names use mixed case while the shipped env keys are lowercase.
    /// Missing data remains unresolved; vector/texture parms are not scalar floats.
    pub fn scalar_parameter(&self, name: &str) -> Result<Option<f32>, String> {
        for layer in &self.layers {
            if let Some((_, value)) = layer
                .parameters
                .iter()
                .rev()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
            {
                return value.trim().parse().map(Some).map_err(|_| {
                    format!(
                        "{}: render parm {name} is not a scalar float",
                        layer.resource
                    )
                });
            }
        }
        Ok(None)
    }
}

#[derive(Debug, Clone)]
pub struct PlacedEnvironmentVolume {
    pub id: String,
    pub position: [f32; 3],
    pub rotation: [[f32; 3]; 3],
    pub scale: [f32; 3],
    pub max_visible_range: Option<f32>,
    pub scattering_source: Option<String>,
    pub model: Option<String>,
    pub environment_decl: String,
    pub lighting_override: EnvironmentLighting,
}

struct Lexer<'a> {
    text: &'a str,
    at: usize,
    map_quotes: bool,
}

impl<'a> Lexer<'a> {
    fn next(&mut self) -> Result<Option<Token<'a>>, String> {
        let bytes = self.text.as_bytes();
        while self.at < bytes.len() {
            if bytes[self.at].is_ascii_whitespace() {
                self.at += 1;
            } else if bytes[self.at] == b'/' && bytes.get(self.at + 1) == Some(&b'/') {
                while self.at < bytes.len() && bytes[self.at] != b'\n' {
                    self.at += 1;
                }
            } else if bytes[self.at] == b'/' && bytes.get(self.at + 1) == Some(&b'*') {
                // Original renderparm declarations also use block comments
                // between header tokens (particleParametersInstanceType).
                let start = self.at;
                self.at += 2;
                while self.at + 1 < bytes.len() && &bytes[self.at..self.at + 2] != b"*/" {
                    self.at += 1;
                }
                if self.at + 1 >= bytes.len() {
                    return Err(format!("unterminated block comment at byte {start}"));
                }
                self.at += 2;
            } else {
                break;
            }
        }
        if self.at == bytes.len() {
            return Ok(None);
        }
        let symbol = match bytes[self.at] {
            b'{' => Some(Token::Open),
            b'}' => Some(Token::Close),
            b'=' => Some(Token::Equals),
            b';' => Some(Token::Semicolon),
            _ => None,
        };
        if let Some(token) = symbol {
            self.at += 1;
            return Ok(Some(token));
        }
        let start = self.at;
        let mut quote = None;
        while self.at < bytes.len() {
            let byte = bytes[self.at];
            if let Some(open_quote) = quote {
                if byte == b'\\' && !self.map_quotes {
                    self.at = (self.at + 2).min(bytes.len());
                    continue;
                }
                if byte == open_quote {
                    quote = None;
                }
            } else if byte == b'"' || byte == b'\'' {
                quote = Some(byte);
            } else if byte.is_ascii_whitespace()
                || matches!(byte, b'{' | b'}' | b'=' | b';')
                || (byte == b'/' && matches!(bytes.get(self.at + 1), Some(b'/') | Some(b'*')))
            {
                break;
            }
            self.at += 1;
        }
        if quote.is_some() {
            return Err(format!("unterminated string at byte {start}"));
        }
        if self.at == start {
            return Err(format!("unrecognized byte at {start}"));
        }
        Ok(Some(Token::Atom(&self.text[start..self.at])))
    }
}

/// Shared original-declaration tokenization; keep drawing-state parsing on the
/// same comment/string rules as material and render-parameter declarations.
pub(crate) fn declaration_lexemes(text: &str) -> Result<Vec<&str>, String> {
    let mut lexer = Lexer {
        text,
        at: 0,
        map_quotes: false,
    };
    let mut result = Vec::new();
    while let Some(token) = lexer.next()? {
        result.push(match token {
            Token::Atom(value) => value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value),
            Token::Open => "{",
            Token::Close => "}",
            Token::Equals => "=",
            Token::Semicolon => ";",
        });
    }
    Ok(result)
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    ahead: Option<Token<'a>>,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Result<Self, String> {
        let mut lexer = Lexer {
            text,
            at: 0,
            map_quotes: false,
        };
        let ahead = lexer.next()?;
        Ok(Self { lexer, ahead })
    }
    fn new_map(text: &'a str) -> Result<Self, String> {
        // idMapFile uses lexer flag 0x20: backslashes are literal and do not
        // escape a following quote (1400acba0 / 140135700).
        let mut lexer = Lexer {
            text,
            at: 0,
            map_quotes: true,
        };
        let ahead = lexer.next()?;
        Ok(Self { lexer, ahead })
    }
    fn advance(&mut self) -> Result<Option<Token<'a>>, String> {
        let current = self.ahead;
        self.ahead = self.lexer.next()?;
        Ok(current)
    }
    fn expect(&mut self, expected: Token<'a>) -> Result<(), String> {
        let actual = self.advance()?;
        if actual == Some(expected) {
            Ok(())
        } else {
            Err(format!(
                "expected {expected:?}, got {actual:?} near byte {}",
                self.lexer.at
            ))
        }
    }
    fn atom(&mut self) -> Result<&'a str, String> {
        match self.advance()? {
            Some(Token::Atom(value)) => Ok(value),
            other => Err(format!(
                "expected atom, got {other:?} near byte {}",
                self.lexer.at
            )),
        }
    }
    fn fields(&mut self, depth: usize) -> Result<Vec<(String, Value)>, String> {
        if depth > 128 {
            return Err(format!(
                "scope nesting exceeds 128 near byte {}",
                self.lexer.at
            ));
        }
        let mut fields = Vec::new();
        while self.ahead != Some(Token::Close) {
            let mut key = self.atom()?.to_string();
            while matches!(self.ahead, Some(Token::Atom(_))) {
                key.push(' ');
                key.push_str(self.atom()?);
            }
            let direct_scope = self.ahead == Some(Token::Open);
            if !direct_scope {
                self.expect(Token::Equals)?;
            }
            // 140014850 reads these entity-definition properties as raw
            // braced text (14013c5d0), not reflected property dictionaries.
            // Brush primitives contain anonymous scopes and plane tuples.
            let value = if depth == 0
                && matches!(key.as_str(), "primitives" | "kisculeDiff")
                && self.ahead == Some(Token::Open)
            {
                let start = self.lexer.at - 1;
                let mut nesting = 0usize;
                let end = loop {
                    let end = self.lexer.at;
                    match self.advance()? {
                        Some(Token::Open) => nesting += 1,
                        Some(Token::Close) => {
                            nesting -= 1;
                            if nesting == 0 {
                                break end;
                            }
                        }
                        None => return Err("unterminated raw entity-definition property".into()),
                        _ => {}
                    }
                };
                Value::Atom(self.lexer.text[start..end].to_owned())
            } else if self.ahead == Some(Token::Open) {
                self.advance()?;
                let nested = self.fields(depth + 1)?;
                self.expect(Token::Close)?;
                Value::Scope(nested)
            } else {
                let first = self.atom()?;
                if first == "(" {
                    let mut tuple = String::from(first);
                    loop {
                        let next = self.atom()?;
                        tuple.push(' ');
                        tuple.push_str(next);
                        if next == ")" {
                            break;
                        }
                    }
                    Value::Atom(tuple)
                } else {
                    let mut value = first.to_string();
                    if decl_number(first) {
                        while matches!(self.ahead, Some(Token::Atom(next)) if decl_number(next)) {
                            value.push(' ');
                            value.push_str(self.atom()?);
                        }
                    }
                    Value::Atom(value)
                }
            };
            if self.ahead == Some(Token::Semicolon) {
                self.advance()?;
            }
            fields.push((key, value));
        }
        Ok(fields)
    }
    fn map_names(&mut self, mut names: Option<&mut Vec<String>>) -> Result<(), String> {
        self.expect(Token::Open)?;
        loop {
            match self.advance()? {
                Some(Token::Close) => return Ok(()),
                Some(Token::Atom(atom)) => {
                    if let Some(name) = atom.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                        if let Some(names) = names.as_deref_mut() {
                            if !names.iter().any(|existing| existing == name) {
                                names.push(name.to_owned());
                            }
                        }
                    }
                }
                None => return Err("unterminated map metadata block".into()),
                Some(Token::Open) => return Err("nested map metadata block".into()),
                Some(Token::Equals | Token::Semicolon) => {}
            }
        }
    }

    fn document(
        &mut self,
        capture_metadata: bool,
        capture_ranges: bool,
    ) -> Result<(Document, MapMetadata, Vec<std::ops::Range<usize>>), String> {
        if self.atom()? != "Version" {
            return Err("missing Version header".into());
        }
        let version = self.atom()?.parse().map_err(|_| "invalid version number")?;
        let mut definitions = Vec::new();
        let mut metadata = MapMetadata::default();
        let mut definition_ranges = Vec::new();
        while self.ahead.is_some() {
            let kind = self.atom()?.to_string();
            self.expect(Token::Open)?;
            let mut layers = Vec::new();
            let mut groups = Vec::new();
            if kind == "entity" {
                loop {
                    match self.ahead {
                        Some(Token::Atom("layers")) => {
                            self.advance()?;
                            self.map_names(capture_metadata.then_some(&mut layers))?;
                        }
                        Some(Token::Atom("groups")) => {
                            self.advance()?;
                            self.map_names(capture_metadata.then_some(&mut groups))?;
                        }
                        _ => break,
                    }
                }
            }
            let class = self.atom()?.to_string();
            let id = self.atom()?.to_string();
            // `ahead` is the opening brace and the lexer has already consumed
            // that one byte. Keep the entire reflected edit as a batch range.
            let definition_start = self.lexer.at.saturating_sub(1);
            // 1400a9c50 extracts the braced entityDef text with 140133d00
            // and submits it to the declaration owner (1400136c0/140012160).
            // Its strings follow declaration rules, not the outer map's
            // literal-backslash lexer flags (1400acba0: 0x230).
            let map_quotes = self.lexer.map_quotes;
            self.lexer.map_quotes = false;
            self.expect(Token::Open)?;
            let fields = self.fields(0)?;
            let definition_end = self.lexer.at;
            self.lexer.map_quotes = map_quotes;
            self.expect(Token::Close)?;
            if kind == "entity" {
                loop {
                    match self.ahead {
                        Some(Token::Atom("layers")) => {
                            self.advance()?;
                            self.map_names(capture_metadata.then_some(&mut layers))?;
                        }
                        Some(Token::Atom("groups")) => {
                            self.advance()?;
                            self.map_names(capture_metadata.then_some(&mut groups))?;
                        }
                        _ => break,
                    }
                }
            }
            self.expect(Token::Close)?;
            definitions.push(Definition {
                kind,
                class,
                id,
                fields,
            });
            if capture_ranges {
                definition_ranges.push(definition_start..definition_end);
            }
            if !layers.is_empty() || !groups.is_empty() {
                metadata.entries.push(MapEntryMetadata {
                    definition_index: definitions.len() - 1,
                    layers,
                    groups,
                });
            }
        }
        Ok((
            Document {
                version,
                definitions,
            },
            metadata,
            definition_ranges,
        ))
    }
}

pub fn parse(text: &str) -> Result<Document, String> {
    Parser::new_map(text)?
        .document(false, false)
        .map(|(document, _, _)| document)
}

pub fn parse_map(text: &str) -> Result<(Document, MapMetadata), String> {
    let (document, metadata, _) = Parser::new_map(text)?.document(true, false)?;
    Ok((document, metadata))
}

fn find_atom<'a>(fields: &'a [(String, Value)], wanted: &str) -> Option<&'a str> {
    fields.iter().find_map(|(key, value)| {
        if key == wanted || key.ends_with(&format!(" {wanted}")) {
            if let Value::Atom(atom) = value {
                return Some(atom.trim_matches('"'));
            }
        }
        if let Value::Scope(nested) = value {
            return find_atom(nested, wanted);
        }
        None
    })
}

/// Read the map's authored world environment resource name.
pub fn world_environment(document: &Document) -> Option<String> {
    document
        .definitions
        .iter()
        .find_map(|definition| find_atom(&definition.fields, "m_worldEnvironment"))
        .map(str::to_owned)
}

/// Authored arkWorld `m_farShadowsArea` (24-byte idBounds at +0x4a8;
/// registration 1415e0e46/1415e0e6d). FUN_14035f5b0 selects this box or
/// the static world's query-header box; absence is not a guessed zero box.
pub fn world_far_shadow_bounds(document: &Document) -> Result<Option<[[f32; 3]; 2]>, String> {
    fn find<'a>(fields: &'a [(String, Value)], output: &mut Vec<&'a Value>) {
        for (key, value) in fields {
            if key == "m_farShadowsArea" || key.ends_with(" m_farShadowsArea") {
                output.push(value);
            } else if let Value::Scope(nested) = value {
                find(nested, output);
            }
        }
    }
    let mut fields = Vec::new();
    for definition in &document.definitions {
        find(&definition.fields, &mut fields);
    }
    let value = match fields.as_slice() {
        [] => return Ok(None),
        [value] => *value,
        _ => return Err("multiple world m_farShadowsArea owners".into()),
    };
    let Value::Scope(area) = value else {
        return Err("m_farShadowsArea must be an idBounds scope".into());
    };
    let corners = scope(field(area, "b")).ok_or("m_farShadowsArea missing idBounds b")?;
    let mut bounds = [[0.0; 3]; 2];
    for (index, corner) in bounds.iter_mut().enumerate() {
        let key = format!("b[{index}]");
        let coordinates =
            scope(field(corners, &key)).ok_or_else(|| format!("m_farShadowsArea missing {key}"))?;
        for (axis, name) in ["x", "y", "z"].iter().enumerate() {
            corner[axis] = light_atom(coordinates, name)
                .ok_or_else(|| format!("m_farShadowsArea {key} missing {name}"))?
                .parse()
                .map_err(|_| format!("m_farShadowsArea {key} invalid {name}"))?;
        }
    }
    Ok(Some(bounds))
}

/// Env decl text with its escapes decoded and line breaks unified: some
/// shipped env decls (the FX environments, e.g. `env/fx/ui_pause`) separate
/// lines with a bare CR, which the decl lexer also treats as a line break.
fn decode_environment_source(source: &str) -> std::borrow::Cow<'_, str> {
    let mut source = std::borrow::Cow::Borrowed(source.trim_matches('"'));
    for (from, to) in [
        ("\\t", "\t"),
        ("\\n", "\n"),
        ("\\\"", "\""),
        ("\r\n", "\n"),
        ("\r", "\n"),
    ] {
        if source.contains(from) {
            source = std::borrow::Cow::Owned(source.replace(from, to));
        }
    }
    source
}

/// idDeclEnv constructor 140017b30 initializes blendDuration to one second.
pub fn environment_blend_duration(source: &str) -> Result<f32, String> {
    environment_blend_duration_decoded(&decode_environment_source(source))
}

/// idDeclEnv::Parse 140017f90 stores audioParms.soundEvent at +90.
/// `inherit` copies renderParms only; it does not inherit this nullable event.
pub fn environment_sound_event(source: &str) -> Result<Option<String>, String> {
    let source = decode_environment_source(source);
    let tokens = declaration_lexemes(&source)?;
    Ok(tokens
        .windows(2)
        .rev()
        .find(|pair| pair[0].eq_ignore_ascii_case("soundEvent"))
        .map(|pair| pair[1].trim_matches('"'))
        .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case("NULL"))
        .map(str::to_owned))
}

fn environment_blend_duration_decoded(source: &str) -> Result<f32, String> {
    for line in source.lines() {
        let Some(value) = line.trim().strip_prefix("blendDuration") else {
            continue;
        };
        return value
            .trim()
            .parse()
            .map_err(|_| "invalid environment blendDuration".into());
    }
    Ok(1.0)
}

fn environment_render_parameters_decoded(source: &str) -> Vec<(String, String)> {
    let mut in_render_parms = false;
    let mut parameters = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if !in_render_parms {
            if line
                .strip_prefix("renderParms")
                .is_some_and(|rest| rest.trim_start().starts_with('{'))
            {
                in_render_parms = true;
            }
            continue;
        }
        if line.starts_with('}') {
            break;
        }
        if let Some((key, value)) = line.split_once(char::is_whitespace) {
            let key = key.trim();
            let value = value.trim();
            if !key.is_empty() && !value.is_empty() {
                parameters.push((key.to_owned(), value.to_owned()));
            }
        }
    }
    parameters
}

fn parse_env_vector(value: &str) -> Option<[f32; 3]> {
    let value = value.trim().trim_start_matches('{').trim_end_matches('}');
    let mut channels = value
        .split(|character: char| character == ',' || character.is_ascii_whitespace())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<f32>().ok());
    Some([channels.next()?, channels.next()?, channels.next()?])
}

fn parse_env_rgb(value: &str) -> Option<[f32; 3]> {
    parse_env_vector(value).or_else(|| value.trim().parse::<f32>().ok().map(|v| [v; 3]))
}

/// Parse lighting keys from an authored env declaration's renderParms block.
pub fn environment_lighting(source: &str) -> EnvironmentLighting {
    environment_lighting_decoded(&decode_environment_source(source))
}

fn environment_lighting_decoded(source: &str) -> EnvironmentLighting {
    let mut result = EnvironmentLighting {
        ambient_high: None,
        ambient_low: None,
        ambient_high_scalar: None,
        ambient_low_scalar: None,
        indirect_ambient: None,
        bounce_static: None,
        bounce_sun: None,
        bounce_sky_horizon: None,
        bounce_sky_zenith: None,
        bounce_dynamic: None,
        parallel_light_extend: None,
        sun_color: None,
        sun_theta_degrees: None,
        sun_phi_degrees: None,
        auto_exposure_ev: None,
        auto_exposure_min_luminance: None,
        auto_exposure_max_luminance: None,
        auto_exposure_adapt_speed_up: None,
        auto_exposure_adapt_speed_down: None,
    };
    for line in source.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let value = value.trim();
        match key {
            "env/ambient/high" => {
                result.ambient_high = parse_env_vector(value);
                result.ambient_high_scalar = value.parse().ok();
            }
            "env/ambient/low" => {
                result.ambient_low = parse_env_vector(value);
                result.ambient_low_scalar = value.parse().ok();
            }
            "env/indirectlighting/ambient" => result.indirect_ambient = parse_env_rgb(value),
            "env/indirectlighting/bouncefactor/static" => {
                result.bounce_static = parse_env_rgb(value)
            }
            "env/indirectlighting/bouncefactor/sun" => result.bounce_sun = parse_env_rgb(value),
            "env/indirectlighting/bouncefactor/skyhorizon" => {
                result.bounce_sky_horizon = parse_env_rgb(value)
            }
            "env/indirectlighting/bouncefactor/skyzenith" => {
                // Env declarations use both a scalar shorthand (broadcast to
                // RGB) and an explicit vector for this sky coefficient.
                result.bounce_sky_zenith = parse_env_rgb(value)
            }
            "env/indirectlighting/bouncefactor/dynamic" => {
                result.bounce_dynamic = parse_env_rgb(value)
            }
            "env/shadow/parallellightextend" => result.parallel_light_extend = value.parse().ok(),
            "env/atm/sky/suncolor" => result.sun_color = parse_env_vector(value),
            "env/atm/sky/sunangletheta" => result.sun_theta_degrees = value.parse().ok(),
            "env/atm/sky/sunanglephi" => result.sun_phi_degrees = value.parse().ok(),
            "env/autoexp/ev" => result.auto_exposure_ev = value.parse().ok(),
            "env/autoexp/adapt_min_luminance" => {
                result.auto_exposure_min_luminance = value.parse().ok()
            }
            "env/autoexp/adapt_max_luminance" => {
                result.auto_exposure_max_luminance = value.parse().ok()
            }
            "env/autoexp/adapt_speed_up" => {
                result.auto_exposure_adapt_speed_up = value.parse().ok()
            }
            "env/autoexp/adapt_speed_down" => {
                result.auto_exposure_adapt_speed_down = value.parse().ok()
            }
            _ => {}
        }
    }
    result
}

fn environment_parent_decoded(source: &str) -> Option<String> {
    let mut in_inherit = false;
    for line in source.lines() {
        let line = line.trim();
        if !in_inherit {
            if line.starts_with("inherit") && line.contains('{') {
                in_inherit = true;
                let after_open = line
                    .split_once('{')
                    .map(|(_, rest)| rest.trim())
                    .unwrap_or_default();
                let parent = after_open.trim_end_matches('}').trim();
                if !parent.is_empty() {
                    return Some(parent.to_owned());
                }
            }
            continue;
        }
        if line.starts_with('}') {
            break;
        }
        if !line.is_empty() {
            return Some(line.trim_matches('"').to_owned());
        }
    }
    None
}

fn overlay_environment_lighting(
    inherited: EnvironmentLighting,
    local: EnvironmentLighting,
) -> EnvironmentLighting {
    EnvironmentLighting {
        ambient_high: if local.ambient_high_scalar.is_some() {
            local.ambient_high
        } else {
            local.ambient_high.or(inherited.ambient_high)
        },
        ambient_low: if local.ambient_low_scalar.is_some() {
            local.ambient_low
        } else {
            local.ambient_low.or(inherited.ambient_low)
        },
        ambient_high_scalar: local.ambient_high_scalar.or(inherited.ambient_high_scalar),
        ambient_low_scalar: local.ambient_low_scalar.or(inherited.ambient_low_scalar),
        indirect_ambient: local.indirect_ambient.or(inherited.indirect_ambient),
        bounce_static: local.bounce_static.or(inherited.bounce_static),
        bounce_sun: local.bounce_sun.or(inherited.bounce_sun),
        bounce_sky_horizon: local.bounce_sky_horizon.or(inherited.bounce_sky_horizon),
        bounce_sky_zenith: local.bounce_sky_zenith.or(inherited.bounce_sky_zenith),
        bounce_dynamic: local.bounce_dynamic.or(inherited.bounce_dynamic),
        parallel_light_extend: local
            .parallel_light_extend
            .or(inherited.parallel_light_extend),
        sun_color: local.sun_color.or(inherited.sun_color),
        sun_theta_degrees: local.sun_theta_degrees.or(inherited.sun_theta_degrees),
        sun_phi_degrees: local.sun_phi_degrees.or(inherited.sun_phi_degrees),
        auto_exposure_ev: local.auto_exposure_ev.or(inherited.auto_exposure_ev),
        auto_exposure_min_luminance: local
            .auto_exposure_min_luminance
            .or(inherited.auto_exposure_min_luminance),
        auto_exposure_max_luminance: local
            .auto_exposure_max_luminance
            .or(inherited.auto_exposure_max_luminance),
        auto_exposure_adapt_speed_up: local
            .auto_exposure_adapt_speed_up
            .or(inherited.auto_exposure_adapt_speed_up),
        auto_exposure_adapt_speed_down: local
            .auto_exposure_adapt_speed_down
            .or(inherited.auto_exposure_adapt_speed_down),
    }
}

/// Resolve environment inheritance, applying local render parameters over parents.
/// `default` is passed to the resolver like any other parent name.
pub fn environment_lighting_with_inheritance<F>(
    source: &str,
    mut resolve: F,
) -> Result<EnvironmentLighting, String>
where
    F: FnMut(&str) -> Result<Option<String>, String>,
{
    fn visit<F>(
        source: &str,
        resolve: &mut F,
        visited: &mut Vec<String>,
        depth: usize,
    ) -> Result<EnvironmentLighting, String>
    where
        F: FnMut(&str) -> Result<Option<String>, String>,
    {
        let decoded = decode_environment_source(source);
        let local = environment_lighting_decoded(&decoded);
        if depth >= 16 {
            return Ok(local);
        }
        let Some(parent) = environment_parent_decoded(&decoded) else {
            return Ok(local);
        };
        if visited.iter().any(|existing| existing == &parent) {
            return Ok(local);
        }
        let Some(parent_source) = resolve(&parent)? else {
            return Ok(local);
        };
        visited.push(parent);
        let inherited = visit(&parent_source, resolve, visited, depth + 1)?;
        visited.pop();
        Ok(overlay_environment_lighting(inherited, local))
    }

    visit(source, &mut resolve, &mut Vec::new(), 0)
}

/// Preserve raw renderParms by source resource, following the authored inherit chain.
/// The child layer is first; callers must not assume render-pass semantics from this data.
pub fn environment_render_parameters_with_inheritance<F>(
    resource: &str,
    source: &str,
    resolve: F,
) -> Result<EnvironmentRenderParameters, String>
where
    F: FnMut(&str) -> Result<Option<String>, String>,
{
    environment_parameters_with_parent_cache(resource, source, resolve, None)
}

/// Acquire one coherent world declaration chain for lighting and render settings.
pub fn load_world_environment(
    catalog: &crate::archive::Catalog,
    resource: &str,
) -> Result<
    Option<(EnvironmentLighting, EnvironmentRenderParameters, f32)>,
    Box<dyn std::error::Error>,
> {
    let mut current = resource.to_owned();
    let mut layers = Vec::new();
    let mut lighting = Vec::new();
    let mut duration = Ok(1.0);
    loop {
        let Some(bytes) = catalog.read(&format!("generated/decls/env/{current}.decl"))? else {
            break;
        };
        let text = String::from_utf8_lossy(&bytes);
        let source = decode_environment_source(&text);
        if layers.is_empty() {
            duration = environment_blend_duration_decoded(&source);
        }
        lighting.push(environment_lighting_decoded(&source));
        let parent = environment_parent_decoded(&source);
        layers.push(EnvironmentRenderParameterLayer {
            resource: current,
            parameters: environment_render_parameters_decoded(&source),
        });
        let Some(parent) = parent else {
            break;
        };
        // Depths 0 through 16 are valid. The old walks track ancestors only.
        if layers.len() > 16 || layers[1..].iter().any(|layer| layer.resource == parent) {
            break;
        }
        current = parent;
    }
    let Some(lighting) = lighting
        .into_iter()
        .rev()
        .reduce(overlay_environment_lighting)
    else {
        return Ok(None);
    };
    Ok(Some((
        lighting,
        EnvironmentRenderParameters { layers },
        duration.map_err(std::io::Error::other)?,
    )))
}

#[derive(Clone)]
struct CachedEnvironmentParent {
    layer: EnvironmentRenderParameterLayer,
    parent: Option<String>,
}

/// Preparation-only cache; published profiles keep their existing owned layers.
#[derive(Default)]
pub(crate) struct EnvironmentParentCache {
    parents: HashMap<String, CachedEnvironmentParent>,
}

pub(crate) fn environment_parameters_with_parent_cache<F>(
    resource: &str,
    source: &str,
    mut resolve: F,
    mut cache: Option<&mut EnvironmentParentCache>,
) -> Result<EnvironmentRenderParameters, String>
where
    F: FnMut(&str) -> Result<Option<String>, String>,
{
    let source = decode_environment_source(source);
    let mut layers = vec![EnvironmentRenderParameterLayer {
        resource: resource.to_owned(),
        parameters: environment_render_parameters_decoded(&source),
    }];
    let mut next = environment_parent_decoded(&source);
    let mut visited = Vec::<String>::new();
    // The source pushes depth 0 through depth 16, then stops.
    while layers.len() <= 16 {
        let Some(parent) = next else {
            break;
        };
        if visited.iter().any(|existing| existing == &parent) {
            break;
        }
        let cached = cache
            .as_deref()
            .and_then(|owner| owner.parents.get(&parent))
            .cloned();
        let entry = if let Some(entry) = cached {
            entry
        } else {
            let Some(source) = resolve(&parent)? else {
                break;
            };
            let source = decode_environment_source(&source);
            let entry = CachedEnvironmentParent {
                layer: EnvironmentRenderParameterLayer {
                    resource: parent.clone(),
                    parameters: environment_render_parameters_decoded(&source),
                },
                parent: if layers.len() < 16 || cache.is_some() {
                    environment_parent_decoded(&source)
                } else {
                    None
                },
            };
            if let Some(owner) = cache.as_deref_mut() {
                owner.parents.insert(parent.clone(), entry.clone());
            }
            entry
        };
        visited.push(parent);
        layers.push(entry.layer);
        next = entry.parent;
    }
    Ok(EnvironmentRenderParameters { layers })
}

/// Extract authored environment overrides on map-local arkAreaVolume entities.
/// This preserves their locations and inline render parameters; it does not
/// determine volume bounds, activation, priority, or blending.
pub fn placed_environment_volumes(document: &Document) -> Vec<PlacedEnvironmentVolume> {
    document
        .definitions
        .iter()
        .filter(|definition| {
            definition.kind == "entity"
                && light_atom(&definition.fields, "class") == Some("arkAreaVolume")
        })
        .filter_map(|definition| {
            let edit = scope(light_field(&definition.fields, "edit"))?;
            let position = scope(light_field(edit, "spawnPosition"))
                .and_then(|fields| vector(fields, [0.0; 3]))?;
            let mut rotation = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            if let Some(matrix) = scope(light_field(edit, "spawnOrientation"))
                .and_then(|fields| scope(light_field(fields, "mat")))
            {
                for (index, axis) in rotation.iter_mut().enumerate() {
                    let defaults = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]][index];
                    if let Some(values) = scope(light_field(matrix, &format!("mat[{index}]"))) {
                        if let Some(parsed) = vector(values, defaults) {
                            *axis = parsed;
                        }
                    }
                }
            }
            let environment = light_atom(edit, "m_environment")?;
            let model = scope(light_field(edit, "renderModelInfo"))
                .and_then(|fields| light_atom(fields, "model"))
                .map(str::to_owned);
            Some(PlacedEnvironmentVolume {
                id: definition.id.clone(),
                position,
                rotation,
                scale: scope(light_field(edit, "renderModelInfo"))
                    .and_then(|info| scope(light_field(info, "scale")))
                    .and_then(|scale| vector(scale, [1.; 3]))
                    .unwrap_or([1.; 3]),
                max_visible_range: scope(light_field(edit, "renderModelInfo"))
                    .and_then(|info| light_atom(info, "maxVisibleRange"))
                    .and_then(|text| text.strip_suffix('m').unwrap_or(text).parse::<f32>().ok())
                    .filter(|value| value.is_finite()),
                scattering_source: light_atom(edit, "m_scatteringSource")
                    .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case("NULL"))
                    .map(str::to_owned),
                model,
                environment_decl: environment.to_owned(),
                lighting_override: environment_lighting(environment),
            })
        })
        .collect()
}

fn decl_number(text: &str) -> bool {
    text.trim_end_matches('m').parse::<f32>().is_ok()
}

/// First declaration body token, using the same lexer as the full parser.
/// Render-parameter declarations have a positional type header, not key/value fields.
pub fn declaration_type_name(text: &str) -> Result<&str, String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    let token = parser.atom()?;
    Ok(token
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(token))
}

// Shared final conversion in 140342830/140342ce0 and token converter
// 1401461c0. Kept in this lower-level module: entities is also compiled by
// archive/analysis binaries which do not contain the render-program module.
// CVTTSS2SI returns 0x80000000 for NaN/overflow, not Rust's saturation.
pub(crate) fn integer_word(word: u32, declaration_flags: u32) -> u32 {
    if declaration_flags & 15 != 12 && declaration_flags & 0x30 == 0x30 {
        let value = f32::from_bits(word);
        if (-2147483648.0..2147483648.0).contains(&value) {
            value as i32 as u32
        } else {
            0x8000_0000
        }
    } else {
        word
    }
}

/// Numeric-token conversion, FUN_1401461c0, for valid lexer token spellings.
/// Flags are supplied, NOT inferred here. Decimal integers accumulate their
/// float value one digit at a time; casting the finished u64 is not equivalent.
/// The decimal float path is original VS2012 atof -> f32. The unmodified native
/// converter/CRT is exercised by analysis/probe_original_numeric_token.py.
pub fn numeric_token_value(spelling: &str, flags: u32) -> Result<(u64, u32, u32), String> {
    let cached = flags | 0x20000;
    if flags & 0x100 != 0 {
        let word = if flags & 0x1000 != 0 {
            0x7f80_0000
        } else if flags & 0x2000 != 0 {
            0xffc0_0000
        } else if flags & 0x4000 != 0 {
            0x7fc0_0000
        } else {
            let text = spelling.trim_end_matches(['f', 'F', 'l', 'L']);
            (text
                .parse::<f64>()
                .map_err(|error| format!("numeric float {spelling:?}: {error}"))?
                as f32)
                .to_bits()
        };
        let integer = integer_word(word, 0x30) as i32 as i64 as u64;
        return Ok((integer, word, cached));
    }
    let mut integer = 0u64;
    let mut floating = 0.0f32;
    if flags & 2 != 0 {
        for digit in spelling.bytes() {
            if !digit.is_ascii_digit() {
                return Err(format!("invalid decimal token {spelling:?}"));
            }
            let value = digit - b'0';
            integer = integer.wrapping_mul(10).wrapping_add(u64::from(value));
            floating = floating * 10.0 + f32::from(value);
        }
        return Ok((integer, floating.to_bits(), cached));
    }
    if flags & 0x8000 != 0 {
        // Native address tokens right-pad EACH dotted group to three digits.
        // Their optional port is not part of this numeric value.
        for group in spelling.split(':').next().unwrap().split('.') {
            if group.is_empty() || group.len() > 3 || !group.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("invalid game address token {spelling:?}"));
            }
            for digit in group.bytes() {
                integer = integer
                    .wrapping_mul(10)
                    .wrapping_add(u64::from(digit - b'0'));
            }
            integer = integer.wrapping_mul(10u64.pow(3 - group.len() as u32));
        }
    } else {
        let (radix, skip) = if flags & 8 != 0 {
            (8, 1)
        } else if flags & 4 != 0 {
            (16, 2)
        } else if flags & 0x10 != 0 {
            (2, 2)
        } else {
            (0, 0)
        };
        if radix != 0 {
            let digits = spelling
                .get(skip..)
                .ok_or_else(|| format!("short numeric token {spelling:?}"))?;
            for digit in digits.chars() {
                let value = digit
                    .to_digit(radix)
                    .ok_or_else(|| format!("invalid base-{radix} token {spelling:?}"))?;
                integer = integer
                    .wrapping_mul(u64::from(radix))
                    .wrapping_add(u64::from(value));
            }
        }
    }
    let signed = integer as i64;
    floating = signed as f32;
    if signed < 0 {
        floating += f32::from_bits(0x5f80_0000);
    }
    Ok((integer, floating.to_bits(), cached))
}

/// Decimal floating-vector branch of FUN_1402da730. A single value splats;
/// two/three values leave the remaining lanes ZERO, not inherited defaults.
/// Named-color lookup through DAT_14229c5a8 remains separate. Uint vectors
/// share token/scoping rules but retain integer words instead of float bits.
#[derive(Clone, Copy)]
enum NumericVectorKind {
    Float,
    Uint,
}
fn float_vector_literal(parser: &mut Parser<'_>) -> Result<[u32; 4], String> {
    numeric_vector_literal(parser, NumericVectorKind::Float)
}
fn uint_vector_literal(parser: &mut Parser<'_>) -> Result<[u32; 4], String> {
    numeric_vector_literal(parser, NumericVectorKind::Uint)
}
fn numeric_vector_literal(
    parser: &mut Parser<'_>,
    kind: NumericVectorKind,
) -> Result<[u32; 4], String> {
    let braced = parser.ahead == Some(Token::Open);
    let mut text = String::new();
    if braced {
        parser.advance()?;
        while parser.ahead != Some(Token::Close) {
            text.push_str(parser.atom()?);
            text.push(' ');
        }
        parser.expect(Token::Close)?;
    } else {
        let first = parser.atom()?;
        text.push_str(first);
        if first == "-" {
            text.push_str(parser.atom()?);
        }
    }
    let parts: Vec<_> = text.split(',').collect();
    if parts.is_empty() || parts.len() > 4 || (!braced && parts.len() != 1) {
        return Err("unsupported vector constant length".into());
    }
    let mut words = [0; 4];
    for (word, part) in words.iter_mut().zip(&parts) {
        let part = part.trim();
        let (negative, number) = part
            .strip_prefix('-')
            .map_or((false, part), |rest| (true, rest.trim_start()));
        if !number
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
        {
            return Err(format!("Non numeric term in vector constant: {part:?}"));
        }
        let floating = number.contains(['.', 'e', 'E']) || number.ends_with(['f', 'F', 'l', 'L']);
        *word = match kind {
            NumericVectorKind::Float => {
                if !floating && number.len() > 1 && number.starts_with('0') {
                    return Err(format!("unresolved nondecimal vector token {number:?}"));
                }
                let value = numeric_token_value(number, if floating { 0x100 } else { 2 })?.1;
                if negative {
                    value ^ 0x8000_0000
                } else {
                    value
                }
            }
            NumericVectorKind::Uint => {
                let flags = if number.starts_with("0x") || number.starts_with("0X") {
                    4
                } else if number.starts_with("0b") || number.starts_with("0B") {
                    0x10
                } else if floating {
                    0x100
                } else if number.len() > 1 && number.starts_with('0') {
                    8
                } else {
                    2
                };
                let value = numeric_token_value(number, flags)?.0 as u32;
                //2da730 subtype2 leaves the initialized zero for a negative term.
                if negative {
                    0
                } else {
                    value
                }
            }
        };
    }
    if parts.len() == 1 {
        let first = words[0];
        words.fill(first);
    }
    Ok(words)
}
/// Read the numeric initializer, not the complete range/instance/attribute
/// declaration. Native metadata does not clamp GetVector's four raw words.
pub fn declaration_float_vector_default(text: &str) -> Result<[u32; 4], String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    match parser
        .atom()?
        .trim_matches('"')
        .to_ascii_lowercase()
        .as_str()
    {
        "vec" => (),
        "uniform" => match parser.atom()?.to_ascii_lowercase().as_str() {
            "float" | "float2" | "float3" | "float4" => (),
            kind => return Err(format!("unresolved floating uniform type {kind:?}")),
        },
        kind => return Err(format!("not a floating uniform declaration: {kind:?}")),
    }
    float_vector_literal(&mut parser)
}

/// First component of a uint initializer, retaining integer vector words.
pub fn declaration_uint_default(text: &str) -> Result<u32, String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    if !parser.atom()?.eq_ignore_ascii_case("uniform")
        || !parser.atom()?.eq_ignore_ascii_case("uint")
    {
        return Err("not a uint Uniform declaration".into());
    }
    let value = uint_vector_literal(&mut parser)?[0];
    Ok(value)
}
/// Registered boolean Uniform initializers in the shipped declarations use
/// decimal 0/1. Keep this separate from floating vector word representation.
pub fn declaration_bool_default(text: &str) -> Result<bool, String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    if !parser.atom()?.eq_ignore_ascii_case("uniform")
        || !parser.atom()?.eq_ignore_ascii_case("bool")
    {
        return Err("not a boolean Uniform declaration".into());
    }
    match parser.atom()? {
        "0" => Ok(false),
        "1" => Ok(true),
        value => Err(format!("unresolved boolean initializer {value:?}")),
    }
}

/// Skip one material value with the same lexer used for numeric parameters.
/// Inline image programs may contain spaces/nested parentheses; scopes may
/// contain arbitrary nonnumeric values. Neither is an option-key boundary.
fn skip_material_value(parser: &mut Parser<'_>) -> Result<(), String> {
    match parser.advance()? {
        Some(Token::Open) => {
            let mut depth = 1;
            while depth != 0 {
                match parser.advance()? {
                    Some(Token::Open) => depth += 1,
                    Some(Token::Close) => depth -= 1,
                    None => return Err("unterminated material parameter scope".into()),
                    _ => (),
                }
            }
        }
        Some(Token::Atom(first)) => {
            let parentheses = |text: &str| -> i32 {
                if text.starts_with('"') {
                    return 0;
                }
                text.bytes()
                    .map(|byte| match byte {
                        b'(' => 1,
                        b')' => -1,
                        _ => 0,
                    })
                    .sum()
            };
            let mut depth = parentheses(first);
            if depth == 0
                && matches!(parser.ahead, Some(Token::Atom(text)) if text.starts_with('('))
            {
                depth = parentheses(parser.atom()?);
            }
            while depth > 0 {
                depth += parentheses(parser.atom()?);
            }
            if depth < 0 {
                return Err("unbalanced material image-program expression".into());
            }
        }
        other => return Err(format!("missing material parameter value: {other:?}")),
    }
    Ok(())
}

/// FUN_1402d5210 sends both options/parms blocks to FUN_1403446d0.
/// Its type-12 branch reads an INTEGER TOKEN, not a line, then continues at
/// the next key. Multiple pairs per line and repeated keys are legal.
/// The caller identifies registered Option names. Textures, uniforms, raster
/// state and registry error handling remain with their existing owners.
pub fn material_integer_parameters(
    text: &str,
    mut is_parameter: impl FnMut(&str) -> bool,
) -> Result<Vec<(String, i32)>, String> {
    fn block(
        parser: &mut Parser<'_>,
        values: &mut Vec<(String, i32)>,
        is_parameter: &mut impl FnMut(&str) -> bool,
        root: bool,
    ) -> Result<(), String> {
        while parser.ahead.is_some() && parser.ahead != Some(Token::Close) {
            let name = parser.atom()?.trim_matches('"').to_ascii_lowercase();
            if root && matches!(name.as_str(), "options" | "parms") {
                parser.expect(Token::Open)?;
                block(parser, values, is_parameter, false)?;
                parser.expect(Token::Close)?;
            } else if is_parameter(&name) {
                let mut token = parser.atom()?;
                let negative = token == "-";
                if negative {
                    token = parser.atom()?;
                }
                let value = token
                    .parse::<i32>()
                    .map_err(|_| format!("unsupported numeric shadow option {name}={token}"))?;
                values.push((
                    name,
                    if negative {
                        value.wrapping_neg()
                    } else {
                        value
                    },
                ));
            } else {
                skip_material_value(parser)?;
            }
            if parser.ahead == Some(Token::Semicolon) {
                parser.advance()?;
            }
        }
        Ok(())
    }
    let mut parser = Parser::new(text)?;
    // The caller may already have consumed the enclosing material brace.
    let wrapped = parser.ahead == Some(Token::Open);
    if wrapped {
        parser.advance()?;
    }
    let mut values = Vec::new();
    block(&mut parser, &mut values, &mut is_parameter, true)?;
    if wrapped {
        parser.expect(Token::Close)?;
    }
    if parser.ahead.is_some() {
        return Err("trailing material parameter data".into());
    }
    Ok(values)
}

/// Material-root numeric overrides for declarations the CALLER has identified
/// as floating Uniforms. Preserve duplicate order; Native GetVector selects the
/// last entry. A material's legacy parms block shares the root dictionary
/// (2d5210 ->3446d0); unrelated nested blocks remain separate.
pub fn material_float_parameters(
    text: &str,
    is_parameter: impl FnMut(&str) -> bool,
) -> Result<Vec<(String, [u32; 4])>, String> {
    material_float_parameters_with_stage_sort(text, is_parameter, |name| {
        Err(format!("unresolved stageSort reference {name:?}"))
    })
}

/// Material-root named resource overrides. Legacy parms shares the root scope;
/// options and unrelated nested blocks do not. Inline image expressions retain
/// their complete source spelling so the archive can resolve compiled images.
pub fn material_resource_parameters(
    text: &str,
    mut is_parameter: impl FnMut(&str) -> bool,
) -> Result<Vec<(String, String)>, String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    let mut values = Vec::new();
    let mut in_parms = false;
    loop {
        if parser.ahead == Some(Token::Close) {
            if !in_parms {
                break;
            }
            parser.advance()?;
            in_parms = false;
            continue;
        }
        let name = parser.atom()?.trim_matches('"').to_ascii_lowercase();
        if name == "parms" && !in_parms {
            parser.expect(Token::Open)?;
            in_parms = true;
            continue;
        }
        if is_parameter(&name) {
            let first = parser.atom()?;
            let parentheses = |token: &str| -> i32 {
                if token.starts_with('"') {
                    return 0;
                }
                token
                    .bytes()
                    .map(|b| match b {
                        b'(' => 1,
                        b')' => -1,
                        _ => 0,
                    })
                    .sum()
            };
            let mut last = first;
            let mut depth = parentheses(first);
            if depth == 0 && matches!(parser.ahead,Some(Token::Atom(v)) if v.starts_with('(')) {
                last = parser.atom()?;
                depth += parentheses(last);
            }
            while depth > 0 {
                last = parser.atom()?;
                depth += parentheses(last);
            }
            if depth < 0 {
                return Err(format!("unbalanced material image program: {name}"));
            }
            let start = first.as_ptr() as usize - text.as_ptr() as usize;
            let end = last.as_ptr() as usize - text.as_ptr() as usize + last.len();
            values.push((name, text[start..end].trim_matches('"').to_owned()));
        } else {
            skip_material_value(&mut parser)?;
        }
    }
    parser.expect(Token::Close)?;
    if parser.ahead.is_some() {
        return Err("trailing material parameter data".into());
    }
    Ok(values)
}

/// 2da730 permits a named render-parameter constant ONLY for stageSort.
/// The registry owner supplies its four default words; every other floating
/// parameter retains the numeric-only contract. Preserve duplicate order.
pub fn material_float_parameters_with_stage_sort(
    text: &str,
    is_parameter: impl FnMut(&str) -> bool,
    resolve: impl FnMut(&str) -> Result<[u32; 4], String>,
) -> Result<Vec<(String, [u32; 4])>, String> {
    material_numeric_parameters(text, is_parameter, resolve, float_vector_literal)
}
/// Unsigned Uniform vectors use integer token words, including scalar splats.
pub fn material_uint_parameters(
    text: &str,
    is_parameter: impl FnMut(&str) -> bool,
) -> Result<Vec<(String, [u32; 4])>, String> {
    material_numeric_parameters(
        text,
        is_parameter,
        |name| Err(format!("unresolved uint reference {name}")),
        uint_vector_literal,
    )
}
fn material_numeric_parameters(
    text: &str,
    mut is_parameter: impl FnMut(&str) -> bool,
    mut resolve: impl FnMut(&str) -> Result<[u32; 4], String>,
    literal: fn(&mut Parser<'_>) -> Result<[u32; 4], String>,
) -> Result<Vec<(String, [u32; 4])>, String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    let mut values = Vec::new();
    let mut in_parms = false;
    loop {
        if parser.ahead == Some(Token::Close) {
            if !in_parms {
                break;
            }
            parser.advance()?;
            in_parms = false;
            continue;
        }
        let name = parser.atom()?.trim_matches('"').to_ascii_lowercase();
        if name == "parms" && !in_parms {
            parser.expect(Token::Open)?;
            in_parms = true;
            continue;
        }
        if is_parameter(&name) {
            let reference = match parser.ahead {
                Some(Token::Atom(value))
                    if name == "stagesort"
                        && !value.starts_with('-')
                        && !value
                            .as_bytes()
                            .first()
                            .is_some_and(|b| b.is_ascii_digit() || *b == b'.') =>
                {
                    Some(value)
                }
                _ => None,
            };
            let words = if let Some(reference) = reference {
                parser.advance()?;
                resolve(&reference.trim_matches('"').to_ascii_lowercase())?
            } else {
                literal(&mut parser)?
            };
            values.push((name, words));
        } else {
            skip_material_value(&mut parser)?;
        }
    }
    parser.expect(Token::Close)?;
    if parser.ahead.is_some() {
        return Err("trailing material parameter data".into());
    }
    Ok(values)
}
/// Decimal option defaults: 1402d9f10 case 12 calls 14013cb90 after the
/// type/optional NotBakeable token. Other native numeric spellings remain
/// explicit errors here, never a fabricated zero.
pub fn declaration_option_default(text: &str) -> Result<i32, String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    if !parser
        .atom()?
        .trim_matches('"')
        .eq_ignore_ascii_case("option")
    {
        return Err("not an option declaration".into());
    }
    let mut token = parser.atom()?;
    if token.eq_ignore_ascii_case("NotBakeable") {
        token = parser.atom()?;
    }
    let negative = token == "-";
    if negative {
        token = parser.atom()?;
    }
    let digits = token.strip_prefix('-').unwrap_or(token);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(format!("unsupported option integer {token:?}"));
    }
    let value = token
        .parse::<i32>()
        .map_err(|error| format!("option integer {token:?}: {error}"))?;
    Ok(if negative {
        value.wrapping_neg()
    } else {
        value
    })
}

/// Parse a declaration's root `{ ... }` body. Unlike level definitions, some
/// declaration scopes omit `=` after the field name (for example `editorVars`).
pub fn parse_declaration(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut parser = Parser::new(text)?;
    parser.expect(Token::Open)?;
    let fields = parser.fields(0)?;
    parser.expect(Token::Close)?;
    if parser.ahead.is_some() {
        return Err("trailing data after declaration".into());
    }
    Ok(fields)
}

/// arkQualityPresets_t's literal value/name table, initialized by
/// FUN_141a15b40 at 0x143df48f0. FUN_141a20e70 registers this table at
/// enum record 0x143e08ed0 (table pointer +0x10); FUN_14050ff40 looks it up
/// through the "arkQualityPresets_t" key and selects the 0x2c-byte row.
/// AUTO is an enum member, not permission to invent a missing shadow row.
pub fn visual_quality_preset_name(preset: u32) -> Option<&'static str> {
    [
        "VERY_LOW_QUALITY",
        "LOW_QUALITY",
        "MEDIUM_QUALITY",
        "HIGH_QUALITY",
        "VERY_HIGH_QUALITY",
        "ULTRA_QUALITY",
        "AUTO_QUALITY",
    ]
    .get(preset as usize)
    .copied()
}

pub fn shadow_quality_settings_for_preset(
    source: &str,
    preset: u32,
) -> Result<Option<ShadowQualitySettings>, String> {
    match visual_quality_preset_name(preset) {
        Some(name) => shadow_quality_settings(source, name),
        None => Ok(None),
    }
}

/// FUN_1405105a0 applies both float tables when view-distance quality changes.
/// Registered fields are at +0x25b8 and +0x2468 (FUN_141602170).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewDistanceQualitySettings {
    pub lod_zoom_multiplier: f32,
    pub umbra_gate_visibility_ratio: f32,
}

pub fn view_distance_quality_settings_for_preset(
    source: &str,
    preset: u32,
) -> Result<Option<ViewDistanceQualitySettings>, String> {
    let Some(name) = visual_quality_preset_name(preset) else {
        return Ok(None);
    };
    let fields = parse_declaration(source)?;
    let Some(edit) = scope(field(&fields, "edit")) else {
        return Ok(None);
    };
    let selected = format!("enumItem[{name}]");
    // FUN_14050a140 initializes all seven rows before declaration overrides.
    let scalar = |table, default| -> Result<f32, String> {
        let Some(value) = scope(field(edit, table)).and_then(|rows| field(rows, &selected)) else {
            return Ok(default);
        };
        let Value::Atom(value) = value else {
            return Err(format!("view-distance preset {name}: non-scalar {table}"));
        };
        value
            .parse::<f32>()
            .map_err(|_| format!("view-distance preset {name}: invalid {table}"))
    };
    Ok(Some(ViewDistanceQualitySettings {
        lod_zoom_multiplier: scalar("m_viewDistanceSettings", 7000.0)?,
        umbra_gate_visibility_ratio: scalar("m_umbraGateSettings", 1.0)?,
    }))
}

/// Read the selected original visuals declaration row. Uses the existing
/// declaration grammar and preserves omitted native default/inherited settings.
/// Metadata: arkShadowsSettings (0x2c-byte rows), FUN_14050ff40.
pub fn shadow_quality_settings(
    source: &str,
    quality: &str,
) -> Result<Option<ShadowQualitySettings>, String> {
    let fields = parse_declaration(source)?;
    let Some(edit) = scope(field(&fields, "edit")) else {
        return Ok(None);
    };
    let Some(table) = scope(field(edit, "m_shadowsSettings")) else {
        return Ok(None);
    };
    let key = format!("enumItem[{quality}]");
    let Some(selected) = field(table, &key) else {
        return Ok(None);
    };
    let Value::Scope(row) = selected else {
        return Err(format!("shadow preset {quality}: expected a scope"));
    };
    let atom = |name: &str| {
        light_atom(row, name)
            .ok_or_else(|| format!("shadow preset {quality}: missing or non-atom {name}"))
    };
    let number = |name: &str| -> Result<f32, String> {
        atom(name)?
            .parse()
            .map_err(|_| format!("shadow preset {quality}: invalid {name}"))
    };
    let integer = |name: &str| -> Result<u32, String> {
        atom(name)?
            .parse()
            .map_err(|_| format!("shadow preset {quality}: invalid {name}"))
    };
    let boolean = |name: &str| -> Result<bool, String> {
        atom(name)?
            .parse()
            .map_err(|_| format!("shadow preset {quality}: invalid {name}"))
    };
    let cascade = scope(field(row, "m_shadowCascadeFars"))
        .ok_or_else(|| format!("shadow preset {quality}: missing m_shadowCascadeFars"))?;
    let mut cascade_fars = [0.0; 4];
    for (index, axis) in ["x", "y", "z", "w"].iter().enumerate() {
        cascade_fars[index] = light_atom(cascade, axis)
            .ok_or_else(|| format!("shadow preset {quality}: missing cascade {axis}"))?
            .parse()
            .map_err(|_| format!("shadow preset {quality}: invalid cascade {axis}"))?;
    }
    Ok(Some(ShadowQualitySettings {
        cull_distance: number("m_shadowCullDistance")?,
        parallel_partial_dynamic_update: field(row, "m_shadowParallelPartialDynaUpdate")
            .map(|_| boolean("m_shadowParallelPartialDynaUpdate"))
            .transpose()?,
        local_partial_dynamic_threshold: number("m_shadowSpotAndOmniPartUpdateDynaThreshold")?,
        local_partial_squared_distance: number(
            "m_shadowSpotAndOmniPartUpdateDynaSqrDistanceThreshold",
        )?,
        parallel_resolution_divider: integer("m_shadowParallelResolutionDividerLevel")?,
        local_low_resolution_divider: boolean("m_shadowSpotAndOmniLowResolutionDividerEnabled")?,
        depth_32_bits: boolean("m_shadows32Bits")?,
        parallel_slice_count: integer("m_shadowParallelSliceCnt")?,
        cascade_fars,
    }))
}

pub fn has_key(fields: &[(String, Value)], wanted: &str) -> bool {
    fields.iter().any(|(key, value)| {
        (key == wanted || key.ends_with(&format!(" {wanted}")))
            || matches!(value, Value::Scope(nested) if has_key(nested, wanted))
    })
}

/// Logical owned parser-tree storage, including backing capacity. Diagnostic
/// metadata only: excludes allocator headers, shared resources and process RSS.
pub(crate) fn fields_storage_bytes(fields: &Vec<(String, Value)>) -> usize {
    fields.capacity() * std::mem::size_of::<(String, Value)>()
        + fields
            .iter()
            .map(|(name, value)| {
                name.capacity()
                    + match value {
                        Value::Atom(text) => text.capacity(),
                        Value::Scope(fields) => fields_storage_bytes(fields),
                    }
            })
            .sum::<usize>()
}

pub(crate) fn field<'a>(fields: &'a [(String, Value)], wanted: &str) -> Option<&'a Value> {
    fields
        .iter()
        .find(|(key, _)| key == wanted)
        .map(|(_, value)| value)
}

pub(crate) fn scope(value: Option<&Value>) -> Option<&[(String, Value)]> {
    match value? {
        Value::Scope(fields) => Some(fields),
        _ => None,
    }
}

fn float(fields: &[(String, Value)], name: &str, default: f32) -> Option<f32> {
    match field(fields, name) {
        Some(Value::Atom(text)) => text.parse::<f32>().ok(),
        None => Some(default),
        _ => None,
    }
}

fn vector(fields: &[(String, Value)], defaults: [f32; 3]) -> Option<[f32; 3]> {
    Some([
        float(fields, "x", defaults[0])?,
        float(fields, "y", defaults[1])?,
        float(fields, "z", defaults[2])?,
    ])
}

fn light_field<'a>(fields: &'a [(String, Value)], wanted: &str) -> Option<&'a Value> {
    fields.iter().find_map(|(key, value)| {
        (key == wanted || key.ends_with(&format!(" {wanted}"))).then_some(value)
    })
}

fn light_atom<'a>(fields: &'a [(String, Value)], name: &str) -> Option<&'a str> {
    match light_field(fields, name)? {
        Value::Atom(value) => Some(value.trim_matches('"')),
        _ => None,
    }
}

fn light_number(fields: &[(String, Value)], name: &str) -> Result<Option<f32>, String> {
    light_field(fields, name)
        .map(|value| parse_light_number(value, name))
        .transpose()
}

fn parse_light_number(value: &Value, name: &str) -> Result<f32, String> {
    let Value::Atom(text) = value else {
        return Err(format!(
            "unsupported idLight numeric field {name}: expected an atom"
        ));
    };
    let text = text.trim_matches('"');
    let text = text.strip_suffix('m').unwrap_or(text);
    let value = text
        .parse::<f32>()
        .map_err(|_| format!("unsupported or malformed idLight numeric field {name}: {text:?}"))?;
    if !value.is_finite() {
        return Err(format!("nonfinite idLight numeric field {name}"));
    }
    Ok(value)
}

fn inherited_light_edits(
    name: &str,
    depth: usize,
    read: &mut impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<Vec<(String, Value)>>, String> {
    if depth > 16 {
        return Err(format!(
            "light declaration inheritance depth exceeds 16 at {name}"
        ));
    }
    let path = format!("generated/decls/entitydef/{name}.decl");
    let Some(source) = read(&path)? else {
        return Err(format!("unresolved light declaration inheritance: {path}"));
    };
    let fields = parse_declaration(&source).map_err(|error| format!("{path}: {error}"))?;
    let mut edits = if let Some(parent) = light_atom(&fields, "inherit") {
        inherited_light_edits(parent, depth + 1, read)?
    } else {
        Vec::new()
    };
    if let Some(edit) = scope(light_field(&fields, "edit")) {
        edits.push(edit.to_vec());
    }
    if let Some(edit) = fields.iter().find_map(|(key, value)| {
        (key.starts_with("\"idLight\""))
            .then(|| scope(Some(value)))
            .flatten()
    }) {
        edits.push(edit.to_vec());
    }
    Ok(edits)
}

/// Read map lights and their inherited declaration defaults. Unknown light
/// types stay out of the render list instead of being assigned a guessed type.
pub fn placed_lights_with_inheritance(
    document: &Document,
    read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<PlacedLight>, String> {
    placed_lights_from_sources(document, read, false)
}

pub(crate) fn placed_lights_from_sources(
    document: &Document,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
    reuse: bool,
) -> Result<Vec<PlacedLight>, String> {
    let trace = crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1");
    let mut sources = light_sources::Sources::default();
    let mut result = Vec::new();
    for definition in &document.definitions {
        if definition.kind != "entity" || light_atom(&definition.fields, "class") != Some("idLight")
        {
            continue;
        }
        let Some(edit) = scope(light_field(&definition.fields, "edit")) else {
            continue;
        };
        if scope(light_field(edit, "flags")).and_then(|flags| light_atom(flags, "hide"))
            == Some("true")
        {
            continue;
        }
        let parent = light_atom(&definition.fields, "inherit");
        let inherited = if reuse {
            parent
                .map(|parent| sources.acquire(parent, 0, &mut read))
                .transpose()?
        } else {
            None
        };
        let separate = if !reuse {
            let _tag = crate::platform::allocation_tags::tag("Light declaration sources");
            parent
                .map(|parent| inherited_light_edits(parent, 0, &mut read))
                .transpose()?
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut edits = Vec::new();
        if let Some(inherited) = &inherited {
            inherited.append(&mut edits);
        } else {
            edits.extend(separate.iter().map(Vec::as_slice));
        }
        edits.push(edit);
        let last = |name: &str| -> Result<Option<&str>, String> {
            match edits
                .iter()
                .rev()
                .find_map(|fields| light_field(fields, name))
            {
                None => Ok(None),
                Some(Value::Atom(value)) => Ok(Some(value.trim_matches('"'))),
                Some(_) => Err(format!(
                    "unsupported idLight atom {name} in {}: expected an atom",
                    definition.id
                )),
            }
        };
        let number = |name: &str| -> Result<Option<f32>, String> {
            // Select the authored override before parsing. A malformed child
            // must not silently resurrect an inherited value or a default.
            edits
                .iter()
                .rev()
                .find_map(|fields| light_field(fields, name))
                .map(|value| {
                    parse_light_number(value, name)
                        .map_err(|error| format!("{}: {error}", definition.id))
                })
                .transpose()
        };
        let flag = |name: &str| {
            edits
                .iter()
                .rev()
                .find_map(|fields| light_atom(fields, name))
                .is_some_and(|value| value == "true" || value == "1")
        };
        let kind = match last("m_Type")? {
            None | Some("LIGHT_POINT") => LightType::Point,
            Some("LIGHT_HALF_POINT") => LightType::HalfPoint,
            Some("LIGHT_SPOT") => LightType::Spot,
            Some("LIGHT_AREA") => LightType::Area,
            Some("LIGHT_PARALLEL") => LightType::Parallel,
            _ => continue,
        };
        let culling = match last("m_lightCulling")? {
            None | Some("LIGHT_STATIC_POSITION") => LightCulling::StaticPosition,
            Some("LIGHT_DYNAMIC_POSITION") => LightCulling::DynamicPosition,
            Some(value) => {
                return Err(format!(
                    "unsupported idLight m_lightCulling {value:?} in {}",
                    definition.id
                ));
            }
        };
        // FUN_14087f310 sets preset 6; FUN_141a33590 names it 100W.
        let preset = Some(last("m_preset")?.unwrap_or("LIGHT_PRESET_100W").to_owned());
        // FUN_14087f310 constructs idLight with m_decay=1; FUN_140881640
        // overrides the engine input for Fill In, Reflector, and Sun presets.
        let decay = if matches!(
            preset.as_deref(),
            Some("LIGHT_PRESET_FILL_IN" | "LIGHT_PRESET_REFLECTOR" | "LIGHT_PRESET_SUN")
        ) {
            0.0
        } else {
            number("m_decay")?.unwrap_or(1.0)
        };
        let Some(position) =
            scope(light_field(edit, "spawnPosition")).and_then(|values| vector(values, [0.0; 3]))
        else {
            continue;
        };
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut rotation = identity;
        let orientation_authored = scope(light_field(edit, "spawnOrientation")).is_some();
        if let Some(matrix) = scope(light_field(edit, "spawnOrientation"))
            .and_then(|values| scope(light_field(values, "mat")))
        {
            for (row, axis) in rotation.iter_mut().enumerate() {
                if let Some(values) = scope(light_field(matrix, &format!("mat[{row}]"))) {
                    if let Some(parsed) = vector(values, *axis) {
                        *axis = parsed;
                    }
                }
            }
        }
        let mut color = [1.0; 3];
        let mut indirect_lighting_boost = None;
        for fields in &edits {
            if let Some(channels) = scope(light_field(fields, "m_Color")) {
                for (index, name) in ["r", "g", "b"].iter().enumerate() {
                    if let Some(channel) = light_number(channels, name)? {
                        color[index] = channel;
                    }
                }
            }
            if let Some(channels) = scope(light_field(fields, "m_indirectLightingBoost")) {
                let mut parsed = indirect_lighting_boost.unwrap_or([1.0; 3]);
                for (index, name) in ["r", "g", "b"].iter().enumerate() {
                    if let Some(channel) = light_number(channels, name)? {
                        parsed[index] = channel;
                    }
                }
                indirect_lighting_boost = Some(parsed);
            }
        }
        let area_size = scope(light_field(edit, "renderModelInfo"))
            .and_then(|info| scope(light_field(info, "scale")))
            .and_then(|scale| vector(scale, [1.0; 3]))
            .map(|scale| [scale[1].abs(), scale[2].abs()])
            .unwrap_or([1.0; 2]);
        let scattering_defaults = ScatteringParameters::default();
        result.push(PlacedLight {
            id: definition.id.clone(),
            definition_name_hash: declaration_name_hash(definition.id.as_bytes()),
            culling,
            kind,
            position,
            rotation,
            orientation_authored,
            color,
            indirect_lighting_boost,
            back_reflection: Some(number("m_backReflection")?.unwrap_or(1.0)),
            specular_attenuation: number("m_specularAttn")?.unwrap_or(1.0),
            decay,
            // Constructor defaults apply only after authored/inherited overrides.
            distance_cutoff: number("m_DistanceCutoff")?.unwrap_or(15.0),
            distance_falloff: number("m_DistanceFalloff")?.unwrap_or(10.0),
            max_visible_range: number("m_MaxVisibleRange")?.unwrap_or(0.0),
            angular_cutoff: number("m_AngularCutoff")?.unwrap_or(70.0),
            angular_falloff: number("m_AngularFalloff")?.unwrap_or(10.0),
            area_size,
            area_texture: last("m_areaLightTexture")?.map(str::to_owned),
            area_diffusion: number("m_areaLightDiffusion")?.unwrap_or(0.95),
            area_projection_direction: [
                number("m_areaLightProjectionDirectionX")?.unwrap_or(0.0),
                number("m_areaLightProjectionDirectionY")?.unwrap_or(0.0),
            ],
            area_shadow_source_offset: [
                number("m_areaLightShadowSourceOffsetX")?.unwrap_or(0.0),
                number("m_areaLightShadowSourceOffsetY")?.unwrap_or(0.0),
            ],
            area_shadow_blur: number("m_areaLightShadowBlur")?.unwrap_or(0.5),
            area_shadow_hardening: number("m_areaLightShadowHardening")?.unwrap_or(0.5),
            area_shadow_range: number("m_areaLightShadowRange")?.unwrap_or(40.0),
            area_energy_conservative: flag("m_areaLightEnergyConservative"),
            no_shadows: last("m_NoShadows")? == Some("true"),
            // 87f310 clears bytes3cc..3cf;881640 maps these three authored
            // flags to the bits consumed by local shadow prepare/refresh.
            cast_volumetric_shadows: flag("m_castVolumetricShadows"),
            dont_alter_volumetric_dynamic_shadow: flag("m_dontAlterVolumetricDynaShadow"),
            scatter_only: flag("m_scatterOnly"),
            scattering: ScatteringParameters {
                value: number("m_scatterValue")?.unwrap_or(scattering_defaults.value),
                shape_scale: [
                    number("m_scatterShapeScaleX")?.unwrap_or(scattering_defaults.shape_scale[0]),
                    number("m_scatterShapeScaleY")?.unwrap_or(scattering_defaults.shape_scale[1]),
                ],
                origin_offset: number("m_originOffset")?
                    .unwrap_or(scattering_defaults.origin_offset),
                offset: number("m_scatterOffset")?.unwrap_or(scattering_defaults.offset),
                turbulence: number("m_scatterTurbulence")?
                    .unwrap_or(scattering_defaults.turbulence),
                second_canvas: flag("m_scatter2ndTurbulence"),
                custom_shape: flag("m_scatterCustomShape"),
            },
            scatter_only_with_particle: flag("m_scatterOnlyWithParticle"),
            shadow_near_plane: number("m_shadowNearPlane")?,
            spot_shadow_quality: last("m_spotShadowQuality")?.map(str::to_owned),
            visible: last("m_visible")? != Some("false"),
            preset,
            reflector_preset: last("m_reflectorPreset")?.map(str::to_owned),
        });
    }
    sources.retire(trace);
    Ok(result)
}

pub fn placed_models(document: &Document) -> Vec<PlacedModel> {
    placed_models_using(document, &HashMap::new(), false)
}

/// Include authored blueprint instances so their child meshes can be expanded
/// from the corresponding blueprint declaration by the asset loader.
pub fn render_placements(document: &Document) -> Vec<PlacedModel> {
    // arkCpntUmbraGate startup (1404cc8d0) enables the visibility gate and
    // calls its owner's Hide (vtable+0x80, 1408784b0). This is component
    // behavior, independent of the entity class, model or material name.
    // Keep the authored entity/model data available through placed_models;
    // these are the initial colour-render placements only.
    let hidden: HashSet<_> = component_bindings(document)
        .into_iter()
        .filter(|binding| binding.class == "cpntUmbraGate")
        .map(|binding| binding.entity_id)
        .collect();
    placed_models_using(document, &HashMap::new(), true)
        .into_iter()
        .filter(|placement| !hidden.contains(&placement.id))
        .collect()
}

/// Bind map-local component declarations to the entities that reference them.
/// This is necessary for physics: the visual model's entity is not itself the
/// whole rigid-body/constraint description in a Void `.entities` resource.
pub fn component_bindings(document: &Document) -> Vec<ComponentBinding> {
    let declarations: HashMap<&str, &str> = document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "component")
        .map(|definition| (definition.id.as_str(), definition.class.as_str()))
        .collect();
    let mut bindings = Vec::new();
    for entity in document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "entity")
    {
        let Some(edit) = scope(field(&entity.fields, "edit")) else {
            continue;
        };
        let Some(components) = scope(field(edit, "m_componentDecls")) else {
            continue;
        };
        for (key, value) in components {
            if !key.starts_with("item_add[") {
                continue;
            }
            let Value::Scope(item) = value else {
                continue;
            };
            let Some(Value::Atom(declaration)) = field(item, "mapComponentDecl") else {
                continue;
            };
            let declaration = declaration.trim_matches('"');
            let Some(&class) = declarations.get(declaration) else {
                continue;
            };
            bindings.push(ComponentBinding {
                entity_id: entity.id.clone(),
                declaration_id: declaration.to_owned(),
                class: class.to_owned(),
            });
        }
    }
    bindings
}

/// Enum tables initialized by FUN_141a10ca0 and FUN_141a10ea0.
pub fn rigid_body_shape_kind(name: &str) -> Option<u8> {
    [
        "PHYSICS_SHAPE_HKT",
        "PHYSICS_SHAPE_CONVEX",
        "PHYSICS_SHAPE_MESH",
        "PHYSICS_SHAPE_BOX",
        "PHYSICS_SHAPE_CONVEX_DECOMPOSITION",
    ]
    .iter()
    .position(|&value| value == name)
    .map(|index| index as u8)
}

pub fn rigid_body_behavior_kind(name: &str) -> Option<u8> {
    ["BEHAVIOR_STATIC", "BEHAVIOR_KEYFRAMED", "BEHAVIOR_DYNAMIC"]
        .iter()
        .position(|&value| value == name)
        .map(|index| index as u8)
}

/// Read every map-local rigid-body binding, including empty declarations.
/// FUN_140806eb0 defaults behavior to dynamic, shape to convex and materials to null.
/// `bindInfo`: 140752900 attaches the entity to `bindParent` (or that
/// parent's `bindToTag` joint) with its spawn transform made parent-local;
/// 140753c10 -> 1407506d0 then places it from the parent every frame.
#[derive(Clone, Debug, PartialEq)]
pub struct EntityBind {
    pub entity_id: String,
    pub parent: String,
    pub tag: Option<String>,
}

pub fn entity_binds(document: &Document) -> Vec<EntityBind> {
    let text = |fields: &[(String, Value)], key: &str| match field(fields, key) {
        Some(Value::Atom(value)) => {
            Some(value.trim_matches('"').to_owned()).filter(|v| !v.is_empty())
        }
        _ => None,
    };
    document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "entity")
        .filter_map(|definition| {
            let bind = scope(field(scope(field(&definition.fields, "edit"))?, "bindInfo"))?;
            Some(EntityBind {
                entity_id: definition.id.clone(),
                parent: text(bind, "bindParent")?,
                tag: text(bind, "bindToTag"),
            })
        })
        .collect()
}

/// Resolve authored managed entity pointers before attempting attachment.
/// 1417f3bf0 reflects bindParent as idManagedClassPtr<idEntity>; 140877370
/// calls 140875e80 only when 1406dc560 resolves that pointer. Deleted/null
/// targets therefore leave the child unbound. Preserve entity_binds as the
/// raw declaration view; all runtime attachment owners use this projection.
/// 1408a7d90/140143650 compare managed entity names ASCII-insensitively.
/// Lookup borrows document names and is discarded after preparation.
pub fn resolved_entity_binds(document: &Document) -> Vec<EntityBind> {
    #[derive(Clone, Copy)]
    struct Name<'a>(&'a str);
    impl PartialEq for Name<'_> {
        fn eq(&self, other: &Self) -> bool {
            self.0.eq_ignore_ascii_case(other.0)
        }
    }
    impl Eq for Name<'_> {}
    impl std::hash::Hash for Name<'_> {
        fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
            for byte in self.0.bytes() {
                state.write_u8(byte.to_ascii_lowercase());
            }
        }
    }
    let names: HashMap<_, _> = document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "entity")
        .map(|definition| (Name(definition.id.as_str()), definition.id.as_str()))
        .collect();
    entity_binds(document)
        .into_iter()
        .filter_map(|mut binding| {
            let parent = *names.get(&Name(&binding.parent))?;
            if binding.parent != parent {
                binding.parent = parent.to_owned();
            }
            Some(binding)
        })
        .collect()
}

pub fn rigid_body_settings(document: &Document) -> Vec<RigidBodySettings> {
    let declarations: HashMap<&str, &Definition> = document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "component" && definition.class == "cpntRigidBody")
        .map(|definition| (definition.id.as_str(), definition))
        .collect();
    component_bindings(document)
        .into_iter()
        .filter_map(|binding| {
            let definition = declarations.get(binding.declaration_id.as_str())?;
            let edit = scope(field(&definition.fields, "edit")).unwrap_or(&[]);
            let atom = |key| match field(edit, key) {
                Some(Value::Atom(value)) => Some(value.trim_matches('"').to_owned()),
                _ => None,
            };
            // Missing fields retain FUN_140806eb0 defaults; malformed authored values stay unknown.
            let number = |key, default| match atom(key) {
                Some(value) => value.parse().ok(),
                None => Some(default),
            };
            let mass_override = atom("m_MassOverride").and_then(|value| value.parse().ok());
            Some(RigidBodySettings {
                entity_id: binding.entity_id,
                declaration_id: binding.declaration_id,
                shape_type: Some(
                    atom("m_ShapeType").unwrap_or_else(|| "PHYSICS_SHAPE_CONVEX".into()),
                ),
                physics_behavior: Some(
                    atom("m_PhysicsBehavior").unwrap_or_else(|| "BEHAVIOR_DYNAMIC".into()),
                ),
                extra_hd_material: atom("m_materialForExtraHDcollision"),
                collision_layer: atom("m_CollisionLayer"),
                material: atom("m_MaterialOverride"),
                mass_override,
                descriptor_mass_override: mass_override.filter(|&mass| mass > 0.),
                density_override: atom("m_densityOverride").and_then(|value| value.parse().ok()),
                start_asleep: match atom("m_startAsleep") {
                    Some(value) => value.parse().ok(),
                    None => Some(true),
                },
                angular_damping: number("m_angularDamping", 0.0),
                wind_speed_factor: number("m_windSpeedFactor", 0.0),
                damage: atom("m_damage"),
                velocity_damage_threshold: number("m_velocityDamageThreshold", 0.1),
                velocity_damage_threshold_when_dropped: number(
                    "m_velocityDamageThresholdWhenDropped",
                    20.0,
                ),
                contact_impulse_max_damage: number("m_contactImpulseMaxDamage", 10.0),
                min_contact_impulse_for_damage: number("m_minContactImpulseForDamage", 10.0),
                max_contact_impulse_for_damage: number("m_maxContactImpulseForDamage", 100.0),
                lock_rotation: ["m_lockRotationX", "m_lockRotationY", "m_lockRotationZ"]
                    .map(|key| atom(key).as_deref() == Some("true")),
                collision: physics_material::collision_settings_fields(&definition.id, edit).ok(),
                can_touch_trigger: atom("m_canTouchTrigger").as_deref() == Some("true"),
            })
        })
        .collect()
}

pub fn constraint_links(document: &Document) -> Vec<ConstraintLink> {
    let declarations: HashMap<&str, &Definition> = document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "component" && definition.class == "cpntConstraint")
        .map(|definition| (definition.id.as_str(), definition))
        .collect();
    component_bindings(document)
        .into_iter()
        .filter_map(|binding| {
            let definition = declarations.get(binding.declaration_id.as_str())?;
            let edit = scope(field(&definition.fields, "edit"))?;
            let string = |key| match field(edit, key) {
                Some(Value::Atom(value)) => Some(value.trim_matches('"').to_owned()),
                _ => None,
            };
            let number = |key| string(key).and_then(|value| value.parse().ok());
            Some(ConstraintLink {
                entity_id: binding.entity_id,
                entity_a_id: string("m_entityA"),
                entity_b_id: string("m_entityB"),
                declaration_id: binding.declaration_id,
                joint_a_id: string("m_jointIdA"),
                joint_b_id: string("m_jointIdB"),
                disable_collision: string("m_disableCollision")
                    .and_then(|value| value.parse().ok()),
                linear_type: string("m_linearConstraintType"),
                linear_axis: string("m_linearAxis"),
                linear_min_length: number("m_linearMinLength"),
                linear_max_length: number("m_linearMaxLength"),
                angular_type: string("m_angularConstraintType"),
                angular_axis: string("m_angularAxis"),
                cone_angle_degrees: number("m_angularConeAngle"),
                angular_min_degrees: number("m_angularMinAngle"),
                angular_max_degrees: number("m_angularMaxAngle"),
                angular_friction: number("m_angularFriction"),
            })
        })
        .collect()
}

/// Add models supplied by inherited `entityDef` declarations where a placed
/// entity has no explicit model. The reader receives an archive resource path.
pub fn placed_models_with_inheritance(
    document: &Document,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<PlacedModel>, String> {
    let mut cache = HashMap::<String, Option<String>>::new();
    let mut inherited = HashMap::<String, String>::new();
    for definition in &document.definitions {
        if definition.kind != "entity" {
            continue;
        }
        let Some(edit) = scope(field(&definition.fields, "edit")) else {
            continue;
        };
        if scope(field(edit, "renderModelInfo"))
            .and_then(|info| field(info, "model"))
            .is_some()
        {
            continue;
        }
        let Some(Value::Atom(path)) = field(&definition.fields, "inherit") else {
            continue;
        };
        if let Some(model) = inherited_model(path.trim_matches('"'), 0, &mut cache, &mut read)? {
            inherited.insert(definition.id.clone(), model);
        }
    }
    Ok(placed_models_using(document, &inherited, false))
}

fn inherited_model(
    name: &str,
    depth: usize,
    cache: &mut HashMap<String, Option<String>>,
    read: &mut impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Option<String>, String> {
    if depth > 16 {
        return Err(format!("entityDef inheritance depth exceeds 16 at {name}"));
    }
    if let Some(cached) = cache.get(name) {
        return Ok(cached.clone());
    }
    let resource = format!("generated/decls/entitydef/{name}.decl");
    let Some(source) = read(&resource)? else {
        cache.insert(name.to_string(), None);
        return Ok(None);
    };
    let (parent, direct) =
        declaration_inheritance(&source).map_err(|error| format!("{resource}: {error}"))?;
    let model = if direct.is_some() {
        direct
    } else {
        match parent {
            Some(parent) => inherited_model(&parent, depth + 1, cache, read)?,
            _ => None,
        }
    };
    cache.insert(name.to_string(), model.clone());
    Ok(model)
}

/// Declaration bodies may contain brush/patch syntax rather than key-value
/// fields. Inspect only the two property paths needed for model inheritance.
fn declaration_inheritance(text: &str) -> Result<(Option<String>, Option<String>), String> {
    let mut lexer = Lexer {
        text,
        at: 0,
        map_quotes: false,
    };
    let mut scopes = Vec::<String>::new();
    let mut previous = None;
    let mut before_previous = None;
    let mut parent = None;
    let mut model = None;
    while let Some(token) = lexer.next()? {
        match token {
            Token::Open => {
                let name = match previous {
                    Some(Token::Atom(name)) => name,
                    Some(Token::Equals) => match before_previous {
                        Some(Token::Atom(name)) => name,
                        _ => "",
                    },
                    _ => "",
                };
                scopes.push(name.to_string());
            }
            Token::Close => {
                scopes.pop().ok_or("unbalanced declaration braces")?;
            }
            Token::Atom(value) if previous == Some(Token::Equals) => {
                let key = match before_previous {
                    Some(Token::Atom(key)) => key,
                    _ => "",
                };
                if scopes.len() == 1 && key == "inherit" {
                    parent = Some(value.trim_matches('"').to_string());
                } else if scopes.len() == 3
                    && scopes[1] == "edit"
                    && scopes[2] == "renderModelInfo"
                    && key == "model"
                {
                    model = Some(value.trim_matches('"').to_string());
                }
            }
            _ => {}
        }
        before_previous = previous;
        previous = Some(token);
    }
    if !scopes.is_empty() {
        return Err("unclosed declaration braces".into());
    }
    Ok((parent, model))
}

fn placed_models_using(
    document: &Document,
    inherited: &HashMap<String, String>,
    blueprints: bool,
) -> Vec<PlacedModel> {
    document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "entity" && !entity_hidden(definition))
        .filter_map(|definition| {
            placed_model_descriptor(
                definition,
                inherited.get(&definition.id).map(String::as_str),
                blueprints,
                false,
            )
        })
        .collect()
}

/// Authored visibility belongs to the entity, independently of its physical
/// resource descriptor. A hidden model can still own collision resources.
pub(crate) fn entity_hidden(definition: &Definition) -> bool {
    scope(field(&definition.fields, "edit"))
        .and_then(|edit| scope(field(edit, "flags")))
        .and_then(|flags| field(flags, "hide"))
        .is_some_and(|value| matches!(value, Value::Atom(flag) if flag == "true"))
}

/// Acquire just one entity's authored RenderModel descriptor.808ea0 reads
/// that model name/scale even when the entity produces no color projection.
/// No generic definition clone or whole-map model collection is retained.
pub(crate) fn model_descriptor(
    definition: &Definition,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Option<PlacedModel>, String> {
    let edit = scope(field(&definition.fields, "edit")).unwrap_or(&[]);
    let explicit = scope(field(edit, "renderModelInfo")).and_then(|info| field(info, "model"));
    let inherited = if explicit.is_none() {
        match field(&definition.fields, "inherit") {
            Some(Value::Atom(name)) => {
                inherited_model(name.trim_matches('"'), 0, &mut HashMap::new(), &mut read)?
            }
            _ => None,
        }
    } else {
        None
    };
    if matches!(explicit, Some(Value::Atom(path)) if path.trim_matches('"').is_empty() || path.trim_matches('"').eq_ignore_ascii_case("NULL"))
        || (explicit.is_none()
            && inherited
                .as_deref()
                .is_some_and(|path| path.is_empty() || path.eq_ignore_ascii_case("NULL")))
    {
        return Ok(None);
    }
    let descriptor = placed_model_descriptor(definition, inherited.as_deref(), true, true);
    if descriptor.is_none() && (explicit.is_some() || inherited.is_some()) {
        return Err(format!("{}: authored RenderModel descriptor is unsupported or incomplete: model={explicit:?}, inherited={inherited:?}", definition.id));
    }
    Ok(descriptor)
}

fn placed_model_descriptor(
    definition: &Definition,
    inherited: Option<&str>,
    blueprints: bool,
    map_models: bool,
) -> Option<PlacedModel> {
    if definition.kind != "entity" {
        return None;
    }
    let edit = scope(field(&definition.fields, "edit")).unwrap_or(&[]);
    let render_info = scope(field(edit, "renderModelInfo"));
    let model_path = match render_info.and_then(|info| field(info, "model")) {
        Some(Value::Atom(path)) => path.as_str(),
        _ => match inherited {
            Some(path) => path,
            None => return None,
        },
    };
    let model_path = model_path.trim_matches('"');
    let resource_path = if model_path.ends_with(".lwo$cpu") {
        //The installed source identity retains this literal modifier; the
        //compiled resource appends .bmodel instead of replacing .lwo$cpu.
        format!("generated/model/{model_path}.bmodel")
    } else if let Some(stem) = model_path.strip_suffix(".lwo") {
        format!("generated/model/{stem}.bmodel")
    } else if model_path.ends_with(".bmodel") {
        format!("generated/model/{model_path}")
    } else if blueprints && model_path.ends_with(".blueprint") {
        format!("generated/decls/blueprint/{model_path}.decl")
    } else if blueprints && model_path.ends_with(".md6") {
        format!(
            "generated/basemodel/{}.bmd6model",
            model_path.trim_end_matches(".md6")
        )
    } else if map_models
        && model_path.starts_with("maps/")
        && !model_path.rsplit('/').next()?.contains('.')
    {
        //Map-local volume models use their indexed BML name directly;
        //ordinary world draws already belong to the BWM projection.
        format!("{model_path}.bmodel")
    } else {
        return None;
    };
    //874c50 initializes origin/basis before authored fields are overlaid.
    //A model without an explicit spawnPosition still has that real frame;
    //use the same descriptor defaults as its physics/reference-frame owner.
    let frame = spawn_frame(definition).ok()?;
    let position = frame.position;
    let scale = render_info
        .and_then(|info| scope(field(info, "scale")))
        .and_then(|values| vector(values, [1.0; 3]))
        .unwrap_or([1.0; 3]);
    let rotation = frame.basis;
    let custom_materials = render_info
        .and_then(|info| scope(field(info, "m_customMaterials")))
        .map(|overrides| {
            let count = match field(overrides, "num") {
                Some(Value::Atom(value)) => value
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n <= 64)
                    .unwrap_or(0),
                _ => 0,
            };
            (0..count)
                .map(|index| match field(overrides, &format!("item[{index}]")) {
                    Some(Value::Atom(path))
                        if !path.trim_matches('"').is_empty()
                            && !path.trim_matches('"').eq_ignore_ascii_case("NULL") =>
                    {
                        Some(path.trim_matches('"').to_string())
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let max_visible_range = render_info
        .and_then(|info| field(info, "maxVisibleRange"))
        .and_then(|value| match value {
            Value::Atom(text) => text.strip_suffix('m').unwrap_or(text).parse::<f32>().ok(),
            _ => None,
        })
        .filter(|value| value.is_finite());
    Some(PlacedModel {
        id: definition.id.clone(),
        resource_path,
        position,
        scale,
        rotation,
        custom_materials,
        max_visible_range,
    })
}

/// Resolve map-local pickable components referenced by placed pickup entities.
/// Inherited components are intentionally not guessed here.
pub fn pickups(document: &Document) -> Vec<Pickup> {
    let mut components = HashMap::<&str, (String, u32)>::new();
    for definition in &document.definitions {
        if definition.kind != "component" || !definition.class.contains("Pickable") {
            continue;
        }
        let Some(edit) = scope(field(&definition.fields, "edit")) else {
            continue;
        };
        let Some(Value::Atom(item)) = field(edit, "m_inventoryItem") else {
            continue;
        };
        let quantity = match field(edit, "m_quantity") {
            Some(Value::Atom(text)) => text.parse::<u32>().ok(),
            None => Some(1),
            _ => None,
        };
        if let Some(quantity) = quantity {
            components.insert(
                &definition.id,
                (item.trim_matches('"').to_string(), quantity),
            );
        }
    }

    let mut result = Vec::new();
    for definition in &document.definitions {
        if definition.kind != "entity"
            || !matches!(field(&definition.fields, "class"), Some(Value::Atom(name)) if name.trim_matches('"') == "arkPickup")
        {
            continue;
        }
        let Some(edit) = scope(field(&definition.fields, "edit")) else {
            continue;
        };
        let Some(position) =
            scope(field(edit, "spawnPosition")).and_then(|values| vector(values, [0.0; 3]))
        else {
            continue;
        };
        let Some(decls) = scope(field(edit, "m_componentDecls")) else {
            continue;
        };
        for (_, value) in decls {
            let Some(entry) = scope(Some(value)) else {
                continue;
            };
            let Some(Value::Atom(component_id)) = field(entry, "mapComponentDecl") else {
                continue;
            };
            if let Some((item_path, quantity)) = components.get(component_id.trim_matches('"')) {
                result.push(Pickup {
                    entity_id: definition.id.clone(),
                    position,
                    item_path: item_path.clone(),
                    quantity: *quantity,
                });
                break;
            }
        }
    }
    result
}

/// Expand authored submodels through their parent's complete affine transform.
/// Pure source-reader entry; production batches use blueprint::Sources.
pub fn expand_blueprint(
    parent: &PlacedModel,
    declaration: &str,
) -> Result<Vec<PlacedModel>, String> {
    Ok(blueprint::Blueprint::parse(declaration)?.expand(parent))
}

pub fn player_start(document: &Document) -> Option<PlayerStart> {
    for definition in &document.definitions {
        let Some(Value::Atom(class)) = field(&definition.fields, "class") else {
            continue;
        };
        if class.trim_matches('"') != "idPlayerStart" {
            continue;
        }
        let edit = scope(field(&definition.fields, "edit"))?;
        let position = scope(field(edit, "spawnPosition"))?;
        let orientation = scope(field(edit, "spawnOrientation"));
        let first_row = orientation
            .and_then(|fields| scope(field(fields, "mat")))
            .and_then(|fields| scope(field(fields, "mat[0]")));
        let forward_xy = match first_row {
            Some(row) => [float(row, "x", 1.0)?, float(row, "y", 0.0)?],
            None => [1.0, 0.0],
        };
        return Some(PlayerStart {
            position: [
                float(position, "x", 0.0)?,
                float(position, "y", 0.0)?,
                float(position, "z", 0.0)?,
            ],
            forward_xy,
        });
    }
    None
}

pub(crate) mod rigid_body;

pub mod damage;
