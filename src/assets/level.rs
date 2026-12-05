//! Native level resource relationships and direct archive reads.
use std::{error::Error, io};

use super::archive::Catalog;

pub const DEFAULT_LEVEL: &str = "eotw_p_lowchaos";
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Clone)]
pub struct LevelResources {
    pub world: String,
    pub entities: String,
    pub tome: String,
    pub physics: Option<String>,
    pub probe_network: Option<String>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

impl LevelResources {
    /// Accept an exact archive name or an unambiguous world stem. Never chooses
    /// the first level from an ambiguous name or falls back to extracted files.
    pub fn resolve(catalog: &Catalog, requested: &str) -> Result<Self> {
        let requested = requested.replace('\\', "/").to_ascii_lowercase();
        let candidates: Vec<_> = catalog
            .paths_with_suffix(".bwm")
            .into_iter()
            .filter(|path| {
                path == &requested
                    || (!requested.contains('/')
                        && path.rsplit('/').next().is_some_and(|name| {
                            name.trim_end_matches(".bwm") == requested.trim_end_matches(".bwm")
                        }))
            })
            .collect();
        let [world] = candidates.as_slice() else {
            return Err(invalid(format!(
                "expected one installed world for {requested:?}, found {}: {}",
                candidates.len(),
                candidates.join(", ")
            ))
            .into());
        };
        let without_extension = world.strip_suffix(".bwm").unwrap();
        let (directory, stem) = without_extension
            .rsplit_once('/')
            .ok_or_else(|| invalid("world has no resource directory"))?;
        let entities = format!("{directory}.entities");
        let tome = format!("{without_extension}.tome");
        // 2b0970 keeps the chaos suffix in the directory, but the network's
        // filename may use the unsuffixed map name. Resolve the exact indexed
        // directory, never a substring that can also match a boat/other level.
        let probe_networks: Vec<_> = catalog
            .paths_with_suffix(".probesnetwork")
            .into_iter()
            .filter(|path| {
                path.rsplit_once('/')
                    .is_some_and(|(parent, _)| parent == directory)
            })
            .collect();
        let probe_network = match probe_networks.as_slice() {
            [] => None,
            [path] => Some(path.clone()),
            _ => {
                return Err(invalid(format!(
                    "ambiguous probe networks for {world}: {}",
                    probe_networks.join(", ")
                ))
                .into())
            }
        };
        // The index places compiled physics under the level directory, with a
        // filename that need not match the world stem. Resolve the indexed
        // relationship instead of inventing a filename or extracting/renaming.
        let physics_prefix = format!("generated/physworld/{directory}/");
        let physics_paths: Vec<_> = catalog
            .paths_with_suffix(".bphysworld")
            .into_iter()
            .filter(|path| path.starts_with(&physics_prefix))
            .collect();
        let exact = format!("{physics_prefix}{stem}.bphysworld");
        let physics = if physics_paths.contains(&exact) {
            Some(exact)
        } else {
            match physics_paths.as_slice() {
                [] => None,
                [path] => Some(path.clone()),
                _ => {
                    return Err(invalid(format!(
                        "ambiguous physics resources for {world}: {}",
                        physics_paths.join(", ")
                    ))
                    .into())
                }
            }
        };
        Ok(Self {
            world: world.clone(),
            entities,
            tome,
            physics,
            probe_network,
        })
    }

    pub(crate) fn load_world(
        &self,
        catalog: &Catalog,
        cancelled: impl Fn() -> bool,
    ) -> Result<super::world_mesh::WorldMesh> {
        super::world_mesh::load(catalog, &self.world, cancelled)
            .map_err(|error| invalid(error).into())
    }

    pub fn read_world(&self, catalog: &Catalog) -> Result<Vec<u8>> {
        catalog
            .read(&self.world)?
            .ok_or_else(|| invalid(format!("missing indexed world {}", self.world)).into())
    }
    pub fn read_entities(&self, catalog: &Catalog) -> Result<Option<Vec<u8>>> {
        catalog.read(&self.entities)
    }
    pub fn read_tome(&self, catalog: &Catalog) -> Result<Option<Vec<u8>>> {
        catalog.read(&self.tome)
    }
    pub fn read_physics(&self, catalog: &Catalog) -> Result<Option<Vec<u8>>> {
        match &self.physics {
            Some(path) => catalog.read(path),
            None => Ok(None),
        }
    }
}
