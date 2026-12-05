//! Catalog-owned AnimSet declaration leases. 140247a40 resolves aliases on
//! the actual AnimSet; the model or Midnight group retains that declaration.
use std::sync::{Arc, Mutex, Weak};

use hashbrown::HashMap;

use crate::assets::archive::Catalog;

// Immutable declaration values do not need String's spare-capacity word.
// Keep the parser's transient type separate so forceLoad still runs before
// the corresponding alias is inserted.
struct StoredAlias {
    animation: Box<str>,
    _force_load: bool,
    _force_zero_speed: bool,
    movement: Option<std::num::NonZeroU32>,
    markers: Option<std::num::NonZeroU32>,
    sounds: Option<std::num::NonZeroU32>,
    effects: Option<std::num::NonZeroU32>,
}

pub(crate) struct AnimSet {
    pub(crate) path: String,
    aliases: HashMap<Box<str>, StoredAlias>,
    // 2462b0 retains generated movement in declaration order, separate from
    // the alias table. The alias holds only the index of its own record.
    movements: Box<[crate::edge_animation::AnimMovement]>,
    marker_groups: Box<[Box<[crate::edge_animation::AnimMarker]>]>,
    marker_error: Option<Box<str>>,
    sound_groups: Box<[Box<[super::animset_sounds::Sound]>]>,
    effect_groups: Box<[Box<[super::animset_effects::Effect]>]>,
    source_bytes: usize,
    // A composable digest is retained only for the existing rig diagnostic;
    // ordinary marker lookup reads its selected declaration lazily.
    source_crc: Option<flate2::Crc>,
}

impl AnimSet {
    pub(crate) fn effects(&self, name: &str) -> &[super::animset_effects::Effect] {
        self.aliases
            .get(name)
            .and_then(|alias| alias.effects)
            .and_then(|index| self.effect_groups.get(index.get() as usize - 1))
            .map_or(&[], |effects| effects.as_ref())
    }
    pub(crate) fn sounds(&self, name: &str) -> &[super::animset_sounds::Sound] {
        self.aliases
            .get(name)
            .and_then(|alias| alias.sounds)
            .and_then(|index| self.sound_groups.get(index.get() as usize - 1))
            .map_or(&[], |sounds| sounds.as_ref())
    }
    pub(crate) fn alias(&self, name: &str) -> Option<&str> {
        self.aliases.get(name).map(|alias| alias.animation.as_ref())
    }
    pub(crate) fn movement(&self, name: &str) -> Option<crate::edge_animation::AnimMovement> {
        let index = self.aliases.get(name)?.movement?.get() as usize - 1;
        self.movements.get(index).copied()
    }
    pub(crate) fn markers(&self, name: &str) -> Result<&[crate::edge_animation::AnimMarker], &str> {
        if let Some(error) = &self.marker_error {
            return Err(error);
        }
        let index = self
            .aliases
            .get(name)
            .and_then(|alias| alias.markers)
            .map(|index| index.get() as usize - 1);
        Ok(index
            .and_then(|index| self.marker_groups.get(index))
            .map_or(&[][..], |markers| markers.as_ref()))
    }
    pub(super) fn source_bytes(&self) -> usize {
        self.source_bytes
    }
    pub(super) fn source_crc(&self) -> Option<&flate2::Crc> {
        self.source_crc.as_ref()
    }
}

#[derive(Default)]
struct Entry {
    weak: Weak<AnimSet>,
    // Editable and diagnostic acquisitions can coexist with older actors.
    previous: Vec<Weak<AnimSet>>,
    // None denotes the pre-existing host weak-cache policy. Scoped records
    // change marker only at explicit preload/bootstrap producers.
    marker: Option<u8>,
    /// Host demand decoding preserves the phase of 0661e0's eager parse.
    preload_context: Option<crate::edge_animation::CreationContext>,
    // Deferred construction belongs to the bootstrap phase even when a
    // subsequent map preload explicitly changes this header's marker to 1.
    bootstrap_phase: bool,
}
#[derive(Default)]
pub(crate) struct Registry {
    entries: HashMap<String, Arc<Mutex<Entry>>>,
}

