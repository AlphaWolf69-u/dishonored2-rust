//! The resources a map loads before play (`ResourceManager.cpp`).
//!
//! `FUN_1400661e0` runs for `init`, `common` and the map, in that order, and
//! selects entries of `generated/buildGame/<name>.mapResources` using their
//! layer masks, registers eligible headers, then loads them by type and name
//! (`thunk_FUN_1400607f0`); an image's LoadResourceInternal
//! (`1402ea140 -> 1402e9ff0`) uploads its base mip chain then. The file holds
//! a big-endian header (the entry count at +8) and 28-byte entries whose
//! first big-endian word is a resource id. Ids number the records of the
//! index of the archive that holds the `.mapResources` file's bytes; a localized decl
//! has one record per language under the same id.
use super::archive::index::{self, IndexEntry};
use super::archive::Catalog;
use hashbrown::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

type Result<T> = std::result::Result<T, String>;

type ListKey = (PathBuf, String, String);
type CachedLevel = Weak<LevelList>;

/// Init/common descriptors belong to the catalog. A combined list normally
/// survives only while an acquisition or publication consumer holds it.
#[derive(Default)]
pub(crate) struct ManifestCache {
    sources: Mutex<HashMap<ListKey, Arc<SourceList>>>,
    levels: Mutex<HashMap<ListKey, CachedLevel>>,
}

impl ManifestCache {
    pub(crate) fn entry_count(&mut self) -> usize {
        self.sources
            .get_mut()
            .unwrap_or_else(|error| error.into_inner())
            .len()
            + self
                .levels
                .get_mut()
                .unwrap_or_else(|error| error.into_inner())
                .len()
    }
}

fn manifest_cache(catalog: &Catalog) -> &ManifestCache {
    catalog.manifests.get_or_init(Default::default)
}

const HEADER: usize = 12;
const ENTRY: usize = 28;

/// 0661e0 uses the same declaration-family admission for primary/reuse
/// records, masks, and HeaderSelection publication. Keep these stages in
/// agreement as each real class owner joins the existing preload pass.
fn preload_declaration_kind(kind: &str) -> bool {
    if kind.eq_ignore_ascii_case("ruleHandler") {
        return true;
    }
    kind.eq_ignore_ascii_case("damage")
        || kind.eq_ignore_ascii_case("gameflowManager")
        || crate::assets::speech::is_kind(kind)
        || kind.eq_ignore_ascii_case("anim")
        || kind.eq_ignore_ascii_case("animset")
        || kind.eq_ignore_ascii_case("md6def")
        || kind.eq_ignore_ascii_case("inventoryLoadout")
        || kind.eq_ignore_ascii_case("inventoryItemCollection")
        || kind.eq_ignore_ascii_case("pblock")
        || kind.eq_ignore_ascii_case("inventoryitem")
        || kind.eq_ignore_ascii_case("particledt")
        || kind.eq_ignore_ascii_case("staticParticleModel")
        || kind.eq_ignore_ascii_case("kiscule")
        || kind.eq_ignore_ascii_case("soundevent")
        || kind.eq_ignore_ascii_case("soundauxbus")
        || kind.eq_ignore_ascii_case("soundrtpc")
        || kind.eq_ignore_ascii_case("gamesoundproperties")
        || kind.eq_ignore_ascii_case("arkCloth")
        || kind.eq_ignore_ascii_case("massprops")
        || kind.eq_ignore_ascii_case("physSystem")
        || kind.eq_ignore_ascii_case("physhape")
        || kind.eq_ignore_ascii_case("cpntFaction")
        || kind.eq_ignore_ascii_case("ragdoll")
        || kind.eq_ignore_ascii_case("physicsMaterial")
        || kind.eq_ignore_ascii_case("midnightScene")
        || kind.eq_ignore_ascii_case("decal")
        || kind.eq_ignore_ascii_case("fade")
        || kind.eq_ignore_ascii_case("fx")
        || kind.eq_ignore_ascii_case("difficultyManager")
        || kind.eq_ignore_ascii_case("difficultyPreset")
}

/// One resource of a load list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub kind: String,
    pub path: String,
}

/// Compact references into the existing resource list, in container-header
/// order. Masks belong to the authored mapResources entries, not the archive
/// index; repeated requests for the same ID select the union of their layers.
#[derive(Clone)]
pub(crate) struct HeaderSelection {
    pub(crate) resource: u32,
    pub(crate) mask: [u8; 24],
    pub(crate) flags: u16,
}

struct SourceList {
    catalog_identity: u64,
    /// Mounted primary header table, not the archive storing manifest bytes.
    header_container: u16,
    resources: std::sync::Arc<Vec<Resource>>,
    headers: Vec<HeaderSelection>,
    reuse: std::sync::OnceLock<Result<Option<ReuseSelection>>>,
    reuse_path: Option<String>,
    language: Box<str>,
}

struct ReuseSelection {
    // Only paths absent from the primary section need their own retained value.
    additional: Vec<Resource>,
    headers: Vec<ReuseHeader>,
}

struct ReuseHeader {
    primary: bool,
    selection: HeaderSelection,
}

pub(crate) fn descriptor_bytes(list: &Vec<Resource>) -> usize {
    list.capacity() * std::mem::size_of::<Resource>()
        + list
            .iter()
            .map(|resource| resource.kind.capacity() + resource.path.capacity())
            .sum::<usize>()
}

