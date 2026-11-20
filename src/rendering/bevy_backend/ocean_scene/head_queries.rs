//! Swimming's five samples share the actual gameplay ocean simulation.
use super::*;
use crate::rendering::bevy_backend::ocean_height_queries::{
    OceanHeightQueries, OceanHeightTextures, OceanQueryReadbacks,
};

#[derive(Debug)]
pub(crate) struct HeadWaterSnapshot {
    pub frame: u32,
    pub plane: Option<f32>,
    pub surface: Option<f32>,
    pub body_surface: Option<f32>,
    pub points: Option<[[f32; 2]; 5]>,
    pub samples: Option<[[f32; 4]; 5]>,
}
pub(super) struct HeadQueries {
    queries: OceanHeightQueries,
    readbacks: OceanQueryReadbacks,
    handles: [OceanQueryHandle; 4],
    points: [Option<[[f32; 2]; 5]>; 4],
    cursor: usize,
    ring: usize,
    texture_ids: [TextureViewId; 2],
    pub snapshot: Option<HeadWaterSnapshot>,
    recorded: Option<u32>,
    publication_observer: Option<PublicationObserver>,
}

#[derive(Default)]
struct PublicationObserver {
    clone_rings: bool,
    frames: u32,
    cycles: u64,
    cloned_samples: u64,
    readbacks: u32,
}

impl PublicationObserver {
    fn report(&self) {
        eprintln!(
            "OCEAN_QUERY_PUBLICATION mode={} frames={} cycles={} readbacks={} cloned_samples={}",
            if self.clone_rings { "legacy" } else { "current" },
            self.frames, self.cycles, self.readbacks, self.cloned_samples,
        );
    }
}

impl Drop for PublicationObserver {
    fn drop(&mut self) {
        if (1..600).contains(&self.frames) {
            self.report();
        }
    }
}

