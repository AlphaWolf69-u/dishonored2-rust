//! Installed class/factory bindings shared by the level's typed component pools.
//! This creates pool storage; each type still supplies its real constructor to
//! ComponentPool::allocate. Reading metadata never executes foreign code.
use super::{
    declaration::DeclarationScheduling, entity::ComponentDeclaration, pool::ComponentPool,
};
use crate::{
    assets::class_metadata::{ClassDeclarations, ComponentPoolDeclaration},
    gameplay::class_registry::ClassRegistry,
    platform::cvars::CVars,
};

use std::sync::{Arc, OnceLock};

pub struct ComponentTypes {
    // bevy_backend: preserve immutable shared class metadata while dynamic
    // atomic names use one monotonic name owner for this same catalog scope.
    runtime_names: std::sync::Mutex<crate::gameplay::name_pool::NamePool>,
    classes: ClassRegistry,
    factories: Vec<ComponentPoolDeclaration>,
    initialization: Vec<crate::assets::class_metadata::ComponentTypeDeclaration>,
    definitions: Vec<crate::assets::class_metadata::ComponentDefinition>,
    initialization_plan: super::dependencies::InitializationPlan,
}

impl ComponentTypes {
    pub(crate) fn acquire(catalog: &crate::archive::Catalog) -> Result<Arc<Self>, String> {
        static MODE: OnceLock<(bool, bool)> = OnceLock::new();
        let (separate, trace) = *MODE.get_or_init(|| (
            std::env::var_os("DH2_DEBUG_SEPARATE_COMPONENT_METADATA").is_some_and(|value| value == "1"),
            std::env::var_os("DH2_DEBUG_COMPONENT_METADATA").is_some_and(|value| value == "1"),
        ));
        let started = trace.then(crate::loading::thread_cycles).flatten();
        let mut loaded = false;
        let mut load = || {
            let _tag = crate::platform::allocation_tags::tag("Component metadata resources");
            let value = Self::new(ClassDeclarations::load(catalog.base())?)?;
            loaded = true;
            Ok::<_, String>(Arc::new(value))
        };
        let value = if separate {
            load()?
        } else {
            let mut owner = catalog.component_types.lock()
                .map_err(|_| "component metadata owner is poisoned")?;
            if owner.is_none() { *owner = Some(load()?); }
            owner.as_ref().unwrap().clone()
        };
        if trace {
            let cycles = started.zip(crate::loading::thread_cycles())
                .map_or(0, |(start, end)| end.saturating_sub(start));
            let mut signature = blake3::Hasher::new();
            let classes = value.classes();
            let count = classes.hierarchy().registration_order().len();
            let ranges = (0..count).map(|class| classes.hierarchy().type_range(class))
                .collect::<Result<Vec<_>, _>>()?;
            let mut membership = vec![0u8; count.div_ceil(8)];
            let mut numeric = blake3::Hasher::new();
            // 1990d0 orders NameId addresses. Independent registries can
            // assign different opaque IDs while accepting the same named
            // descendants. Compare every named acceptance relation.
            for class in 0..count {
                let metadata = classes.metadata(class).ok_or("component class metadata is absent")?;
                signature.update(classes.name_text(metadata.name).ok_or("component class name is absent")?);
                signature.update(&[0]);
                signature.update(classes.name_text(metadata.base_name).ok_or("component base name is absent")?);
                signature.update(&[metadata.flags]);
                signature.update(&metadata.instance_size.to_le_bytes());
                for word in metadata.dispatch_keys.into_iter().chain(metadata.callback_words) {
                    signature.update(&word.to_le_bytes());
                }
                let [first, last] = ranges[class];
                numeric.update(&first.to_le_bytes());
                numeric.update(&last.to_le_bytes());
                membership.fill(0);
                for (candidate, &[id, _]) in ranges.iter().enumerate() {
                    if first <= id && id <= last { membership[candidate / 8] |= 1 << (candidate % 8); }
                }
                signature.update(&membership);
            }
            signature.update(format!("{:?}{:?}{:?}", value.factories, value.initialization, value.definitions).as_bytes());
            for factory in &value.factories {
                signature.update(&value.initialization_rank(factory.pool_index)?.to_le_bytes());
            }
            let source_bytes = if loaded {
                catalog.base().parent().and_then(|path| std::fs::metadata(path.join("Dishonored2.exe")).ok())
                    .map_or(0, |metadata| metadata.len())
            } else { 0 };
            eprintln!("COMPONENT_METADATA_ACQUIRE catalog={} identity={:p} loaded={loaded} source_bytes={source_bytes} cycles={cycles} classes={} factories={} signature={} numeric={}",
                catalog.identity(), Arc::as_ptr(&value), classes.hierarchy().registration_order().len(),
                value.factories.len(), signature.finalize(), numeric.finalize());
        }
        Ok(value)
    }

    pub(crate) fn factories(&self) -> &[ComponentPoolDeclaration] { &self.factories }