/// The ids of a `.mapResources` file, in load order.
pub fn ids(bytes: &[u8]) -> Result<Vec<u32>> {
    let count = bytes
        .get(8..HEADER)
        .ok_or("map resources header is truncated")?;
    let count = u32::from_be_bytes(count.try_into().unwrap()) as usize;
    if bytes.len() != HEADER + count * ENTRY {
        return Err(format!(
            "map resources hold {} bytes for {count} entries",
            bytes.len()
        ));
    }
    Ok((0..count)
        .map(|i| u32::from_be_bytes(bytes[HEADER + i * ENTRY..][..4].try_into().unwrap()))
        .collect())
}

/// The load list of `name` (`init`, `common` or a map path such as
/// `campaign/edge_of_the_world/eotw_p_lowchaos`) for `language`.
pub fn load_list(
    base: &Path,
    catalog: &Catalog,
    name: &str,
    language: &str,
) -> Result<Vec<Resource>> {
    let source = load_source_list(base, catalog, name, language)?;
    std::sync::Arc::try_unwrap(source.resources)
        .map_err(|_| "new manifest resource list is shared".into())
}

fn load_source_list(
    base: &Path,
    catalog: &Catalog,
    name: &str,
    language: &str,
) -> Result<SourceList> {
    let manifest = format!(
        "generated/buildgame/{}.mapresources",
        name.to_ascii_lowercase()
    );
    let mut source = load_manifest(base, catalog, &manifest, language, false)?;
    if source.header_container != 0 {
        source.reuse_path = Some(format!(
            "generated/buildgame/{}.maprscreusechunk0",
            name.to_ascii_lowercase()
        ));
    }
    Ok(source)
}

fn load_reuse(
    base: &Path,
    catalog: &Catalog,
    source: &SourceList,
) -> Result<Option<ReuseSelection>> {
    if let Some(reuse_path) = source
        .reuse_path
        .as_deref()
        .filter(|path| catalog.resource_container(path).is_some())
    {
        let reuse = load_manifest(base, catalog, reuse_path, &source.language, true)?;
        return combine_reuse(source, reuse).map(Some);
    }
    Ok(None)
}

fn combine_reuse(source: &SourceList, reuse: SourceList) -> Result<ReuseSelection> {
    let primary_paths: HashMap<(&str, &str), u32> = source
        .resources
        .iter()
        .enumerate()
        .map(|(index, resource)| {
            (
                (resource.kind.as_str(), resource.path.as_str()),
                index as u32,
            )
        })
        .collect();
    let mut additional = Vec::new();
    let mut additional_paths: HashMap<(&str, &str), u32> = HashMap::new();
    let mut headers = Vec::with_capacity(reuse.headers.len());
    for mut header in reuse.headers {
        let resource = reuse
            .resources
            .get(header.resource as usize)
            .ok_or("reuse header identity is absent")?;
        let (is_primary, index) = if let Some(index) =
            primary_paths.get(&(resource.kind.as_str(), resource.path.as_str()))
        {
            (true, *index)
        } else if let Some(index) =
            additional_paths.get(&(resource.kind.as_str(), resource.path.as_str()))
        {
            (false, *index)
        } else {
            let index =
                u32::try_from(additional.len()).map_err(|_| "reuse resource list is too large")?;
            additional_paths.insert((resource.kind.as_str(), resource.path.as_str()), index);
            additional.push(resource.clone());
            (false, index)
        };
        header.resource = index;
        headers.push(ReuseHeader {
            primary: is_primary,
            selection: header,
        });
    }
    drop(primary_paths);
    Ok(ReuseSelection {
        additional,
        headers,
    })
}

fn load_manifest(
    base: &Path,
    catalog: &Catalog,
    manifest: &str,
    language: &str,
    headers_only: bool,
) -> Result<SourceList> {
    // The manifest's record in the patched index names the archive holding
    // its bytes; the ids are that archive's index numbering (an unchanged
    // manifest keeps the base numbering, which the patch index renumbers).
    let (group, slot) = catalog
        .resource_container(&manifest)
        .ok_or_else(|| format!("{manifest} is not indexed"))?;
    let bytes = catalog
        .read(&manifest)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{manifest} is missing"))?;
    let requested = ids(&bytes)?;
    let wanted: HashSet<_> = requested.iter().copied().collect();
    let mut records: HashMap<u32, Vec<(u32, IndexEntry)>> = HashMap::new();
    let path = index::slot_index_path(base, group, slot).map_err(|e| e.to_string())?;
    let mut ordinal = 0u32;
    index::visit_file_ids(&path, group, &wanted, |r| {
        if !headers_only || preload_declaration_kind(&r.kind) {
            records.entry(r.id).or_default().push((ordinal, r));
        }
        ordinal += 1;
    })
    .map_err(|e| e.to_string())?;
    materialize_manifest(
        catalog,
        manifest,
        language,
        headers_only,
        &bytes,
        &requested,
        &records,
    )
}