impl HeadQueries {
    fn new(device: &RenderDevice, textures: OceanHeightTextures<'_>, first_ring: usize) -> Self {
        let texture_ids = [textures.shore_distance.id(), textures.amplitude_mask.id()];
        let publication_observer = match std::env::var("DH2_DEBUG_OCEAN_QUERY_PUBLICATION").as_deref() {
            Ok("legacy") => Some(PublicationObserver { clone_rings: true, ..Default::default() }),
            Ok("current") => Some(PublicationObserver::default()),
            _ => None,
        };
        let readbacks = if publication_observer.as_ref().is_some_and(|observer| observer.clone_rings) {
            OceanQueryReadbacks::new(device)
        } else {
            OceanQueryReadbacks::for_shared_results(device)
        };
        Self {
            texture_ids,
            queries: OceanHeightQueries::new(device, textures),
            readbacks,
            handles: [OceanQueryHandle::INVALID; 4],
            points: [None; 4],
            cursor: 0,
            ring: first_ring,
            snapshot: None,
            recorded: None,
            publication_observer,
        }
    }
    /// Consume the CPU ring published by an earlier renderer update.
    fn take_snapshot(&mut self, frame: &WaterFrame) -> Result<(), String> {
        if self
            .snapshot
            .as_ref()
            .is_some_and(|s| s.frame == frame.matrices.frame)
        {
            return Ok(());
        }
        let mut snapshot = HeadWaterSnapshot {
            frame: frame.matrices.frame,
            plane: frame.head_water_surface,
            surface: frame.head_water_surface,
            body_surface: None,
            points: None,
            samples: None,
        };
        if frame.head_water_surface.is_some() {
            let mut samples = [[0.; 4]; 5];
            let mut shared = crate::rendering::ocean::ocean_query_manager().lock().map_err(|_| "ocean query manager poisoned")?;
            let crate::rendering::ocean::SharedOceanQueries { queue, completed, .. } = &mut *shared;
            if let Some(count) = queue.take(
                &mut self.handles[self.cursor],
                completed.each_ref().map(Vec::as_slice),
                &mut samples,
            )? {
                if count != 5 {
                    return Err("swimming wave query did not return five points".into());
                }
                // 88b451 stores the HEAD sample before 88b4a0's MAXSS loop.
                // The maximum drives body buoyancy, not the head-underwater flag.
                snapshot.surface = Some(samples[0][0]);
                snapshot.body_surface =
                    Some(crate::gameplay::player::swimming::highest_wave(&samples));
                snapshot.samples = Some(samples);
                snapshot.points = self.points[self.cursor].take();
            }
            if let Some(points) = frame.head_wave_points.filter(|_| self.handles[self.cursor].is_invalid()) {
                // Gameplay registration sees the preceding renderer ring.
                // 3032b0 assigns that ring+1, the ring submitted below.
                let handle = queue.register((self.ring + 3) & 3, &points)?;
                self.handles[self.cursor] = handle;
                self.points[self.cursor] = Some(points);
                if !handle.is_invalid() {
                    self.cursor = (self.cursor + 1) & 3;
                }
            }
        } else {
            let mut shared = crate::rendering::ocean::ocean_query_manager().lock().map_err(|_| "ocean query manager poisoned")?;
            for handle in &mut self.handles { shared.queue.release(handle)?; }
            self.points.fill(None);
        }
        self.snapshot = Some(snapshot);
        Ok(())
    }
    fn record(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        frame: &WaterFrame,
        surface: &OceanSurfaceParameters,
        water_level: f32,
        wave_slot: usize,
    ) -> Result<(), String> {
        if self.recorded == Some(frame.matrices.frame) {
            return Ok(());
        }
        self.take_snapshot(frame)?;
        let mut shared = crate::rendering::ocean::ocean_query_manager().lock().map_err(|_| "ocean query manager poisoned")?;
        self.queries.record_pending(
            queue,
            encoder,
            &mut shared.queue,
            &mut self.readbacks,
            surface,
            water_level,
            wave_slot,
            self.ring,
        )?;
        self.ring = (self.ring + 1) & 3;
        self.recorded = Some(frame.matrices.frame);
        // Publish only after the frame's CPU simulation has consumed its ring.
        let crate::rendering::ocean::SharedOceanQueries { queue, completed, register_ring, .. } = &mut *shared;
        let observer = self.publication_observer.as_mut();
        let clone_rings = observer.as_ref().is_some_and(|observer| observer.clone_rings);
        let start = observer.as_ref().filter(|observer| observer.frames < 600)
            .and_then(|_| crate::loading::thread_cycles());
        let destination = (!clone_rings).then(|| &mut completed[self.ring]);
        let read = self.readbacks.read_current_mapped(device, self.ring, queue, destination)?;
        if read {
            queue.mark_completed(self.ring)?;
        }
        // 304c40 writes the selected CPU ring once. Both the renderer and
        // gameplay clients read those words under the existing queue owner.
        if clone_rings {
            *completed = self.readbacks.completed_rings().map(<[[f32; 4]]>::to_vec);
        }
        *register_ring = (self.ring + 3) & 3;
        if let Some(observer) = observer.filter(|observer| observer.frames < 600) {
            if let Some(start) = start {
                observer.cycles += crate::loading::thread_cycles().unwrap_or(start).saturating_sub(start);
            }
            if clone_rings {
                observer.cloned_samples += completed.iter().map(|ring| ring.len() as u64).sum::<u64>();
            }
            observer.frames += 1;
            observer.readbacks += u32::from(read);
            if observer.frames == 600 { observer.report(); }
        }
        Ok(())
    }
}
impl OceanScene {
    /// Preview completed CPU-ring data for the next gameplay update. The
    /// frame marker is the publication frame, not the GPU sample's age.
    /// The query queue retains the handle until its normal consumption.
    pub(crate) fn next_swimming_surface(&self, frame: &WaterFrame)
        -> Result<super::super::water_scene::SwimmingSurface, String> {
        let mut result = super::super::water_scene::SwimmingSurface {
            frame: frame.matrices.frame,
            plane: frame.head_water_surface,
            ocean_level: self.retained_water_level(frame.ocean_render_settings.skip),
            head: frame.head_water_surface,
            body: frame.head_water_surface,
            samples: None,
        };
        if frame.head_water_surface.is_some() && self.last_frame == Some(frame.matrices.frame)
            && result.ocean_level.is_some() {
            if let Some(queries) = self.head_queries.as_ref() {
                let mut samples = [[0.; 4]; 5];
                let shared = crate::rendering::ocean::ocean_query_manager().lock().map_err(|_| "ocean query manager poisoned")?;
                if let Some(count) = shared.queue.peek(
                    queries.handles[queries.cursor], shared.completed.each_ref().map(Vec::as_slice), &mut samples,
                )? {
                    if count != 5 { return Err("swimming wave query did not return five points".into()); }
                    result.head = Some(samples[0][0]);
                    result.body = Some(crate::gameplay::player::swimming::highest_wave(&samples));
                    result.samples = Some(samples);
                }
            }
        }
        Ok(result)
    }
    pub(super) fn record_head_queries(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        frame: &WaterFrame,
    ) -> Result<(), String> {
        // Other clients' points (Havok particle ocean queries) also need
        // the query pipeline.
        let clients = crate::rendering::ocean::ocean_query_manager()
            .lock()
            .map_err(|_| "ocean query manager poisoned")?
            .queue
            .pending_points()
            .len();
        if self.head_queries.is_some() || frame.head_wave_points.is_some() || clients != 0 {
            let settings = &frame.ocean_environment.surface;
            let textures = OceanHeightTextures {
                noise: &self.noise,
                displacement: self.waves.query_displacement_views(),
                collision_height: self.waves.collision_height_view(),
                foam: self.waves.foam_view(),
                shore_distance: self
                    .images
                    .get(&settings.shore_distance_image)
                    .ok_or("head wave shore mask absent")?,
                amplitude_mask: self
                    .images
                    .get(&settings.wave_amplitude_image)
                    .ok_or("head wave amplitude mask absent")?,
            };
            let texture_ids = [textures.shore_distance.id(), textures.amplitude_mask.id()];
            if let Some(queries) = self.head_queries.as_mut() {
                if queries.texture_ids != texture_ids {
                    queries.queries.rebind_textures(device, textures);
                    queries.texture_ids = texture_ids;
                }
            } else {
                // Main-thread clients can register before this GPU owner is
                // lazily created. 3032b0 assigned their request to the shared
                // registration ring +1; the first real dispatch must honor
                // that ring, rather than independently restarting at zero.
                let first_ring = {
                    let shared = crate::rendering::ocean::ocean_query_manager()
                        .lock().map_err(|_| "ocean query manager poisoned")?;
                    (shared.register_ring + 1) & 3
                };
                self.head_queries = Some(HeadQueries::new(device, textures, first_ring));
            }
        }
        if let Some(queries) = self.head_queries.as_mut() {
            queries.record(
                device,
                queue,
                encoder,
                frame,
                self.surface
                    .as_ref()
                    .ok_or("head wave surface parameters absent")?,
                self.state.view.water_level,
                self.waves.current_slot(),
            )?;
        }
        Ok(())
    }
    pub(crate) fn map_head_queries(&mut self) -> Result<(), String> {
        if let Some(queries) = self.head_queries.as_mut() {
            queries.readbacks.map_submitted()?;
        }
        Ok(())
    }
    /// Take this frame's snapshot ahead of the GPU recording (see take_snapshot).
    pub(crate) fn prepare_head_snapshot(&mut self, frame: &WaterFrame) -> Result<(), String> {
        match self.head_queries.as_mut() {
            Some(queries) => queries.take_snapshot(frame),
            None => Ok(()),
        }
    }
    pub(crate) fn head_water_snapshot(&self, frame: u32) -> Option<&HeadWaterSnapshot> {
        self.head_queries
            .as_ref()?
            .snapshot
            .as_ref()
            .filter(|s| s.frame == frame)
    }
}

impl Drop for OceanScene {
    fn drop(&mut self) {
        // Host counterpart of the real ocean owner's destruction: consumers
        // observe withdrawal instead of waiting for a renderer that is gone.
        // The single manager owns all handles/results, not the child clients.
        let mut shared = crate::rendering::ocean::ocean_query_manager()
            .lock().unwrap_or_else(|error| error.into_inner());
        *shared = Default::default();
    }
}