impl Registry {
    /// Apply an exact source marker sweep. Live declaration leases remain
    /// owned by their consumers under this host's weak-cache policy.
    pub(crate) fn release_scoped(
        &mut self,
        catalog: &Catalog,
        marker: crate::edge_animation::PurgeMarker,
    ) {
        self.release_marker(catalog, marker as u8, false);
    }

    /// Level owners have dropped; keep identities still held by live
    /// consumers, and forget only dead weak entries.
    pub(crate) fn release_level(&mut self, catalog: &Catalog) {
        self.release_marker(catalog, 0, true);
    }

    fn release_marker(&mut self, catalog: &Catalog, marker: u8, include_host_weak: bool) {
        self.entries.retain(|path, entry| {
            // An acquisition owns the header before archive IO starts. Do not
            // retire its just-recorded read while parsing is still in flight.
            if Arc::strong_count(entry) > 1 {
                return true;
            }
            let mut entry = entry.lock().unwrap_or_else(|error| error.into_inner());
            if entry.marker != Some(marker) && !(include_host_weak && entry.marker.is_none()) {
                return true;
            }
            entry
                .previous
                .retain(|generation| generation.strong_count() != 0);
            if entry.weak.strong_count() != 0 || !entry.previous.is_empty() {
                return true;
            }
            if let Some(kind) = catalog.kind(path) {
                crate::loading::forget(catalog.identity(), kind, path);
            }
            false
        });
    }

    /// Catalog is retiring; drop lookup allocations before reporting.
    pub(crate) fn release_session(&mut self) {
        drop(std::mem::take(&mut self.entries));
    }
}

/// The caller supplies the marker from the actual resource purge boundary.
pub(crate) fn release_scoped(catalog: &Catalog, marker: crate::edge_animation::PurgeMarker) {
    catalog
        .animset_declarations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .release_scoped(catalog, marker);
}

/// Register the declaration header without parsing it, preserving the
/// original creation marker unless the selected-kind pass explicitly writes 1.
pub(crate) fn register_lazy_preload(
    catalog: &Catalog,
    path: &str,
    context: crate::edge_animation::CreationContext,
    persistent_kind: bool,
) -> Result<(), String> {
    let context = if persistent_kind {
        crate::edge_animation::CreationContext::PersistentHeap
    } else {
        context
    };
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let mut registry = catalog
        .animset_declarations
        .lock()
        .map_err(|_| "AnimSet declaration owner is poisoned")?;
    let _tag = cfg!(feature = "debug_allocations")
        .then(|| crate::platform::allocation_tags::tag("animset-owner"));
    let header = registry.entries.entry(path).or_insert_with(|| {
        Arc::new(Mutex::new(Entry {
            marker: Some(context as u8),
            preload_context: Some(context),
            ..Entry::default()
        }))
    });
    if persistent_kind {
        header
            .lock()
            .map_err(|_| "AnimSet declaration record is poisoned")?
            .marker = Some(1);
    }
    Ok(())
}

/// 060b60 promotes unloaded and loaded bootstrap headers alike (040490).
pub(crate) fn promote_bootstrap_records(catalog: &Catalog) -> Result<(), String> {
    let registry = catalog
        .animset_declarations
        .lock()
        .map_err(|_| "AnimSet declaration owner is poisoned")?;
    for header in registry.entries.values() {
        let mut entry = header
            .lock()
            .map_err(|_| "AnimSet declaration record is poisoned")?;
        entry.marker = Some(2);
        entry.bootstrap_phase = true;
    }
    Ok(())
}