/// Read each actual container index once for a batch of manifest selections.
/// The temporary table is shared only while the immutable section owners are
/// constructed; it is not a session-level resource or path cache.
fn load_manifest_batch(
    base: &Path,
    catalog: &Catalog,
    language: &str,
    manifests: &[(String, bool)],
) -> Result<Vec<SourceList>> {
    struct Input {
        manifest: String,
        headers_only: bool,
        bytes: Vec<u8>,
        ids: Vec<u32>,
        key: (std::path::PathBuf, u8),
    }
    #[derive(Default)]
    struct Selection {
        ids: HashSet<u32>,
        full_ids: HashSet<u32>,
        records: HashMap<u32, Vec<(u32, IndexEntry)>>,
    }
    let mut inputs = Vec::with_capacity(manifests.len());
    let mut selections: HashMap<(std::path::PathBuf, u8), Selection> = HashMap::new();
    for (manifest, headers_only) in manifests {
        let (group, slot) = catalog
            .resource_container(manifest)
            .ok_or_else(|| format!("{manifest} is not indexed"))?;
        let bytes = catalog
            .read(manifest)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("{manifest} is missing"))?;
        let ids = ids(&bytes)?;
        let key = (
            index::slot_index_path(base, group, slot).map_err(|error| error.to_string())?,
            group,
        );
        let selection = selections.entry(key.clone()).or_default();
        selection.ids.extend(ids.iter().copied());
        if !*headers_only {
            selection.full_ids.extend(ids.iter().copied());
        }
        inputs.push(Input {
            manifest: manifest.clone(),
            headers_only: *headers_only,
            bytes,
            ids,
            key,
        });
    }
    for ((path, group), selection) in &mut selections {
        let mut ordinal = 0u32;
        let full_ids = &selection.full_ids;
        let records = &mut selection.records;
        index::visit_file_ids(path, *group, &selection.ids, |record| {
            if full_ids.contains(&record.id) || preload_declaration_kind(&record.kind) {
                records
                    .entry(record.id)
                    .or_default()
                    .push((ordinal, record));
            }
            ordinal += 1;
        })
        .map_err(|error| error.to_string())?;
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!("MEMORY grouped manifest index: path={} requested_ids={} full_ids={} selected_records={} retained_records={}",
                path.display(), selection.ids.len(), selection.full_ids.len(), ordinal,
                selection.records.values().map(Vec::len).sum::<usize>());
        }
    }
    inputs
        .into_iter()
        .map(|input| {
            let selection = selections
                .get(&input.key)
                .ok_or("manifest index selection is absent")?;
            materialize_manifest(
                catalog,
                &input.manifest,
                language,
                input.headers_only,
                &input.bytes,
                &input.ids,
                &selection.records,
            )
        })
        .collect()
}

/// Materialize against a caller-owned index selection. Several manifests in
/// the same container can share this borrowed record table and one scan.
fn materialize_manifest(
    catalog: &Catalog,
    manifest: &str,
    language: &str,
    headers_only: bool,
    bytes: &[u8],
    requested: &[u32],
    records: &HashMap<u32, Vec<(u32, IndexEntry)>>,
) -> Result<SourceList> {
    let mut masks: HashMap<u32, [u8; 24]> = HashMap::new();
    for (index, id) in requested.iter().copied().enumerate() {
        if !records.get(&id).is_some_and(|entries| {
            entries
                .iter()
                .any(|(_, entry)| preload_declaration_kind(&entry.kind))
        }) {
            continue;
        }
        let mask = &bytes[HEADER + index * ENTRY + 4..HEADER + (index + 1) * ENTRY];
        let combined = masks.entry(id).or_insert([0; 24]);
        for (destination, source) in combined.iter_mut().zip(mask) {
            *destination |= *source;
        }
    }
    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
        eprintln!("MEMORY manifest metadata: manifest={manifest} discovery_scans=0 requested_entries={} index_selection_ids={} index_selection_records={}",
            requested.len(), records.len(), records.values().map(Vec::len).sum::<usize>());
    }
    let localized = format!("/localized/{language}/");
    let mut list = Vec::new();
    let mut headers = Vec::new();
    let mut missing = Vec::new();
    for &id in requested {
        // The patched `common` list names one id (2789) its index lacks.
        let Some(entries) = records.get(&id) else {
            if !headers_only {
                missing.push(id);
            }
            continue;
        };
        let eligible: Vec<&(u32, IndexEntry)> = entries
            .iter()
            .filter(|(_, entry)| !headers_only || preload_declaration_kind(&entry.kind))
            .collect();
        let chosen: Vec<&(u32, IndexEntry)> =
            if eligible.iter().any(|(_, e)| e.path.contains("/localized/")) {
                eligible
                    .into_iter()
                    .filter(|(_, e)| e.path.contains(&localized))
                    .collect()
            } else {
                eligible
            };
        for (ordinal, e) in chosen {
            let mut path = e.path.clone();
            path.make_ascii_lowercase();
            if path.contains('\\') {
                path = path.replace('\\', "/");
            }
            if preload_declaration_kind(&e.kind) {
                let resource =
                    u32::try_from(list.len()).map_err(|_| "manifest resource list is too large")?;
                headers.push((
                    *ordinal,
                    HeaderSelection {
                        resource,
                        mask: masks[&id],
                        flags: e.flags,
                    },
                ));
            }
            list.push(Resource {
                kind: e.kind.clone(),
                path,
            });
        }
    }
    if !missing.is_empty() {
        eprintln!("{manifest}: ids without an index record: {missing:?}");
    }
    headers.sort_unstable_by_key(|(ordinal, _)| *ordinal);
    headers.dedup_by_key(|(ordinal, _)| *ordinal);
    let headers: Vec<HeaderSelection> = headers.into_iter().map(|(_, header)| header).collect();
    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
        eprintln!("MEMORY manifest header selection: manifest={manifest} headers={} capacity={} retained_bytes={}",
            headers.len(), headers.capacity(), headers.capacity() * std::mem::size_of::<HeaderSelection>());
    }
    let header_container = catalog
        .resource_header_container(manifest)?
        .ok_or_else(|| format!("manifest has no primary header container: {manifest}"))?;
    Ok(SourceList {
        catalog_identity: catalog.identity(),
        header_container,
        resources: std::sync::Arc::new(list),
        headers,
        reuse: std::sync::OnceLock::new(),
        reuse_path: None,
        language: language.into(),
    })
}

