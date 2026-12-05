//! Immutable arkDeclSoundAuxBus identities (141351fa0, 1400b4460/1400b44a0).
//! Header admission, bootstrap promotion and purge use the shared declaration
//! rules 1400607f0/14005feb0/1400661e0/140060b60/140060180. Voice/media state
//! remains owned by the Wwise playback and streaming modules.
use std::sync::Arc;

use crate::archive::Catalog;

pub fn acquire_with(
    catalog: &Catalog,
    name: &str,
    read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Arc<u32>, String> {
    let trace = crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1");
    let acquisition_start = if trace {
        crate::loading::thread_cycles()
    } else {
        None
    };
    let path = format!(
        "generated/decls/soundauxbus/{}.decl",
        name.replace('\\', "/").to_ascii_lowercase()
    );
    let shared = !catalog.has_overlays();
    let mut decoded = false;
    let mut cycles = 0;
    let load = |_| {
        decoded = true;
        let start = if trace {
            crate::loading::thread_cycles()
        } else {
            None
        };
        let _tag = crate::platform::allocation_tags::tag("Auxiliary bus declarations");
        let value = crate::assets::entities::player::resolved_decl("soundauxbus", name, read)
            .and_then(|fields| {
                super::engine_id_from_fields(&fields, "m_engineID")
                    .map(Arc::new)
                    .map_err(|error| format!("{name}: {error}"))
            });
        if let (Some(start), Some(end)) = (
            start,
            if trace {
                crate::loading::thread_cycles()
            } else {
                None
            },
        ) {
            cycles = end.saturating_sub(start);
        }
        value
    };
    // Publication is serialized with decoding, so concurrent consumers cannot
    // prepare duplicate generations or overwrite a recorded immutable failure.
    let value = catalog
        .sound_auxiliary_buses
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "auxiliary bus registry is poisoned")?
        .acquire_with_sharing(&path, 0, shared, load);
    let acquisition_cycles = acquisition_start
        .zip(if trace {
            crate::loading::thread_cycles()
        } else {
            None
        })
        .map_or(0, |(start, end)| end.saturating_sub(start));
    if trace {
        let mut crc = flate2::Crc::new();
        if let Ok(value) = &value {
            crc.update(format!("{value:?}").as_bytes());
        }
        eprintln!("SOUND_AUXILIARY_ACQUIRE path={path} decoded={decoded} shared={shared} cycles={cycles} acquisition_cycles={acquisition_cycles} signature={:08x} success={}", crc.sum(), value.is_ok());
    }
    value
}

pub(crate) fn register_preload(
    catalog: &Catalog,
    path: &str,
    marker: u8,
    persistent: bool,
) -> Result<(), String> {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    catalog
        .sound_auxiliary_buses
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "auxiliary bus registry is poisoned")?
        .register(&path, marker, persistent);
    Ok(())
}
pub(crate) fn promote_bootstrap(catalog: &Catalog) -> Result<(), String> {
    if let Some(owner) = catalog.sound_auxiliary_buses.get() {
        owner
            .lock()
            .map_err(|_| "auxiliary bus registry is poisoned")?
            .promote_bootstrap();
    }
    Ok(())
}
pub(crate) fn release_marker(catalog: &Catalog, marker: u8) {
    if let Some(owner) = catalog.sound_auxiliary_buses.get() {
        let mut registry = owner.lock().unwrap_or_else(|error| error.into_inner());
        registry.release(catalog.identity(), "soundauxbus", marker);
        registry.report(catalog.identity(), "soundauxbus", "scope-released", |_| 0);
    }
}

pub(crate) fn report_retirement(catalog: &Catalog) {
    if let Some(owner) = catalog.sound_auxiliary_buses.get() {
        owner
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .report(catalog.identity(), "soundauxbus", "catalog-retiring", |_| 0);
    }
}