/// The source declaration loader supplies the actual allocator context for
/// any force-loaded child clip. Reusing a live declaration does not reload it.
pub(crate) fn acquire_in_context(
    catalog: &Catalog,
    path: &str,
    context: crate::edge_animation::CreationContext,
) -> Result<Arc<AnimSet>, String> {
    acquire_inner(catalog, path, Some(context))
}

fn acquire_inner(
    catalog: &Catalog,
    path: &str,
    context: Option<crate::edge_animation::CreationContext>,
) -> Result<Arc<AnimSet>, String> {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let mutable = catalog.has_overlay_file(&path);
    let header = {
        let mut registry = catalog
            .animset_declarations
            .lock()
            .map_err(|_| "AnimSet declaration owner is poisoned")?;
        let _tag = cfg!(feature = "debug_allocations")
            .then(|| crate::platform::allocation_tags::tag("animset-owner"));
        let header = if let Some(header) = registry.entries.get(&path) {
            header.clone()
        } else {
            let header = Arc::new(Mutex::new(Entry {
                marker: context.map(|context| context as u8),
                ..Entry::default()
            }));
            registry.entries.insert(path.clone(), header.clone());
            header
        };
        header
    };
    // Parsing can force-load Edge clips, but does not request another AnimSet.
    // Serialize one declaration, never the whole class, across that work.
    let mut entry = header
        .lock()
        .map_err(|_| "AnimSet resource record is poisoned")?;
    let context = entry.preload_context.or(context);
    let completed_bootstrap = entry.preload_context.is_some() && entry.bootstrap_phase;
    if !mutable {
        if let Some(set) = entry.weak.upgrade() {
            return Ok(set);
        }
    }
    let bytes = catalog
        .read(&path)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{path} is absent"))?;
    let source = crate::entities::owned_declaration_text(bytes);
    let mut aliases = HashMap::new();
    let mut movements = Vec::new();
    let mut marker_groups = Vec::new();
    let mut marker_error = None;
    let mut sound_groups = Vec::new();
    let mut effect_groups = Vec::new();
    let parsed = {
        let _tag = cfg!(feature = "debug_allocations")
            .then(|| crate::platform::allocation_tags::tag("animset-owner"));
        let tokens = crate::entities::declaration_lexemes(&source)?;
        crate::edge_animation::visit_animset_alias_tokens(&tokens, |name, alias| {
            if alias.force_load {
                let path = crate::edge_animation::resource_path(&alias.animation)
                    .ok_or_else(|| format!("invalid forced animation {}", alias.animation))?;
                let _tag = cfg!(feature = "debug_allocations")
                    .then(|| crate::platform::allocation_tags::tag("animation-force-load"));
                match context {
                    Some(context) => {
                        crate::edge_animation::force_load_in_context(catalog, &path, context)?
                    }
                    None => crate::edge_animation::force_load(
                        catalog,
                        &path,
                        crate::edge_animation::ResourceScope::Level,
                    )?,
                }
                // Host deferred initialization: native 257390 ran before
                // bootstrap 060b60. Its eventual forced children belong to
                // that completed phase, even when payload demand comes later.
                if completed_bootstrap {
                    crate::edge_animation::promote_existing_bootstrap(catalog, &path)?;
                }
            }
            aliases.insert(
                name.into_boxed_str(),
                StoredAlias {
                    animation: alias.animation.into_boxed_str(),
                    _force_load: alias.force_load,
                    _force_zero_speed: alias.force_zero_speed,
                    movement: alias.movement,
                    markers: None,
                    sounds: None,
                    effects: None,
                },
            );
            Ok(())
        })?;
        movements.reserve_exact(tokens.iter().filter(|token| **token == "aliasRef").count());
        crate::edge_animation::visit_animset_movement(&tokens, |name, movement| {
            let alias = aliases
                .get_mut(name)
                .ok_or_else(|| format!("generated movement references absent alias {name}"))?;
            if alias.movement.is_some() {
                return Err(format!("duplicate generated movement for alias {name}"));
            }
            let index = u32::try_from(movements.len())
                .ok()
                .and_then(|value| value.checked_add(1))
                .and_then(std::num::NonZeroU32::new)
                .ok_or("too many generated movement records")?;
            alias.movement = Some(index);
            movements.push(movement);
            Ok(())
        })?;
        let mut by_animation: HashMap<String, Vec<crate::edge_animation::AnimMarker>> =
            HashMap::new();
        if let Err(error) =
            crate::edge_animation::visit_animset_markers(&tokens, |animation, markers| {
                by_animation
                    .entry(animation.replace('\\', "/").to_ascii_lowercase())
                    .or_default()
                    .extend(markers);
                Ok(())
            })
        {
            marker_error = Some(error.into_boxed_str());
        } else {
            for (animation, markers) in by_animation {
                let matching = |alias: &StoredAlias| {
                    alias
                        .animation
                        .replace('\\', "/")
                        .eq_ignore_ascii_case(&animation)
                };
                if !aliases.values().any(|alias| matching(alias)) {
                    continue;
                }
                let index = u32::try_from(marker_groups.len())
                    .ok()
                    .and_then(|value| value.checked_add(1))
                    .and_then(std::num::NonZeroU32::new)
                    .ok_or("too many animation marker groups")?;
                for alias in aliases.values_mut().filter(|alias| matching(alias)) {
                    alias.markers = Some(index);
                }
                marker_groups.push(markers.into_boxed_slice());
            }
        }
        super::animset_sounds::read(catalog, &tokens, |animation, sounds, effects| {
            let matching = |alias: &StoredAlias| {
                alias
                    .animation
                    .replace('\\', "/")
                    .eq_ignore_ascii_case(animation)
            };
            if aliases.values().any(|alias| matching(alias)) {
                if !sounds.is_empty() {
                    let index = u32::try_from(sound_groups.len())
                        .ok()
                        .and_then(|value| value.checked_add(1))
                        .and_then(std::num::NonZeroU32::new)
                        .ok_or("too many animation sound groups")?;
                    for alias in aliases.values_mut().filter(|alias| matching(alias)) {
                        alias.sounds = Some(index);
                    }
                    sound_groups.push(sounds.into_boxed_slice());
                }
                if !effects.is_empty() {
                    let index = u32::try_from(effect_groups.len())
                        .ok()
                        .and_then(|value| value.checked_add(1))
                        .and_then(std::num::NonZeroU32::new)
                        .ok_or("too many animation FX groups")?;
                    for alias in aliases.values_mut().filter(|alias| matching(alias)) {
                        alias.effects = Some(index);
                    }
                    effect_groups.push(effects.into_boxed_slice());
                }
            }
            Ok(())
        })?;
        Ok::<(), String>(())
    };
    parsed.map_err(|error| format!("{path}: {error}"))?;
    let trace_signature = crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1");
    let source_crc = trace_signature.then(|| {
        let mut crc = flate2::Crc::new();
        crc.update(source.as_bytes());
        crc
    });
    let set = {
        let _tag = cfg!(feature = "debug_allocations")
            .then(|| crate::platform::allocation_tags::tag("animset-owner"));
        Arc::new(AnimSet {
            path: path.clone(),
            aliases,
            movements: movements.into_boxed_slice(),
            marker_groups: marker_groups.into_boxed_slice(),
            marker_error,
            sound_groups: sound_groups.into_boxed_slice(),
            effect_groups: effect_groups.into_boxed_slice(),
            source_bytes: source.len(),
            source_crc,
        })
    };
    let previous = std::mem::replace(&mut entry.weak, Arc::downgrade(&set));
    let _tag = cfg!(feature = "debug_allocations")
        .then(|| crate::platform::allocation_tags::tag("animset-owner"));
    entry
        .previous
        .retain(|generation| generation.strong_count() != 0);
    if previous.strong_count() != 0 {
        entry.previous.push(previous);
    }
    Ok(set)
}