/// The map's load lists in load order: `init`, `common`, then the map.
pub fn level_load_list(
    base: &Path,
    catalog: &Catalog,
    map: &str,
    language: &str,
) -> Result<Vec<Resource>> {
    let mut list = Vec::new();
    for name in ["init", "common", map] {
        list.extend(acquire_list(base, catalog, name, language)?.iter().cloned());
    }
    Ok(list)
}

/// Bootstrap manifests are shared for the session. A map's temporary request
/// table belongs to acquisition (1400661e0), not the registered resources.
pub fn acquire_list(
    base: &Path,
    catalog: &Catalog,
    name: &str,
    language: &str,
) -> Result<std::sync::Arc<Vec<Resource>>> {
    Ok(acquire_source_list(base, catalog, name, language)?
        .resources
        .clone())
}

fn acquire_source_list(
    base: &Path,
    catalog: &Catalog,
    name: &str,
    language: &str,
) -> Result<std::sync::Arc<SourceList>> {
    let normalized = name.to_ascii_lowercase();
    // A loose manifest can change without changing the catalog snapshot.
    let manifest = format!("generated/buildgame/{normalized}.mapresources");
    let reuse_manifest = format!("generated/buildgame/{normalized}.maprscreusechunk0");
    if catalog.has_overlay_file(&manifest) || catalog.has_overlay_file(&reuse_manifest) {
        return Ok(std::sync::Arc::new(load_source_list(
            base, catalog, name, language,
        )?));
    }
    let key = (base.to_owned(), normalized, language.to_ascii_lowercase());
    let mut lists = manifest_cache(catalog).sources.lock().unwrap();
    if let Some(list) = lists.get(&key) {
        return Ok(list.clone());
    }
    let list = std::sync::Arc::new(load_source_list(base, catalog, name, language)?);
    if matches!(name, "init" | "common") {
        lists.insert(key, list.clone());
    }
    Ok(list)
}

