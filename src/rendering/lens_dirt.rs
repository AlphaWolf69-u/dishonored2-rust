//! 88e220's special lens-dirt image publisher. Its base transitions do not
//! interpolate from the last displayed image as ordinary numeric tracks do.
use super::environment::MIN_BLEND_DURATION;
use super::environment::{AreaEnvironment, EnvironmentSource};
use crate::{
    archive::Catalog, assets::environment::ParameterReader, entities::EnvironmentRenderParameters,
};

/// Immutable values prepared once from registered defaults and authored layers.
/// `T` can be a resident renderer image handle or an audited resource identity.
pub struct PreparedLensDirt<T> {
    pub registered_default: T,
    world: Option<T>,
    areas: Vec<(String, Option<T>)>,
}
impl<T: Clone> PreparedLensDirt<T> {
    pub fn load(
        catalog: &Catalog,
        world: &EnvironmentRenderParameters,
        areas: &[AreaEnvironment],
        mut image: impl FnMut(&str) -> Result<T, String>,
    ) -> Result<Self, String> {
        const NAME: &str = "env/bloom/lensdirt";
        let empty = EnvironmentRenderParameters { layers: Vec::new() };
        let defaults = ParameterReader {
            catalog,
            parameters: &empty,
        };
        let registered_default = image(&defaults.image_source(NAME)?)?;
        let mut load = |parameters: &EnvironmentRenderParameters| -> Result<Option<T>, String> {
            if parameters.parameter(NAME).is_none() {
                return Ok(None);
            }
            let read = ParameterReader {
                catalog,
                parameters,
            };
            image(&read.image_source(NAME)?).map(Some)
        };
        let world = load(world)?;
        let areas = areas
            .iter()
            .map(|area| Ok((area.id.clone(), load(&area.parameters)?)))
            .collect::<Result<_, String>>()?;
        Ok(Self {
            registered_default,
            world,
            areas,
        })
    }

    /// Area ordering and containment come from the shared native selection
    /// owner. The secondary provider has priority after all area assignments.
    /// No declaration, archive or image work occurs during this update.
    pub fn update(
        &self,
        track: &mut LensDirtTrack<T>,
        areas: &[AreaEnvironment],
        position: [f32; 3],
        world_duration: f32,
        delta: f32,
        parameters_initialized: bool,
        secondary: Option<(usize, T)>,
        overlays: &[(T, f32)],
    ) -> Result<(), String> {
        if areas.len() != self.areas.len()
            || areas
                .iter()
                .zip(&self.areas)
                .any(|(area, (id, _))| &area.id != id)
        {
            return Err("lens-dirt areas changed without preparing their inputs".into());
        }
        let mut selected = self
            .world
            .clone()
            .map(|value| (EnvironmentSource::World, value));
        let mut duration = world_duration;
        for (index, (area, (_, value))) in areas.iter().zip(&self.areas).enumerate() {
            if let Some(value) = value.as_ref().filter(|_| area.contains(position)) {
                selected = Some((EnvironmentSource::Area(index), value.clone()));
                duration = area.blend_duration;
            }
        }
        if let Some((id, value)) = secondary {
            selected = Some((EnvironmentSource::Secondary(id), value));
            duration = 0.0;
        }
        track.update(selected, duration, delta, parameters_initialized);
        for (image, weight) in overlays {
            track.apply_overlay(image.clone(), *weight);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LensDirtBlend<T> {
    pub from: T,
    pub to: T,
    pub weight: f32,
}
impl<T: Clone> LensDirtBlend<T> {
    pub fn apply_overlay(&mut self, target: T, weight: f32) {
        if self.weight >= 0.5 {
            self.from = self.to.clone();
        }
        self.to = target;
        self.weight = weight;
    }
}
struct Transition<T> {
    source: Option<EnvironmentSource>,
    target: T,
    duration: f32,
    elapsed: f32,
}
pub struct LensDirtTrack<T> {
    registered_default: T,
    published: LensDirtBlend<T>,
    transition: Option<Transition<T>>,
}
impl<T: Clone> LensDirtTrack<T> {
    pub fn new(registered_default: T) -> Self {
        Self {
            published: LensDirtBlend {
                from: registered_default.clone(),
                to: registered_default.clone(),
                weight: 0.0,
            },
            registered_default,
            transition: None,
        }
    }
    /// `selection` is the last explicit containing-area/world assignment, or
    /// None when no environment supplies the parameter. `parameters_initialized`
    /// is the source parameter map's pre-update nonempty flag, shared by all
    /// tracks; it is not this particular image track's initialization state.
    pub fn update(
        &mut self,
        selection: Option<(EnvironmentSource, T)>,
        duration: f32,
        delta: f32,
        parameters_initialized: bool,
    ) {
        let source = selection.as_ref().map(|v| v.0);
        let selected = selection
            .as_ref()
            .map(|v| v.1.clone())
            .unwrap_or_else(|| self.registered_default.clone());
        if selection.is_some() {
            // Every selected image assignment republishes this baseline before
            // a still-active cached transition may overwrite it.
            self.published = LensDirtBlend {
                from: selected.clone(),
                to: selected.clone(),
                weight: 0.0,
            };
        } else {
            self.published.from = self.registered_default.clone();
            self.published.to = self.registered_default.clone();
        }
        let changed = self.transition.as_ref().is_some_and(|v| v.source != source);
        let new_world = self.transition.is_none() && source == Some(EnvironmentSource::World);
        if changed || (self.transition.is_none() && source.is_some()) {
            self.transition = Some(Transition {
                source,
                target: selected,
                duration: if parameters_initialized && !new_world {
                    duration
                } else {
                    0.0
                },
                elapsed: 0.0,
            });
        }
        let mut retire = false;
        if let Some(track) = &mut self.transition {
            if track.elapsed <= track.duration {
                track.elapsed += delta;
                self.published = LensDirtBlend {
                    from: self.registered_default.clone(),
                    to: track.target.clone(),
                    weight: (track.elapsed / track.duration.max(MIN_BLEND_DURATION))
                        .clamp(0.0, 1.0),
                };
                retire = track.source.is_none() && track.elapsed >= track.duration;
            }
        }
        if retire {
            self.transition = None;
        }
    }
    pub fn apply_overlay(&mut self, target: T, weight: f32) {
        self.published.apply_overlay(target, weight);
    }
    pub fn value(&self) -> &LensDirtBlend<T> {
        &self.published
    }
}