    pub fn new(installed: ClassDeclarations) -> Result<Self, String> {
        let classes = installed.registry()?;
        use super::dependencies::{Dependency, DependencyClass, InitializationPlan};
        let dependency_class = |identity| -> Result<DependencyClass, String> {
            Ok(DependencyClass {
                identity,
                type_range: classes.hierarchy().type_range(identity)?,
            })
        };
        let inputs = installed
            .component_pools
            .iter()
            .zip(&installed.component_definitions)
            .map(|(factory, definition)| {
                let dependencies = definition
                    .initialization
                    .iter()
                    .map(|d| {
                        Ok(Dependency {
                            class: dependency_class(d.class)?,
                            exact: d.exact,
                            reason: d.reason.clone(),
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok((dependency_class(factory.class)?, dependencies))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let initialization_plan = InitializationPlan::build(&inputs)
            .map_err(|e| format!("installed component initialization graph: {e:?}"))?;
        Ok(Self {
            runtime_names: Default::default(),
            classes,
            factories: installed.component_pools,
            initialization: installed.component_types,
            definitions: installed.component_definitions,
            initialization_plan,
        })
    }

    pub fn classes(&self) -> &ClassRegistry {
        &self.classes
    }

    /// Reuse registered class spellings before admitting a dynamic name.
    /// All runtime entity/tag clients of this shared type owner use this API.
    pub fn intern_name(&self, bytes: Option<&[u8]>) -> Result<crate::gameplay::name_pool::NameId, String> {
        if let Some(bytes) = bytes {
            for &class in self.classes.hierarchy().registration_order() {
                let metadata = self.classes.metadata(class).ok_or("registered class metadata absent")?;
                if self.classes.name_text(metadata.name) == Some(bytes) { return Ok(metadata.name); }
                if self.classes.name_text(metadata.base_name) == Some(bytes) { return Ok(metadata.base_name); }
            }
        }
        self.runtime_names.lock().map_err(|_| "component runtime-name owner is poisoned")?.intern(bytes)
    }

    /// Actual virtual80 priority, resolved from the installed dependency graph.
    pub fn initialization_rank(&self, pool_index: u32) -> Result<i32, String> {
        self.factory(pool_index)?;
        self.initialization_plan
            .ranks
            .get(pool_index as usize)
            .copied()
            .ok_or_else(|| "component initialization rank is missing".into())
    }

    pub fn definition(
        &self,
        pool_index: u32,
    ) -> Result<&crate::assets::class_metadata::ComponentDefinition, String> {
        self.factory(pool_index)?;
        self.definitions
            .get(pool_index as usize)
            .ok_or_else(|| "component definition is missing".into())
    }

    pub fn factory(&self, pool_index: u32) -> Result<&ComponentPoolDeclaration, String> {
        self.factories
            .get(pool_index as usize)
            .filter(|p| p.pool_index == pool_index)
            .ok_or_else(|| "component pool ordinal has no installed factory".into())
    }

    /// Literal type setup/dependency definition inputs. These are not startup
    /// ranks; the dependency graph must resolve those before lifecycle dispatch.
    pub fn initialization(
        &self,
        pool_index: u32,
    ) -> Result<&crate::assets::class_metadata::ComponentTypeDeclaration, String> {
        self.initialization
            .get(pool_index as usize)
            .filter(|d| d.pool_index == pool_index)
            .ok_or_else(|| "component initialization descriptor is missing".into())
    }

    /// 946640 -> 48fa80: the actual capacity cvar feeds the existing typed pool's
    /// class-size/chunk policy. Respect the client's current cvar value.
    pub fn create_pool<T>(
        &self,
        pool_index: u32,
        cvars: &CVars,
    ) -> Result<ComponentPool<T>, String> {
        let factory = self.factory(pool_index)?;
        let variable = cvars.get(&factory.initial_count_cvar).ok_or_else(|| {
            format!(
                "component capacity cvar is unregistered: {}",
                factory.initial_count_cvar
            )
        })?;
        if variable.reset != factory.initial_count_reset {
            return Err(format!(
                "component capacity reset differs from the installed declaration: {}",
                factory.initial_count_cvar
            ));
        }
        ComponentPool::for_class(variable.int, &self.classes, factory.class)
    }

    pub fn declaration(
        &self,
        pool_index: u32,
        identity: usize,
        scheduling: DeclarationScheduling,
    ) -> Result<ComponentDeclaration, String> {
        ComponentDeclaration::from_class(
            identity,
            self.factory(pool_index)?.class,
            self.classes.hierarchy(),
            scheduling,
        )
    }
}

impl Drop for ComponentTypes {
    fn drop(&mut self) {
        if std::env::var_os("DH2_DEBUG_COMPONENT_METADATA").is_some_and(|value| value == "1") {
            eprintln!("COMPONENT_METADATA_RETIRE identity={:p}", self);
        }
    }
}