/// Three immutable request lists in authored load order. Common and init
/// descriptors remain owned by their session caches; this view owns only the
/// section leases and the level list, not a second copy of their strings.
pub struct LevelList {
    sections: [std::sync::Arc<SourceList>; 3],
}
impl Default for LevelList {
    fn default() -> Self {
        let empty = std::sync::Arc::new(SourceList {
            catalog_identity: 0,
            header_container: 0,
            resources: std::sync::Arc::new(Vec::new()),
            headers: Vec::new(),
            reuse: std::sync::OnceLock::new(),
            reuse_path: None,
            language: "".into(),
        });
        Self {
            sections: [empty.clone(), empty.clone(), empty],
        }
    }
}
impl LevelList {
    /// 0661e0 registers init/common before the map; 040490 then promotes
    /// existing bootstrap identities through 060b60. Host: payloads retain
    /// demand loading instead of eagerly decoding unused animation resources.
    /// Installed lists have no named/default layers and only the global bit.
    pub(crate) fn register_preload_headers(
        &self,
        catalog: &Catalog,
        map: &str,
        persistent_heap: bool,
    ) -> Result<usize> {
        let context = crate::edge_animation::CreationContext::Level;
        let bootstrap = catalog
            .preload_bootstrap
            .get_or_init(|| {
                let mut count = 0;
                for section in 0..2 {
                    count += self
                        .register_declaration_headers(catalog, section, &[0; 24], context, false)?;
                }
                crate::edge_animation::residency::promote_bootstrap_records(catalog)?;
                crate::assets::animation_rig::animset::promote_bootstrap_records(catalog)?;
                crate::assets::animation_rig::declaration::promote_bootstrap_records(catalog)?;
                crate::assets::parm_block::promote_bootstrap(catalog)?;
                crate::assets::fx::particle_resources::promote_bootstrap(catalog)?;
                crate::gameplay::gameflow::program::promote_bootstrap(catalog)?;
                crate::assets::speech::promote_bootstrap(catalog)?;
                crate::assets::damage::promote_bootstrap(catalog)?;
                crate::assets::explosions::promote_bootstrap(catalog)?;
                crate::assets::runtime_entity::promote_bootstrap(catalog)?;
                crate::assets::slash_rules::promote_bootstrap(catalog)?;
                crate::assets::wwise::event_resources::promote_bootstrap(catalog)?;
                crate::assets::wwise::game_properties::promote_bootstrap(catalog)?;
                crate::assets::wwise::auxiliary_resources::promote_bootstrap(catalog)?;
                crate::assets::wwise::rtpc_resources::promote_bootstrap(catalog)?;
                crate::assets::difficulty::promote_bootstrap(catalog)?;
                crate::gameplay::faction_registry::promote_bootstrap(catalog)?;
                crate::assets::physworld::mass::resources::promote_bootstrap(catalog)?;
                crate::assets::physworld::source::promote_bootstrap(catalog)?;
                crate::assets::fx::declaration::promote_bootstrap(catalog)?;
                crate::assets::fx::fade::promote_bootstrap(catalog)?;
                crate::assets::midnight_scene::promote_bootstrap(catalog)?;
                crate::assets::decal::promote_bootstrap(catalog)?;
                crate::assets::entities::physics_material::resources::promote_bootstrap(catalog)?;
                crate::assets::bmd6::cloth::promote_bootstrap(catalog)?;
                crate::assets::physworld::physics_system::promote_bootstrap(catalog)?;
                crate::assets::physworld::navmesh::promote_bootstrap(catalog)?;
                crate::assets::entities::effects::declarations::promote_bootstrap(catalog)?;
                crate::assets::inventory_item::promote_bootstrap(catalog)?;
                crate::assets::inventory_item::configuration::promote_bootstrap(catalog)?;
                Ok(count)
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let mut previous = catalog
            .preload_map
            .lock()
            .map_err(|_| "animation preload map owner is poisoned")?;
        // 049f30 records exact map-name equality; 04a6c0 additionally checks
        // com_usePersistentHeap. 062bd0 then gives its inverse to 0410f0,
        // which purges marker1 for a different map or disabled persistence.
        if !persistent_heap || previous.as_deref() != Some(map) {
            catalog.release_persistent_level_resources();
        }
        let map_count =
            self.register_declaration_headers(catalog, 2, &[0; 24], context, persistent_heap)?;
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!("MEMORY animation header registration: bootstrap={} map={map_count} persistent_heap={persistent_heap}", bootstrap);
        }
        // Store only a successfully registered map. No per-frame comparison.
        *previous = Some(map.into());
        Ok(map_count)
    }

    /// Native declaration registration and parse run separately for each
    /// mounted manifest, rather than on a flattened multi-manifest view.
    pub(crate) fn sections(&self) -> impl Iterator<Item = &[Resource]> {
        self.sections
            .iter()
            .map(|section| section.resources.as_slice())
    }
    /// The caller owns the actual 0661e0 section phase and layer selection.
    /// Register only selected, non-streamed headers, in container order;
    /// creation never reads the referenced animation or declaration payload.
    pub(crate) fn register_declaration_headers(
        &self,
        catalog: &Catalog,
        section: usize,
        layers: &[u8; 24],
        context: crate::edge_animation::CreationContext,
        promote_preload_kinds: bool,
    ) -> Result<usize> {
        let source = self
            .sections
            .get(section)
            .ok_or("manifest section is absent")?;
        if source.catalog_identity != catalog.identity() {
            return Err("manifest catalog identity differs".into());
        }
        let reuse = if source.header_container != 0 {
            source
                .reuse
                .get_or_init(|| load_reuse(catalog.base(), catalog, source))
                .as_ref()
                .map_err(Clone::clone)?
                .as_ref()
        } else {
            None
        };
        let mut layers = *layers;
        // 064920 always includes the global layer after applying the caller's
        // selected layers, including when the supplied filter is empty.
        layers[23] |= 0x80;
        let mut registered = 0;
        let mut register = |resource: &Resource, header: &HeaderSelection| -> Result<()> {
            if !header
                .mask
                .iter()
                .zip(&layers)
                .any(|(mask, selected)| mask & selected != 0)
                || header.flags & 0x20 != 0
            {
                return Ok(());
            }
            if [".sbcm", ".tbcm", ".bwm"]
                .iter()
                .any(|suffix| resource.path.contains(suffix))
            {
                return Ok(());
            }
            if resource.kind.eq_ignore_ascii_case("Navmesh") {
                crate::assets::physworld::navmesh::register_preload(
                    catalog,
                    &resource.path,
                    if section < 2 { 2 } else { 1 },
                )?;
            } else if resource.kind.eq_ignore_ascii_case("inventoryLoadout")
                || resource
                    .kind
                    .eq_ignore_ascii_case("inventoryItemCollection")
            {
                // Gate by the existing kind before normalizing a path: other
                // resource families make no inventory allocation or lookup.
                if !crate::assets::inventory_item::configuration::register_header(
                    catalog,
                    &resource.path,
                )? {
                    return Err(format!(
                        "invalid inventory declaration resource {}",
                        resource.path
                    ));
                }
                // Neither class belongs to 0661e0's heap-1 promotion list.
            } else if resource.kind.eq_ignore_ascii_case("anim") {
                crate::edge_animation::register_lazy_preload(
                    catalog,
                    &resource.path,
                    context,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("animset") {
                crate::assets::animation_rig::animset::register_lazy_preload(
                    catalog,
                    &resource.path,
                    context,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("cpntFaction") {
                // cpntFaction is not in0661e0's heap-1 promotion table.
                crate::gameplay::faction_registry::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("difficultyManager")
                || resource.kind.eq_ignore_ascii_case("difficultyPreset")
            {
                crate::assets::difficulty::register_preload(
                    catalog,
                    &resource.kind,
                    &resource.path,
                    context as u8,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("massprops") {
                crate::assets::physworld::mass::resources::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("physhape") {
                // Physhape is absent from 142280ee0's marker-1 type table.
                // Register bootstrap names without parsing unused HKX files;
                // ordinary map shapes retain the accepted transient policy.
                crate::assets::physworld::source::register_preload(
                    catalog,
                    &resource.path,
                    section < 2,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("fx") {
                crate::assets::fx::declaration::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("midnightScene") {
                crate::assets::midnight_scene::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("fade") {
                crate::assets::fx::fade::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("decal") {
                crate::assets::decal::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("physicsMaterial") {
                crate::assets::entities::physics_material::resources::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("arkCloth") {
                // arkCloth is not in0661e0's conditional heap-1 promotion table.
                crate::assets::bmd6::cloth::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("physSystem")
                || resource.kind.eq_ignore_ascii_case("ragdoll")
            {
                // Neither class is in the conditional heap-1 promotion table.
                crate::assets::physworld::physics_system::register_preload(
                    catalog,
                    &resource.kind,
                    &resource.path,
                    context as u8,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("soundrtpc") {
                crate::assets::wwise::rtpc_resources::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("soundauxbus") {
                crate::assets::wwise::auxiliary_resources::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("explosion") {
                crate::assets::explosions::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("entityDef") {
                crate::assets::runtime_entity::register_header(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("damage") {
                crate::assets::damage::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("ruleHandler") {
                // Not in 0661e0's conditional heap-1 list at 142280ee0.
                crate::assets::slash_rules::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    false,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("gameflowManager")
                || resource.kind.eq_ignore_ascii_case("arkTree")
            {
                crate::gameplay::gameflow::program::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                )?;
            } else if crate::assets::speech::is_kind(&resource.kind) {
                crate::assets::speech::register_preload(
                    catalog,
                    &resource.kind,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("soundevent") {
                crate::assets::wwise::event_resources::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("gamesoundproperties") {
                crate::assets::wwise::game_properties::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("kiscule") {
                crate::assets::entities::effects::declarations::register_preload(
                    catalog,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("particledt")
                || resource.kind.eq_ignore_ascii_case("staticParticleModel")
            {
                crate::assets::fx::particle_resources::register_preload(
                    catalog,
                    &resource.kind,
                    &resource.path,
                    context as u8,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("pblock") {
                crate::assets::parm_block::register_preload(
                    catalog,
                    &resource.path,
                    context,
                    promote_preload_kinds,
                )?;
            } else if resource.kind.eq_ignore_ascii_case("inventoryitem") {
                crate::assets::inventory_item::register_preload(catalog, &resource.path, context)?;
            } else {
                // MD6 is not in 0661e0's list of heap-1 promoted kinds.
                let context = match context {
                    crate::edge_animation::CreationContext::Level => {
                        crate::assets::animation_rig::declaration::LoadContext::Level
                    }
                    crate::edge_animation::CreationContext::PersistentHeap => {
                        crate::assets::animation_rig::declaration::LoadContext::PersistentHeap
                    }
                };
                crate::assets::animation_rig::declaration::register(
                    catalog,
                    &resource.path,
                    context,
                )?;
            }
            registered += 1;
            Ok(())
        };
        // The source checks container zero's reuse chunk before the primary
        // container and performs the eager phase after both header passes.
        if let Some(reuse) = reuse {
            for header in &reuse.headers {
                let resources = if header.primary {
                    source.resources.as_slice()
                } else {
                    reuse.additional.as_slice()
                };
                let resource = resources
                    .get(header.selection.resource as usize)
                    .ok_or("reuse header identity is absent")?;
                register(resource, &header.selection)?;
            }
        }
        for header in &source.headers {
            let resource = source
                .resources
                .get(header.resource as usize)
                .ok_or("manifest header identity is absent")?;
            register(resource, header)?;
        }
        Ok(registered)
    }
    fn acquire(base: &Path, catalog: &Catalog, map: &str, language: &str) -> Result<Self> {
        enum BatchItem {
            Primary(usize),
            Reuse(usize),
        }
        // Keep direct and combined source acquisitions in one admission
        // scope. The combined-list owner, when present, takes its lock first.
        let mut sources = manifest_cache(catalog).sources.lock().unwrap();
        let names = ["init", "common", map];
        let mut sections: [Option<Arc<SourceList>>; 3] = [None, None, None];
        let mut manifests = Vec::new();
        let mut items = Vec::new();
        for (index, name) in names.iter().enumerate() {
            let normalized = name.to_ascii_lowercase();
            let primary = format!("generated/buildgame/{normalized}.mapresources");
            let reuse = format!("generated/buildgame/{normalized}.maprscreusechunk0");
            let overlay = catalog.has_overlay_file(&primary) || catalog.has_overlay_file(&reuse);
            let key = (base.to_owned(), normalized, language.to_ascii_lowercase());
            if !overlay {
                sections[index] = sources.get(&key).cloned();
            }
            let header_container = match &sections[index] {
                Some(source) => source.header_container,
                None => {
                    let container =
                        catalog
                            .resource_header_container(&primary)?
                            .ok_or_else(|| {
                                format!("manifest has no primary header container: {primary}")
                            })?;
                    manifests.push((primary, false));
                    items.push(BatchItem::Primary(index));
                    container
                }
            };
            let already_prepared = sections[index]
                .as_ref()
                .is_some_and(|source| source.reuse.get().is_some());
            if header_container != 0
                && !already_prepared
                && catalog.resource_container(&reuse).is_some()
            {
                manifests.push((reuse, true));
                items.push(BatchItem::Reuse(index));
            }
        }
        let loaded = load_manifest_batch(base, catalog, language, &manifests)?;
        for (item, mut source) in items.into_iter().zip(loaded) {
            match item {
                BatchItem::Primary(index) => {
                    if source.header_container != 0 {
                        source.reuse_path = Some(format!(
                            "generated/buildgame/{}.maprscreusechunk0",
                            names[index].to_ascii_lowercase()
                        ));
                    }
                    sections[index] = Some(std::sync::Arc::new(source));
                }
                BatchItem::Reuse(index) => {
                    let primary = sections[index]
                        .as_ref()
                        .ok_or("reuse section precedes its primary")?;
                    let reuse = combine_reuse(primary, source)?;
                    // Another reader can have prepared the same retained section.
                    // Its owner remains authoritative if it wins this race.
                    let _ = primary.reuse.set(Ok(Some(reuse)));
                }
            }
        }
        let [init, common, map] =
            sections.map(|source| source.ok_or("manifest section was not acquired"));
        let sections = [init?, common?, map?];
        for (index, source) in sections.iter().enumerate() {
            let _ = source.reuse.set(Ok(None));
            if matches!(names[index], "init" | "common") {
                let normalized = names[index].to_ascii_lowercase();
                let primary = format!("generated/buildgame/{normalized}.mapresources");
                let reuse = format!("generated/buildgame/{normalized}.maprscreusechunk0");
                if !catalog.has_overlay_file(&primary) && !catalog.has_overlay_file(&reuse) {
                    let key = (base.to_owned(), normalized, language.to_ascii_lowercase());
                    sources.insert(key, source.clone());
                }
            }
        }
        Ok(Self { sections })
    }
    pub fn iter(&self) -> impl Iterator<Item = &Resource> {
        self.sections[0]
            .resources
            .iter()
            .chain(self.sections[1].resources.iter())
            .chain(self.sections[2].resources.iter())
    }
    pub fn len(&self) -> usize {
        self.sections
            .iter()
            .map(|section| section.resources.len())
            .sum()
    }
    pub fn is_empty(&self) -> bool {
        self.sections
            .iter()
            .all(|section| section.resources.is_empty())
    }
    /// Counts section ownership; callers must account for shared Arc leases.
    pub(crate) fn logical_descriptor_bytes(&self) -> usize {
        self.sections
            .iter()
            .map(|section| section_descriptor_bytes(section))
            .sum()
    }
}

fn section_descriptor_bytes(section: &SourceList) -> usize {
    descriptor_bytes(&section.resources)
        + section.headers.capacity() * std::mem::size_of::<HeaderSelection>()
        + section.reuse_path.as_ref().map_or(0, String::capacity)
        + section.language.len()
        + section
            .reuse
            .get()
            .and_then(|result| result.as_ref().ok())
            .and_then(Option::as_ref)
            .map_or(0, |reuse| {
                descriptor_bytes(&reuse.additional)
                    + reuse.headers.capacity() * std::mem::size_of::<ReuseHeader>()
            })
}
impl std::ops::Index<usize> for LevelList {
    type Output = Resource;
    fn index(&self, index: usize) -> &Self::Output {
        let init = self.sections[0].resources.len();
        if index < init {
            return &self.sections[0].resources[index];
        }
        let index = index - init;
        let common = self.sections[1].resources.len();
        if index < common {
            &self.sections[1].resources[index]
        } else {
            &self.sections[2].resources[index - common]
        }
    }
}

/// The resource manager's already prepared map request list (1400661e0).
/// Share the immutable request descriptors between consumers; the registered
/// resource owners decide whether each payload is already resident.
pub fn acquire_level_list(
    base: &Path,
    catalog: &Catalog,
    map: &str,
    language: &str,
) -> Result<std::sync::Arc<LevelList>> {
    // A live loose manifest may change while another consumer owns an older
    // combined list. Preserve that old lease but do not reuse it for new reads.
    if catalog.has_overlays()
        && ["init", "common", map].iter().any(|name| {
            catalog.has_overlay_file(&format!(
                "generated/buildgame/{}.mapresources",
                name.to_ascii_lowercase()
            )) || catalog.has_overlay_file(&format!(
                "generated/buildgame/{}.maprscreusechunk0",
                name.to_ascii_lowercase()
            ))
        })
    {
        return Ok(std::sync::Arc::new(LevelList::acquire(
            base, catalog, map, language,
        )?));
    }
    // 1400661e0 releases its assembled request table after acquisition. Source
    // manifests above remain reusable metadata; a combined view belongs only
    // to its active consumers, not every map visited during this session.
    let key = (
        base.to_owned(),
        map.to_ascii_lowercase(),
        language.to_ascii_lowercase(),
    );
    let mut lists = manifest_cache(catalog).levels.lock().unwrap();
    lists.retain(|_, list| list.strong_count() != 0);
    if let Some(list) = lists.get(&key).and_then(Weak::upgrade) {
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!(
                "LOAD manifest reuse: {map} identity={:p}",
                std::sync::Arc::as_ptr(&list)
            );
        }
        return Ok(list);
    }
    let list = std::sync::Arc::new(LevelList::acquire(base, catalog, map, language)?);
    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
        eprintln!(
            "LOAD manifest acquire: {map} identity={:p} entries={}",
            std::sync::Arc::as_ptr(&list),
            list.len()
        );
    }
    lists.insert(key, std::sync::Arc::downgrade(&list));
    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
        let bytes = lists
            .values()
            .filter_map(Weak::upgrade)
            .map(|list| list.logical_descriptor_bytes())
            .sum::<usize>();
        eprintln!(
            "MEMORY combined manifests: lists={} logical_section_bytes={bytes}",
            lists.len()
        );
    }
    Ok(list)
}

/// Observe direct and combined installed manifest ownership across two catalogs.
#[cfg(feature = "game")]
pub(crate) fn observe_catalog_manifests(base: &Path, requested: &str) -> Result<()> {
    let a = Catalog::open(base).map_err(|error| error.to_string())?;
    let b = Catalog::open(base).map_err(|error| error.to_string())?;
    let level = crate::assets::level::LevelResources::resolve(&a, requested)
        .map_err(|error| error.to_string())?;
    let map = level
        .entities
        .trim_start_matches("maps/")
        .trim_end_matches(".entities");
    let language = crate::assets::lang::read_text_language(base)?;
    let direct_init = acquire_list(base, &a, "init", language)?;
    let direct_common = acquire_list(base, &a, "common", language)?;
    let first = acquire_level_list(base, &a, map, language)?;
    let other = acquire_level_list(base, &b, map, language)?;
    let again = acquire_level_list(base, &a, map, language)?;
    if !Arc::ptr_eq(&first, &again)
        || Arc::ptr_eq(&first, &other)
        || !Arc::ptr_eq(&first.sections[0].resources, &direct_init)
        || !Arc::ptr_eq(&first.sections[1].resources, &direct_common)
    {
        return Err("interleaved manifest acquisition lost an active catalog identity".into());
    }

    let same = |left: &LevelList, right: &LevelList| {
        let header = |value: &HeaderSelection| (value.resource, value.mask, value.flags);
        left.sections.iter().zip(&right.sections).all(|(a, b)| {
            a.resources == b.resources
                && a.header_container == b.header_container
                && a.headers
                    .iter()
                    .map(header)
                    .eq(b.headers.iter().map(header))
                && match (a.reuse.get(), b.reuse.get()) {
                    (Some(Ok(Some(a))), Some(Ok(Some(b)))) => {
                        a.additional == b.additional
                            && a.headers
                                .iter()
                                .map(|value| (value.primary, header(&value.selection)))
                                .eq(b
                                    .headers
                                    .iter()
                                    .map(|value| (value.primary, header(&value.selection))))
                    }
                    (Some(Ok(None)), Some(Ok(None))) => true,
                    _ => false,
                }
        })
    };
    if !same(&first, &other) {
        return Err("independent manifest descriptors differ".into());
    }
    let old_list = Arc::downgrade(&first);
    let old_init = Arc::downgrade(&first.sections[0]);
    let old_common = Arc::downgrade(&first.sections[1]);
    let old_map = Arc::downgrade(&first.sections[2]);
    drop((first, again));
    if old_list.strong_count() != 0 || old_map.strong_count() != 0 {
        return Err("the ordinary combined manifest retained its outgoing map".into());
    }
    let rebuilt = acquire_level_list(base, &a, map, language)?;
    if !std::ptr::eq(old_init.as_ptr(), Arc::as_ptr(&rebuilt.sections[0]))
        || !std::ptr::eq(old_common.as_ptr(), Arc::as_ptr(&rebuilt.sections[1]))
        || !same(&rebuilt, &other)
    {
        return Err("rebuilding a map lost its bootstrap descriptors".into());
    }
    let map_entries = rebuilt.sections[2].resources.len();
    let other_source = Arc::downgrade(&other.sections[1]);
    drop(a);
    if old_common.strong_count() == 0 {
        return Err("catalog close invalidated a live combined manifest".into());
    }
    drop(rebuilt);
    if old_init.strong_count() != 0
        || old_common.strong_count() != 0
        || other_source.strong_count() == 0
    {
        return Err("catalog close did not retire only its manifest sources".into());
    }
    if !Arc::ptr_eq(&other, &acquire_level_list(base, &b, map, language)?) {
        return Err("closing the first catalog disrupted the second combined manifest".into());
    }
    drop((other, b));
    if other_source.strong_count() != 0 {
        return Err("manifest source outlived its final catalog".into());
    }
    eprintln!("MANIFEST_CATALOG_SCOPES map={map} init={} common={} map_entries={map_entries} descriptors_match=true reused=true retired=true",
        direct_init.len(), direct_common.len());
    Ok(())
}
