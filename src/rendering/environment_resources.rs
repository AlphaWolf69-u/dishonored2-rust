//! Canonical immutable environment declarations leased by FX and view slots.
//! Descriptor resource check21a080, lazy per-view binding21a190; source syntax
//! is temporary and the existing registered resource owner controls residency.
use std::sync::{atomic::AtomicBool, Arc};

use hashbrown::{HashMap, HashSet};

use crate::{
    archive::Catalog,
    assets::entities::{self, EnvironmentRenderParameters},
};

#[derive(Clone, Debug)]
pub enum PreparedValue {
    Float([f32; 4]),
    Unsigned([u32; 4]),
    Signed([i32; 4]),
    Boolean(bool),
    Image(String),
    Material(Option<String>),
}

pub struct PreparedEnvironment {
    pub name: String,
    /// Exact source read-credit dependencies, not retained parsed syntax.
    pub(crate) source_paths: Vec<String>,
    pub values: HashMap<String, PreparedValue>,
    /// Set by the canonical consumer only after every required projection/image is admitted.
    pub prepared: AtomicBool,
}
impl PreparedEnvironment {
    /// Called by existing background FX source acquisition, never Start/update.
    pub fn acquire(catalog: &Catalog, name: &str, marker: u8) -> Result<Arc<Self>, String> {
        let path = format!("generated/decls/env/{name}.decl")
            .replace('\\', "/")
            .to_ascii_lowercase();
        let mut owner = catalog
            .environment_resources
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "environment resource registry is poisoned")?;
        //Host editable generations follow the existing declaration-owner rule:
        //an unchanged child may inherit a parent whose overlay bytes change.
        //Keep parsed sharing for installed immutable archives; explicit requests
        //reparse editable generations through the SAME registry and scope.
        owner.acquire_with_sharing(&path, marker, !catalog.has_overlays(), |_| {
            let mut source_paths = Vec::new();
            let mut read = |name: &str| {
                let path = format!("generated/decls/env/{name}.decl")
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                let value =
                    crate::assets::declaration_texts::read_common_or_catalog(catalog, &path)?;
                if value.is_some() {
                    source_paths.push(path);
                }
                Ok(value)
            };
            let text = read(name)?.ok_or_else(|| format!("environment {name} is not installed"))?;
            let parameters =
                entities::environment_render_parameters_with_inheritance(name, &text, &mut read)?;
            let reader = crate::assets::environment::ParameterReader {
                catalog,
                parameters: &parameters,
            };
            let mut values = HashMap::new();
            let mut seen = HashSet::new();
            for layer in &parameters.layers {
                for (key, _) in layer.parameters.iter().rev() {
                    let key = key.to_ascii_lowercase();
                    if !seen.insert(key.clone()) {
                        continue;
                    }
                    let declaration = crate::assets::render_parameter::acquire(catalog, &key)?;
                    let metadata = declaration.metadata()?;
                    use crate::render_program::{NumericStorage, RenderParameterKind as Kind};
                    let value = match metadata.kind {
                        Kind::Texture => PreparedValue::Image(reader.image_source(&key)?),
                        Kind::Material => PreparedValue::Material(reader.material_source(&key)?),
                        Kind::Uniform => {
                            let text = declaration.text();
                            let tokens = entities::declaration_lexemes(&text)?;
                            if tokens
                                .get(2)
                                .is_some_and(|kind| kind.eq_ignore_ascii_case("bool"))
                            {
                                PreparedValue::Boolean(reader.boolean(&key)?)
                            } else {
                                match metadata.numeric {
                                    Some(NumericStorage::Float | NumericStorage::Color) => {
                                        PreparedValue::Float(reader.vector(&key)?)
                                    }
                                    Some(storage @ NumericStorage::Unsigned) => {
                                        PreparedValue::Unsigned(integer_values(
                                            &parameters,
                                            &key,
                                            storage,
                                            metadata.lanes,
                                        )?)
                                    }
                                    Some(storage @ NumericStorage::Signed) => {
                                        PreparedValue::Signed(
                                            integer_values(
                                                &parameters,
                                                &key,
                                                storage,
                                                metadata.lanes,
                                            )?
                                            .map(|word| word as i32),
                                        )
                                    }
                                    _ => {
                                        return Err(format!(
                                        "environment {name}: unsupported numeric override {key}"
                                    ))
                                    }
                                }
                            }
                        }
                        _ => {
                            return Err(format!(
                                "environment {name}: unsupported registered override {key}: {:?}",
                                metadata.kind
                            ))
                        }
                    };
                    values.insert(key, value);
                }
            }
            Ok(Arc::new(Self {
                name: name.to_owned(),
                source_paths,
                values,
                prepared: false.into(),
            }))
        })
    }
}
/// Keep owner -> read-history lock order, matching acquisition's Catalog read.
/// Flattened parent inputs belong to each live typed generation, not a second
/// permanently credited declaration with no direct resource header to purge.
pub(crate) fn source_history(
    owner: &crate::assets::resource_registry::Registry<PreparedEnvironment>,
) -> HashSet<String> {
    let mut paths = HashSet::new();
    for environment in owner.live_values() {
        paths.extend(environment.source_paths.iter().cloned());
    }
    paths
}
pub(crate) fn release(catalog: &Catalog, marker: u8) {
    if let Some(owner) = catalog.environment_resources.get() {
        let mut owner = owner.lock().unwrap_or_else(|error| error.into_inner());
        owner.release(catalog.identity(), "env", marker);
        let dependencies = source_history(&owner);
        crate::loading::retain_catalog_kind(catalog.identity(), "env", |path| {
            owner.owns_read_history(path) || dependencies.contains(path)
        });
    }
}

/// Reuse the existing1401461c0 numeric token conversion, preserving integer bits.
fn integer_values(
    parameters: &EnvironmentRenderParameters,
    key: &str,
    storage: crate::render_program::NumericStorage,
    lanes: u8,
) -> Result<[u32; 4], String> {
    let source = parameters
        .parameter(key)
        .ok_or("explicit integer environment parameter disappeared")?;
    let tokens = entities::declaration_lexemes(source)?;
    let spelling = tokens
        .iter()
        .copied()
        .filter(|token| !matches!(*token, "{" | "}"))
        .collect::<Vec<_>>()
        .join(" ");
    let parts = spelling.split(',').collect::<Vec<_>>();
    if parts.is_empty() || parts.len() > usize::from(lanes) || parts.len() > 4 {
        return Err(format!("{key}: invalid integer lanes"));
    }
    let mut words = [0; 4];
    for (word, part) in words.iter_mut().zip(&parts) {
        *word = crate::assets::parm_block::numeric_word(part, storage)?;
    }
    if parts.len() == 1 {
        words = [words[0]; 4];
    }
    Ok(words)
}
