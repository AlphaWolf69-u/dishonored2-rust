//! The pause state in the client: the game's Iggy pause movie, opened by the
//! keys bound to PAUSE and closed by the movie's `ResumeGame`.
//!
//! Host integration: the movie runs on its own thread with a large stack (the
//! interpreter nests AS3 calls on the native stack); the main thread sends it
//! input and frame ticks and receives draw lists.
use std::sync::{
    mpsc::{channel, Receiver, Sender, SyncSender},
    Arc, Mutex,
};

use bevy::{
    input::{
        keyboard::KeyboardInput,
        mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel},
        ButtonState,
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use hashbrown::HashMap;

use crate::{
    assets::{archive::Catalog, installation, lang},
    flash::{
        bitmap_resources::{self, MovieBitmaps, PackLifetime},
        render, Player,
    },
    gameplay::{
        game_clock_runtime::GamePaused,
        pause_state::{self, Character, Movie, Request},
    },
    platform::{
        bindings::{self, Keyboard},
        game_settings,
    },
    rendering::bevy_backend::flash_ui::{FlashFrame, FlashUiFrame, Image},
};

/// `GBA_PAUSE`.
const PAUSE_ACTION: i32 = 43;

mod journal;
mod save_controller;
mod save_view_model;
pub(super) use journal::presentation as readable_presentation;
use save_controller::Command as SaveCommand;
use save_view_model::SaveViewModel;

enum Command {
    Modal(journal::Command),
    PowerWheel(super::power_wheel_movie::Command),
    Surface(super::flash_surface_movie::Command),
    Shutdown,
    StartHud {
        screen: (i32, i32),
        epoch: u64,
    },
    HudTick(f64, bool, f32),
    HudDamage(u64, super::hud_movie::DamageHit, f32),
    HudInteraction(Option<super::hud_movie::Interaction>),
    HudOxygen(Option<super::hud_movie::Oxygen>),
    HudHealth(super::hud_movie::Health),
    HudMana(super::hud_movie::Mana),
    HudEquipment(super::hud_movie::Equipment),
    HudShortcuts(u64, super::hud_movie::shortcuts::Update),
    HudPickup(u64, super::hud_movie::notifications::Pickup),
    HudObjectives(Vec<crate::gameplay::gameflow::ObjectiveUpdate>),
    HudMarkers(Vec<super::objective_markers::Marker>),
    HudAdmission(bool),
    EndHud,
    /// While closed: build the next open's player ahead of time.
    Prepare {
        screen: (i32, i32),
    },
    /// OnEnter: load the movie (the decl does not cache it) and show it.
    Open {
        screen: (i32, i32),
    },
    /// An engine key code, down or up.
    Key {
        down: bool,
        key: u32,
    },
    /// The cursor in movie pixels (`FUN_140033530`).
    Cursor {
        x: f64,
        y: f64,
    },
    /// Engine mouse button code 0xe0..0xe6 (`FUN_140033450`).
    MouseButton {
        code: u32,
        down: bool,
    },
    /// Wheel notches (Iggy type 8).
    Wheel(i32),
    /// The frame's time step, and when the frame sent it.
    Tick(f64, std::time::Instant),
    /// OnExit: the movie is unloaded (`m_cacheResources` is 0).
    Close,
    Loading {
        screen: (i32, i32),
        map: String,
        frames: Sender<Result<super::loading_movie::Frame, String>>,
    },
    LoadingTick {
        dt: f64,
        progress: f64,
        ready: bool,
    },
    EndLoading,
    LoadingKey {
        down: bool,
        vk: u32,
    },
    LoadingButton {
        down: bool,
        button: u8,
    },
    /// Diagnostic (F11, like the F8 capture): write the display trees and the
    /// draw list to `artifacts/flash-dumps/`, with the window size.
    DebugDump {
        window: (u32, u32),
    },
}

enum Event {
    Modal(journal::Event),
    ModalSound(u64, u32),
    HudFrame(u64, Option<FlashFrame>, bool),
    HudReady(u64, f64),
    HudFailed(u64, String),
    HudSound(u64, u32),
    HudTasksNotified(u64, Vec<u32>),
    HudMarkersReturned(u64, Vec<super::objective_markers::Marker>),
    TexturePending,
    Frame(FlashFrame),
    Sound(u32),
    Resume,
    Quit,
    ScreenFx(bool),
    Failed(String),
    SaveCommand(SaveCommand, Option<i32>),
}

struct Loaded {
    player: Player,
    pause: pause_state::Pause,
    /// Last cursor position sent (`rec+0xb08`, initially 1e30).
    cursor: (f64, f64),
    /// The first keyboard key pressed since the last tick, else the first
    /// mouse button (the options key capture reads it).
    pressed: Option<u32>,
    /// The pause movie's bitmaps, and those plus the open box's global
    /// movie (shifted by `LAYER_LIBRARY_OFFSET`).
    pause_images: MovieBitmaps,
    images: Arc<MovieBitmaps>,
    /// The focus entries (`iggyMain+0x18`); input goes to the top one.
    focus: Vec<Movie>,
    pending: f64,
    frame_interval: f64,
    /// Draw-list reuse for the pause movie and the message box movie.
    draw_cache: render::Cache,
    global_cache: render::Cache,
    /// The UI screen size (the display the glyph cache pages are sized for).
    screen: (i32, i32),
}

struct InstalledUi {
    _files: std::rc::Rc<crate::assets::iggy::FileScope>,
    catalog: std::sync::Arc<Catalog>,
}

thread_local! {
    // The catalog and parsed source files span movie opens on this worker.
    // Live players and submitted frames separately lease their bitmap packs.
    static INSTALLED_UI: std::cell::RefCell<Option<InstalledUi>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn installed_catalog() -> Result<std::sync::Arc<Catalog>, String> {
    if let Some(catalog) =
        INSTALLED_UI.with(|slot| slot.borrow().as_ref().map(|ui| ui.catalog.clone()))
    {
        return Ok(catalog);
    }
    let base = installation::game_base().map_err(|e| e.to_string())?;
    let catalog = Catalog::shared(&base).map_err(|e| e.to_string())?;
    let ui = InstalledUi {
        _files: crate::assets::iggy::FileScope::for_catalog(&catalog),
        catalog: catalog.clone(),
    };
    INSTALLED_UI.with(|slot| *slot.borrow_mut() = Some(ui));
    Ok(catalog)
}

pub(super) fn library_images(
    catalog: &Catalog,
    player: &Player,
    resources: &[(usize, String)],
    lifetime: PackLifetime,
) -> Result<MovieBitmaps, String> {
    use bitmap_resources::PackRequest;
    let mut out = MovieBitmaps::default();
    let mut cold = Vec::new();
    for (index, path) in resources {
        let file = player.state.borrow().file(*index);
        match bitmap_resources::request(catalog, path, &file, lifetime)? {
            PackRequest::Ready(pack) => out.insert_pack(*index, pack),
            PackRequest::Cold(work) => cold.push((*index, work)),
        }
    }
    if cold.len() > 1 {
        if let Some(pool) = bevy::tasks::IoTaskPool::try_get().filter(|pool| pool.thread_num() > 1)
        {
            // Do not run unrelated streaming tasks on the latency-sensitive
            // movie thread while waiting for these specific pack reads.
            let packs = pool.scope_with_executor(false, None, |scope| {
                for (index, work) in cold {
                    scope.spawn(async move { (index, work.acquire(catalog)) });
                }
            });
            for (index, pack) in packs {
                out.insert_pack(index, pack?);
            }
            return Ok(out);
        }
    }
    for (index, work) in cold {
        out.insert_pack(index, work.acquire(catalog)?);
    }
    Ok(out)
}

/// Resolve the movie selected by a game-logic state declaration, honoring
/// the installed archive/overlay owner instead of duplicating its asset path.
pub(super) fn state_movie(catalog: &Catalog, kind: &str, state: &str) -> Result<String, String> {
    state_movie_info(catalog, kind, state).map(|(movie, _)| movie)
}

pub(super) fn state_movie_info(
    catalog: &Catalog,
    kind: &str,
    state: &str,
) -> Result<(String, crate::gameplay::options::decl::Fields), String> {
    let edit = crate::assets::entities::player::resolved_decl(kind, state, |path| {
        Ok(catalog
            .read(path)
            .map_err(|error| error.to_string())?
            .map(crate::assets::entities::owned_declaration_text))
    })?;
    let reference = crate::gameplay::options::decl::atom(&edit, "m_iggyInfo")
        .ok_or_else(|| format!("{state} has no m_iggyInfo"))?;
    if !reference.ends_with(".iggyfile") {
        return Err(format!("{state} has invalid Iggy reference {reference}"));
    }
    //The descriptor's identity need not match its compiled movie. For
    //example powerwheel.iggyfile names quick_access_wheel.swf.1414fc810
    //reflects the actual m_flashFileName at descriptor+58.
    iggy_movie_info(catalog, reference)
}

/// The same installed descriptor owner for screen and world movies.
pub(super) fn iggy_movie_info(
    catalog: &Catalog,
    reference: &str,
) -> Result<(String, crate::gameplay::options::decl::Fields), String> {
    let descriptor =
        crate::assets::entities::player::resolved_decl("iggyfile", reference, |path| {
            Ok(catalog
                .read(path)
                .map_err(|error| error.to_string())?
                .map(crate::assets::entities::owned_declaration_text))
        })?;
    let flash = crate::gameplay::options::decl::atom(&descriptor, "m_flashFileName")
        .filter(|name| !name.is_empty() && *name != "NULL")
        .ok_or_else(|| format!("{reference} has no m_flashFileName"))?;
    let stem = flash
        .strip_suffix(".swf")
        .ok_or_else(|| format!("{reference} has invalid Flash file {flash}"))?;
    let movie = if stem.starts_with("ui/") {
        format!("{stem}.iggy")
    } else {
        format!("ui/{stem}.iggy")
    };
    Ok((movie, descriptor))
}

/// Diagnostic only. Weak image references do not extend payload lifetime;
/// each movie declares this guard last so it observes after its own fields
/// have dropped. A live image may still be held by a submitted frame, another
/// movie, or the session registry: shared library counts are not additive.
pub(super) struct MovieResidency {
    label: &'static str,
    catalog_identity: u64,
    libraries: Vec<(String, usize, bool, Vec<std::sync::Weak<Image>>)>,
}
impl MovieResidency {
    pub(super) fn new(
        label: &'static str,
        catalog: &Catalog,
        resources: &[(usize, String)],
        images: &MovieBitmaps,
    ) -> Option<Self> {
        if !super::ui_lifecycle_diagnostics::enabled() {
            return None;
        }
        let libraries = resources.iter().map(|(index, path)| {
            let members: Vec<_> = images.iter().filter(|(id, _)| id.library == *index).map(|(_, image)| image).collect();
            let bytes = members.iter().map(|image| image.bytes.len()).sum();
            let weak = members.into_iter().map(Arc::downgrade).collect();
            let eligible = !(catalog.has_overlays() && (catalog.has_overlay_file(path) || catalog.has_overlay_file(&path.replace(".iggy", ".raw.iggytex"))));
            let cached = eligible && bitmap_resources::debug_resident(catalog.identity(), path);
            info!("UI residency open: movie={label} library={path} payload_bytes={bytes} session_registry={cached}");
            (path.clone(), bytes, eligible, weak)
        }).collect();
        super::ui_lifecycle_diagnostics::movie(label, true);
        Some(Self {
            label,
            catalog_identity: catalog.identity(),
            libraries,
        })
    }
}
impl Drop for MovieResidency {
    fn drop(&mut self) {
        super::ui_lifecycle_diagnostics::movie(self.label, false);
        for (path, opened, eligible, images) in &self.libraries {
            let cached = *eligible && bitmap_resources::debug_resident(self.catalog_identity, path);
            let (mut live_bytes, mut live_images, mut externally_held) = (0usize, 0usize, 0usize);
            for image in images {
                let holders = image.strong_count();
                if holders > (if cached { 1 } else { 0 }) {
                    externally_held += 1;
                }
                if let Some(image) = image.upgrade() {
                    live_bytes += image.bytes.len();
                    live_images += 1;
                }
            }
            info!("UI residency after movie fields release: movie={} library={} opened_bytes={} live_bytes={} live_images={} session_registry={} images_with_other_holders={} (other holders include movies or in-flight frames)", self.label, path, opened, live_bytes, live_images, cached, externally_held);
        }
    }
}

impl Loaded {
    /// The movie of the top focus entry.
    fn target(&mut self) -> &mut Player {
        if self.focus.last() == Some(&Movie::Global) {
            if let Some(g) = self.pause.boxes.global() {
                return g;
            }
        }
        &mut self.player
    }

    /// The pause images plus the front box's global movie.
    fn rebuild_images(&mut self) -> Result<(), String> {
        let mut images = self.pause_images.clone();
        if let Some((g, resources)) = self.pause.boxes.global_with_resources() {
            let catalog = installed_catalog()?;
            images.append_layer(
                library_images(&catalog, g, resources, PackLifetime::Session)?,
                render::LAYER_LIBRARY_OFFSET,
            );
        }
        self.images = Arc::new(images);
        Ok(())
    }
}

/// Main-thread owner of the pause state.
pub struct PauseMenu {
    commands: Sender<Command>,
    events: Receiver<Event>,
    textures: Receiver<super::resident_images::UiTextureRequest>,
    texture_wait: Arc<Mutex<TextureWait>>,
    worker: Option<std::thread::JoinHandle<()>>,
    open: bool,
    // Host focus handoff: preserve each actual window's game cursor state.
    cursor_restore: HashMap<Entity, (CursorGrabMode, bool)>,
    cursor_ui_open: bool,
    modal: journal::Session,
    /// The screen size the next player was last prepared for.
    prepared_for: Option<(i32, i32)>,
    /// The movie has produced a frame since it was opened: each frame then
    /// waits for its own tick's draw list.
    ready: bool,
    hud_started: bool,
    hud_epoch: u64,
    hud_in_flight: bool,
    hud_in_flight_force: bool,
    hud_in_flight_before_ready: bool,
    hud_failed: bool,
    power_wheel_open: bool,
    hud_interaction: Option<super::hud_movie::Interaction>,
    hud_heart_prompt: bool,
    hud_oxygen: Option<super::hud_movie::Oxygen>,
    hud_health: Option<super::hud_movie::Health>,
    hud_mana: Option<super::hud_movie::Mana>,
    hud_equipment: Option<super::hud_movie::Equipment>,
    hud_shortcuts: (u64, bool),
    hud_notifications: Mutex<super::hud_movie::notifications::Mailbox>,
    hud_objectives: Vec<crate::gameplay::gameflow::ObjectiveUpdate>,
    marker_buffer: Option<Vec<super::objective_markers::Marker>>,
    hud_admission: Option<bool>,
    hud_interval: f64,
    hud_elapsed: f64,
    hud_phase: f64,
    hud_force: bool,
    save_view: SaveViewModel,
}

type TextureReply = SyncSender<Result<crate::flash::iggy_functions::BoundTexture, String>>;

/// The movie thread performs one synchronous image request at a time. Retain
/// only its cancellation reply, without copying the requested image payload.
#[derive(Default)]
struct TextureWait {
    closing: bool,
    pending: Option<TextureReply>,
}

impl Drop for PauseMenu {
    fn drop(&mut self) {
        // A reply can be retained by the main world's image owner, whose drop
        // order relative to this non-send resource is unspecified. Wake that
        // wait before joining instead of depending on the other owner dropping.
        let reply = {
            let mut state = self.texture_wait.lock().unwrap_or_else(|e| e.into_inner());
            state.closing = true;
            state.pending.take()
        };
        if let Some(reply) = reply {
            // A full slot already contains the real result and needs no wake.
            let sent = reply.try_send(Err("movie session ended".into())).is_ok();
            super::ui_lifecycle_diagnostics::cancellation_wake(sent);
        }
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let panicked = worker.join().is_err();
            super::ui_lifecycle_diagnostics::joined(panicked);
            if panicked {
                eprintln!("Pause movie worker panicked during session teardown");
            }
        }
    }
}

/// The longest a frame waits for the movie's draw list (a slow tick is
/// shown on a later frame instead).
const FRAME_WAIT: std::time::Duration = std::time::Duration::from_millis(100);

impl Default for PauseMenu {
    fn default() -> Self {
        let (commands, inbox) = channel();
        let (outbox, events) = channel();
        let (texture_sender, textures) = channel();
        let texture_wait = Arc::new(Mutex::new(TextureWait::default()));
        let worker_wait = texture_wait.clone();
        let worker = std::thread::Builder::new()
            .name("pause movie".into())
            .stack_size(256 << 20)
            .spawn(move || {
                let _lifecycle = super::ui_lifecycle_diagnostics::worker_started();
                let notify = outbox.clone();
                crate::flash::iggy_functions::set_texture_resolver(Box::new(move |name| {
                    let (reply, response) = std::sync::mpsc::sync_channel(1);
                    {
                        let mut state = worker_wait.lock().unwrap_or_else(|e| e.into_inner());
                        if state.closing {
                            return Err("movie session ended".into());
                        }
                        state.pending = Some(reply.clone());
                    }
                    let diagnostic_id = super::ui_lifecycle_diagnostics::request(name);
                    let result = (|| {
                        texture_sender
                            .send(super::resident_images::UiTextureRequest {
                                name: name.to_owned(),
                                reply,
                                diagnostic_id,
                            })
                            .map_err(|e| e.to_string())?;
                        notify
                            .send(Event::TexturePending)
                            .map_err(|e| e.to_string())?;
                        response.recv().map_err(|e| e.to_string())?
                    })();
                    worker_wait
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .pending = None;
                    super::ui_lifecycle_diagnostics::received(diagnostic_id, result.is_ok());
                    result
                }));
                run(inbox, outbox);
            })
            .expect("pause movie thread");
        Self {
            commands,
            events,
            textures,
            texture_wait,
            worker: Some(worker),
            open: false,
            cursor_restore: HashMap::new(),
            cursor_ui_open: false,
            modal: Default::default(),
            ready: false,
            prepared_for: None,
            hud_started: false,
            hud_epoch: 0,
            hud_in_flight: false,
            hud_in_flight_force: false,
            hud_in_flight_before_ready: false,
            hud_failed: false,
            power_wheel_open: false,
            hud_interaction: None,
            hud_heart_prompt: false,
            hud_oxygen: None,
            hud_health: None,
            hud_mana: None,
            hud_equipment: None,
            hud_shortcuts: (0, false),
            hud_notifications: Mutex::new(Default::default()),
            hud_objectives: Vec::new(),
            marker_buffer: Some(Vec::new()),
            hud_admission: None,
            hud_interval: 0.0,
            hud_elapsed: 0.0,
            hud_phase: 0.0,
            hud_force: true,
            save_view: SaveViewModel::default(),
        }
    }
}

impl PauseMenu {
    ///496760/841030 request a pickup log explicitly after actual admission.
    ///A loadout or silent scripted inventory change does not call this API.
    pub(super) fn queue_pickup(
        &self,
        item: Arc<crate::assets::inventory_item::PickableItem>,
        count: u32,
    ) -> Result<(), String> {
        self.queue_named_pickup(item, count, None)
    }
    pub(super) fn queue_named_pickup(
        &self,
        item: Arc<crate::assets::inventory_item::PickableItem>,
        count: u32,
        label: Option<Arc<str>>,
    ) -> Result<(), String> {
        self.queue_pickup_notice(super::hud_movie::notifications::Pickup::Item {
            item,
            count,
            label,
        })
    }
    ///6733c0 uses HUD-owned currency labels/image, not an inventory item.
    pub(super) fn queue_currency(&self, count: i32) -> Result<(), String> {
        self.queue_pickup_notice(super::hud_movie::notifications::Pickup::Currency { count })
    }
    fn queue_pickup_notice(
        &self,
        notice: super::hud_movie::notifications::Pickup,
    ) -> Result<(), String> {
        if self.hud_failed {
            return Err("HUD pickup delivery owner failed".into());
        }
        let mut mailbox = self
            .hud_notifications
            .lock()
            .map_err(|_| "HUD pickup mailbox poisoned")?;
        if self.hud_started && self.hud_interval > 0.0 && mailbox.pending.is_empty() {
            return self
                .commands
                .send(Command::HudPickup(self.hud_epoch, notice))
                .map_err(|e| e.to_string());
        }
        mailbox.pending.push_back(notice);
        Ok(())
    }
    pub(super) fn power_wheel_command(
        &self,
        command: super::power_wheel_movie::Command,
    ) -> Result<(), String> {
        self.commands
            .send(Command::PowerWheel(command))
            .map_err(|error| error.to_string())
    }
    pub(super) fn surface_command(
        &self,
        command: super::flash_surface_movie::Command,
    ) -> Result<(), String> {
        self.commands
            .send(Command::Surface(command))
            .map_err(|error| error.to_string())
    }
    pub(super) fn ui_worker_failed(&self) -> bool {
        self.worker
            .as_ref()
            .is_none_or(std::thread::JoinHandle::is_finished)
    }
    pub(super) fn set_power_wheel_open(&mut self, open: bool) {
        if self.power_wheel_open && !open {
            self.hud_force = true;
        }
        self.power_wheel_open = open;
    }
    pub(super) fn hud_epoch(&self) -> u64 {
        self.hud_epoch
    }
    pub(super) fn marker_buffer(&mut self) -> Option<Vec<super::objective_markers::Marker>> {
        if self.hud_interval <= 0. || self.hud_failed {
            return None;
        }
        self.marker_buffer.take()
    }
    pub(super) fn publish_markers(&mut self, buffer: Vec<super::objective_markers::Marker>) {
        let _ = self.commands.send(Command::HudMarkers(buffer));
    }
    pub(super) fn queue_objectives(
        &mut self,
        mut updates: Vec<crate::gameplay::gameflow::ObjectiveUpdate>,
    ) {
        self.hud_objectives.append(&mut updates);
    }

    pub(super) fn open_pause(&mut self, size: (u32, u32)) {
        if self.open {
            return;
        }
        let _ = self.commands.send(Command::Open {
            screen: pause_state::screen_size(size, size),
        });
        self.open = true;
        self.ready = false;
        self.prepared_for = None;
    }
    pub(super) fn pause_ready(&self) -> bool {
        self.open && self.ready
    }
    /// The actual synchronous resolver wait, for the opt-in lifecycle observer.
    /// Never used to hold, postpone or manufacture a movie request.
    pub(super) fn texture_reply_pending(&self) -> bool {
        let state = self
            .texture_wait
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        state.pending.is_some() && !state.closing
    }

    /// Actual worker acknowledgement, used only by runtime ownership observation.
    pub(super) fn readable_ready(&self) -> bool {
        self.modal.active == Some(journal::Kind::Readable) && self.modal.ready
    }

    pub(super) fn begin_level(&mut self) {
        self.modal.clear();
        self.power_wheel_open = false;
        let _ = self.commands.send(Command::EndHud);
        self.hud_epoch = self.hud_epoch.wrapping_add(1);
        if let Ok(mut mailbox) = self.hud_notifications.lock() {
            mailbox.generation = self.hud_epoch;
            mailbox.pending.clear();
        }
        super::ui_lifecycle_diagnostics::boundary("level-epoch", self.hud_epoch);
        // Level teardown also exits Journal/READ_NOTE (140790ea0 ->
        // 140788d70). Pause Close alone only retires the pause movie.
        let _ = self.commands.send(Command::Modal(journal::Command {
            epoch: self.hud_epoch,
            operation: journal::Operation::Clear,
        }));
        self.hud_started = false;
        self.hud_in_flight = false;
        self.hud_in_flight_force = false;
        self.hud_in_flight_before_ready = false;
        self.hud_failed = false;
        self.hud_interaction = None;
        self.hud_oxygen = None;
        self.hud_health = None;
        self.hud_mana = None;
        self.hud_equipment = None;
        self.hud_shortcuts = (0, false);
        self.hud_objectives.clear();
        self.hud_admission = None;
        self.hud_interval = 0.0;
        self.marker_buffer = Some(Vec::new());
        self.hud_elapsed = 0.0;
        self.hud_phase = 0.0;
        self.hud_force = true;
        let _ = self.commands.send(Command::Close);
        let _ = self.commands.send(Command::EndLoading);
        self.open = false;
        self.ready = false;
        // Re-request preparation to re-arm the gate even when the worker can
        // reuse the already prepared player and common immutable resources.
        self.prepared_for = None;
    }
    pub(super) fn texture_requests(
        &self,
    ) -> impl Iterator<Item = super::resident_images::UiTextureRequest> + '_ {
        self.textures.try_iter()
    }
    pub(super) fn start_loading(
        &self,
        screen: (i32, i32),
        map: String,
    ) -> Receiver<Result<super::loading_movie::Frame, String>> {
        let (frames, receive) = channel();
        let _ = self.commands.send(Command::Loading {
            screen,
            map,
            frames,
        });
        receive
    }
    pub(super) fn tick_loading(&self, dt: f64, progress: f64, ready: bool) {
        let _ = self.commands.send(Command::LoadingTick {
            dt,
            progress,
            ready,
        });
    }
    pub(super) fn loading_key(&self, down: bool, vk: u32) {
        let _ = self.commands.send(Command::LoadingKey { down, vk });
    }
    pub(super) fn loading_button(&self, down: bool, button: u8) {
        let _ = self.commands.send(Command::LoadingButton { down, button });
    }
    pub(super) fn end_loading(&self) {
        let _ = self.commands.send(Command::EndLoading);
    }
}

/// The player character. The rewrite has no save state yet, so the character
/// cannot come from the game; `DH2_DEBUG_CHARACTER=emily` selects Emily's
/// movie and player declarations for testing, Corvo otherwise.
pub(super) fn debug_character() -> Character {
    match std::env::var("DH2_DEBUG_CHARACTER").as_deref() {
        Ok("emily") => Character::Emily,
        _ => Character::Corvo,
    }
}

/// A player built before the open that uses it: the movie and its libraries
/// loaded at the screen size, and its bitmaps decoded. Nothing in it has
/// reached the game yet; its clock restarts when it is taken.
/// Level loading gate: the pause movie is prepared for the window size.
pub(super) const PAUSE_GATE: &str = "pause menu";

struct Prepared {
    screen: (i32, i32),
    player: Player,
    images: MovieBitmaps,
    options: crate::gameplay::options::Options,
}

fn prepare(screen: (i32, i32)) -> Result<Prepared, String> {
    let base = installation::game_base().map_err(|e| e.to_string())?;
    let catalog = installed_catalog()?;
    let language = lang::read_text_language(&base)?;
    let movie = pause_state::movie(debug_character());
    let (mut player, resources) = Player::load_installed(&catalog, language, movie)?;
    pause_state::file_ready(&mut player, screen)?;
    let images = library_images(&catalog, &player, &resources, PackLifetime::Session)?;
    let options = pause_state::read_options(&catalog)?;
    // The chapter header's map lookup, cached per map.
    crate::gameplay::map_info::current_loading_info(&catalog);
    Ok(Prepared {
        screen,
        player,
        images,
        options,
    })
}

fn load(screen: (i32, i32), prepared: Option<Prepared>) -> Result<Loaded, String> {
    let started = std::time::Instant::now();
    let base = installation::game_base().map_err(|e| e.to_string())?;
    let catalog = installed_catalog()?;
    let language = lang::read_text_language(&base)?;
    let movie = pause_state::movie(debug_character());
    let Prepared {
        mut player,
        images: pause_images,
        options,
        ..
    } = match prepared.filter(|p| p.screen == screen) {
        Some(p) => p,
        None => prepare(screen)?,
    };
    // `getTimer` counts from the open, as for a player created now.
    player.vm.started = std::time::Instant::now();
    let state = pause_state::current_state(&player, &language, &catalog);
    let config = game_settings::configuration_path().ok();
    // A message box loads its own `global.iggy` (`FUN_1404627e0`).
    let load_global = Box::new(move || {
        let catalog = installed_catalog()?;
        let (mut g, resources) =
            Player::load_installed(&catalog, language, crate::gameplay::message_box::MOVIE)?;
        pause_state::file_ready(&mut g, screen)?;
        Ok((g, resources))
    });
    let mut pause =
        pause_state::Pause::with_options(&mut player, options, &base, state, config, load_global)?;
    pause.on_flash_loaded(&mut player)?;
    pause.show(&mut player)?;
    let frame_interval = 1.0 / player.state.borrow().frame_rate;
    info!(
        "Pause movie {movie} ({language}) loaded in {:.2} s",
        started.elapsed().as_secs_f64()
    );
    let stage = player.state.borrow().stage_size;
    Ok(Loaded {
        player,
        pause,
        cursor: (1e30, 1e30),
        pressed: None,
        images: Arc::new(pause_images.clone()),
        pause_images,
        focus: Vec::new(),
        pending: 0.0,
        frame_interval,
        draw_cache: {
            let mut cache = render::Cache::default();
            cache.set_font_caching(pause_state::font_caching(
                &catalog,
                movie,
                stage,
                (screen.0 as u32, screen.1 as u32),
            ));
            cache
        },
        global_cache: render::Cache::default(),
        screen,
    })
}

pub(super) fn report_uncaught(player: &mut Player, movie: &str) {
    let uncaught = std::mem::take(&mut player.state.borrow_mut().uncaught);
    for e in uncaught {
        warn!("{movie} movie: {e}");
    }
}

/// ExternalInterface calls are deferred by the shared VM; an unrecognized
/// game callback must remain visible instead of disappearing from the queue.
pub(super) fn report_unknown_callback(movie: &str, name: &str) {
    warn!("{movie} movie: unhandled ExternalInterface callback {name}");
}

/// Everything queued since the thread last looked, in order, with each run
/// of cursor moves reduced to its last position and the frames' ticks
/// merged into the last one (their time steps summed, the first frame's
/// send time kept): input is never processed behind a backlog of frames.
fn batch(inbox: &Receiver<Command>) -> Option<Vec<Command>> {
    let first = inbox.recv().ok()?;
    let mut out: Vec<Command> = Vec::new();
    let mut tick: Option<(f64, std::time::Instant)> = None;
    let mut loading_tick: Option<(f64, f64, bool)> = None;
    for command in std::iter::once(first).chain(inbox.try_iter()) {
        match command {
            Command::StartHud { .. } | Command::EndHud => {
                // Discard stale pending HUD frames at a movie lifetime boundary.
                out.retain(|queued| !matches!(queued, Command::HudTick(..)));
                out.push(command);
            }
            Command::Tick(dt, sent) => {
                tick = Some(tick.map_or((dt, sent), |(sum, first)| (sum + dt, first)));
            }
            Command::LoadingTick {
                dt,
                progress,
                ready,
            } => {
                loading_tick = Some((
                    loading_tick.map_or(dt, |(sum, _, _)| sum + dt),
                    progress,
                    ready,
                ));
            }
            Command::Loading { .. } | Command::EndLoading => {
                loading_tick = None;
                out.push(command);
            }
            Command::Cursor { .. } if matches!(out.last(), Some(Command::Cursor { .. })) => {
                *out.last_mut().unwrap() = command
            }
            // A reload or unload ends the batch's earlier frames.
            Command::Open { .. } | Command::Close => {
                tick = None;
                out.push(command);
            }
            other => out.push(other),
        }
    }
    out.extend(tick.map(|(dt, sent)| Command::Tick(dt, sent)));
    out.extend(loading_tick.map(
        |(dt, progress, ready)| Command::LoadingTick {
            dt,
            progress,
            ready,
        },
    ));
    Some(out)
}

/// The movie thread: one player at a time, rebuilt on every Open.
fn run(inbox: Receiver<Command>, outbox: Sender<Event>) {
    let mut modal = journal::Worker::default();
    let mut wheel = super::power_wheel_movie::Worker::default();
    let mut surfaces = super::flash_surface_movie::Worker::default();
    let mut loaded: Option<Loaded> = None;
    let mut hud: Option<super::hud_movie::HudMovie> = None;
    let mut hud_epoch = 0u64;
    let mut loading: Option<(
        super::loading_movie::Movie,
        Sender<Result<super::loading_movie::Frame, String>>,
    )> = None;
    let keyboard = Keyboard::default();
    let mut generation = 0u64;
    let mut serial = 0u64;
    let mut unhandled = Vec::new();
    let mut prepared: Option<Prepared> = None;
    // The last frame sent; it is sent again while nothing changed the movie
    // (no tick, input, notification or request), and keeps its uploaded vertices.
    let mut last_frame: Option<FlashFrame> = None;
    while let Some(commands) = batch(&inbox) {
        let mut changed = false;
        for command in commands {
            match command {
                Command::PowerWheel(command) => wheel.command(command, &mut generation),
                Command::Surface(command) => surfaces.command(command, &mut generation),
                Command::Modal(command) => {
                    let cleared = matches!(&command.operation, journal::Operation::Clear);
                    let epoch = command.epoch;
                    modal.command(command, &mut generation, &outbox);
                    if cleared {
                        super::ui_lifecycle_diagnostics::boundary("modal-cleared", epoch);
                    }
                }
                Command::Shutdown => return,
                Command::StartHud { screen, epoch } => {
                    hud_epoch = epoch;
                    generation += 1;
                    let result = installed_catalog().and_then(|catalog| {
                        let base = installation::game_base().map_err(|e| e.to_string())?;
                        let language = lang::read_text_language(&base)?;
                        super::hud_movie::HudMovie::load(&catalog, language, screen, generation)
                    });
                    match result {
                        Ok(movie) => {
                            let _ = outbox.send(Event::HudReady(epoch, movie.interval()));
                            hud = Some(movie);
                        }
                        Err(error) => {
                            let _ = outbox.send(Event::HudFailed(epoch, error));
                        }
                    }
                }
                Command::HudTick(dt, force, heading) => {
                    if let Some(movie) = hud.as_mut() {
                        if let Err(error) = movie.update_damage_feedback(heading) {
                            warn!("HUD damage locator: {error}");
                        }
                        match movie.frame(dt, force) {
                            Ok((frame, sounds, ticked)) => {
                                for sound in sounds {
                                    let _ = outbox.send(Event::HudSound(hud_epoch, sound));
                                }
                                let notified = movie.take_notified_tasks();
                                if !notified.is_empty() {
                                    let _ =
                                        outbox.send(Event::HudTasksNotified(hud_epoch, notified));
                                }
                                let _ = outbox.send(Event::HudFrame(hud_epoch, frame, ticked));
                            }
                            Err(error) => {
                                hud = None;
                                let _ = outbox.send(Event::HudFailed(hud_epoch, error));
                            }
                        }
                    } else {
                        let _ = outbox.send(Event::HudFailed(
                            hud_epoch,
                            "HUD player is unavailable".into(),
                        ));
                    }
                }
                Command::HudInteraction(value) => {
                    if let Some(movie) = hud.as_mut() {
                        if let Err(error) = movie.interaction(value) {
                            warn!("HUD interaction: {error}");
                        }
                    }
                }
                Command::HudOxygen(value) => {
                    if let Some(movie) = hud.as_mut() {
                        if let Err(error) = movie.oxygen(value) {
                            warn!("HUD oxygen: {error}");
                        }
                    }
                }
                Command::HudHealth(value) => {
                    if let Some(movie) = hud.as_mut() {
                        if let Err(error) = movie.health(value) {
                            warn!("HUD health: {error}");
                        }
                    }
                }
                Command::HudMana(value) => {
                    if let Some(movie) = hud.as_mut() {
                        if let Err(error) = movie.mana(value) {
                            warn!("HUD mana: {error}");
                        }
                    }
                }
                Command::HudDamage(epoch, hit, heading) => {
                    if let Some(movie) = hud.as_mut().filter(|_| epoch == hud_epoch) {
                        if let Err(error) = movie.damage_hit(hit, heading) {
                            warn!("HUD damage feedback: {error}");
                        }
                    }
                }
                Command::HudEquipment(value) => {
                    if let Some(movie) = hud.as_mut() {
                        if let Err(error) = movie.equipment(value) {
                            warn!("HUD equipment: {error}");
                        }
                    }
                }
                Command::HudShortcuts(epoch, update) => {
                    if let Some(movie) = hud.as_mut().filter(|_| epoch == hud_epoch) {
                        if let Err(error) = movie.shortcuts(update) {
                            warn!("HUD shortcuts: {error}");
                        }
                    }
                }
                Command::HudPickup(epoch, value) => {
                    if let Some(movie) = hud.as_mut().filter(|_| epoch == hud_epoch) {
                        if let Err(error) = movie.pickup(value) {
                            warn!("HUD pickup notice: {error}");
                        }
                    }
                }
                Command::HudMarkers(markers) => {
                    if let Some(movie) = hud.as_mut() {
                        if let Err(error) = movie.markers(&markers) {
                            warn!("HUD objective markers: {error}");
                        }
                    }
                    let _ = outbox.send(Event::HudMarkersReturned(hud_epoch, markers));
                }
                Command::HudObjectives(updates) => {
                    if let Some(movie) = hud.as_mut() {
                        movie.queue_objectives(updates);
                    }
                }
                Command::HudAdmission(value) => {
                    if let Some(movie) = hud.as_mut() {
                        movie.inactivity_admission(value);
                    }
                }
                Command::EndHud => {
                    hud = None;
                    modal.clear();
                    wheel.clear();
                }
                Command::Loading {
                    screen,
                    map,
                    frames,
                } => {
                    generation += 1;
                    match super::loading_movie::Movie::load(screen, &map, generation) {
                        Ok(movie) => loading = Some((movie, frames)),
                        Err(error) => {
                            let _ = frames.send(Err(error));
                        }
                    }
                }
                Command::LoadingTick {
                    dt,
                    progress,
                    ready,
                } => {
                    if let Some((movie, frames)) = loading.as_mut() {
                        let _ = frames.send(movie.frame(dt, progress, ready));
                    }
                }
                Command::LoadingKey { down, vk } => {
                    if let Some((movie, frames)) = loading.as_mut() {
                        if let Err(e) = movie.key(down, vk) {
                            let _ = frames.send(Err(e));
                        }
                    }
                }
                Command::LoadingButton { down, button } => {
                    if let Some((movie, frames)) = loading.as_mut() {
                        if let Err(e) = movie.mouse_button(down, button) {
                            let _ = frames.send(Err(e));
                        }
                    }
                }
                Command::EndLoading => {
                    loading = None;
                    super::ui_lifecycle_diagnostics::boundary("loading-closed", hud_epoch);
                }
                Command::Prepare { screen } => {
                    if loaded.is_none() && prepared.as_ref().is_none_or(|p| p.screen != screen) {
                        match prepare(screen) {
                            Ok(p) => prepared = Some(p),
                            Err(e) => warn!("Pause movie: {e}"),
                        }
                    }
                    crate::loading::complete(PAUSE_GATE);
                }
                Command::Open { screen } => {
                    generation += 1;
                    last_frame = None;
                    match load(screen, prepared.take()) {
                        Ok(l) => loaded = Some(l),
                        Err(e) => {
                            let _ = outbox.send(Event::Failed(e));
                        }
                    }
                }
                Command::Close => {
                    loaded = None;
                    // 1410298b0 closes the movie and its draw ownership. Only an
                    // actually submitted frame may outlive it, not this reuse slot.
                    last_frame = None;
                    super::ui_lifecycle_diagnostics::boundary("pause-closed", hud_epoch);
                }
                Command::DebugDump { window } => {
                    let Some(l) = loaded.as_mut() else { continue };
                    let mut out = format!("window {window:?}\n== pause movie\n");
                    if let Some(stage) = l.player.state.borrow().stage.clone() {
                        crate::flash::display::debug_tree(&stage, 0, &mut out);
                    }
                    if let Some(g) = l.pause.boxes.global() {
                        out.push_str("== message box movie\n");
                        if let Some(stage) = g.state.borrow().stage.clone() {
                            crate::flash::display::debug_tree(&stage, 0, &mut out);
                        }
                    }
                    if let Some(frame) = &last_frame {
                        out.push_str(&format!(
                            "== draw list: {} batches, {} vertices, {} layers\n",
                            frame.list.batches.len(),
                            frame.list.vertices.len(),
                            frame.list.layers.len()
                        ));
                        for (i, b) in frame.list.batches.iter().enumerate() {
                            let verts = &frame.list.vertices
                                [b.first as usize..(b.first + b.count) as usize];
                            let (mut x0, mut y0, mut x1, mut y1) =
                                (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                            for v in verts {
                                x0 = x0.min(v.position[0]);
                                y0 = y0.min(v.position[1]);
                                x1 = x1.max(v.position[0]);
                                y1 = y1.max(v.position[1]);
                            }
                            out.push_str(&format!("batch {i}: {:?} blend {} count {} stencil test {} set {} clear {} bounds [{x0:.1} {y0:.1} {x1:.1} {y1:.1}] mul {:?}\n", b.texture, b.blend, b.count, b.stencil_test, b.stencil_set, b.stencil_clear, verts.first().map(|v| v.mul)));
                        }
                        for l in &frame.list.layers {
                            out.push_str(&format!(
                                "layer {}..{} bounds {:?} filters {:?}\n",
                                l.first, l.end, l.bounds, l.filters
                            ));
                        }
                    }
                    let directory = super::state::diagnostic_directory("flash-dumps");
                    let path = directory.join(format!(
                        "flash-{}x{}-{}.txt",
                        window.0,
                        window.1,
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_millis())
                    ));
                    match std::fs::create_dir_all(&directory)
                        .and_then(|_| std::fs::write(&path, out))
                    {
                        Ok(()) => info!("Flash dump written to {}", path.display()),
                        Err(e) => warn!("Flash dump {}: {e}", path.display()),
                    }
                }
                Command::Key { down, key } => {
                    let Some(l) = loaded.as_mut() else { continue };
                    if down && !l.pressed.is_some_and(|k| k < 0xe0) {
                        l.pressed = Some(key);
                    }
                    // `FUN_140033740`: engine keys as virtual keys (`FUN_140032f20`), keyLocation 0.
                    let vk = keyboard.virtual_key(key).unwrap_or(key);
                    changed = true;
                    let target = l.target();
                    if let Err(e) = target.key_event(down, vk, 0) {
                        warn!("Pause movie key: {}", target.describe(&e));
                    }
                    report_uncaught(target, "Pause");
                }
                Command::Cursor { x, y } => {
                    let Some(l) = loaded.as_mut() else { continue };
                    // Moves of more than 0.1 movie pixel move `mouseCursor` and send
                    // the Iggy move event.
                    if (l.cursor.0 - x).abs() > 0.1 || (l.cursor.1 - y).abs() > 0.1 {
                        l.cursor = (x, y);
                        changed = true;
                        let target = l.target();
                        let moved = target
                            .set_value("mouseCursor.x", x.into())
                            .and_then(|_| target.set_value("mouseCursor.y", y.into()))
                            .and_then(|_| target.mouse_move(x, y));
                        if let Err(e) = moved {
                            warn!("Pause movie cursor: {}", target.describe(&e));
                        }
                        report_uncaught(target, "Pause");
                    }
                }
                Command::MouseButton { code, down } => {
                    let Some(l) = loaded.as_mut() else { continue };
                    if down && l.pressed.is_none() {
                        l.pressed = Some(code);
                    }
                    changed = true;
                    // The Iggy button event first (left/right/middle), then
                    // `IG_OnMouseEvent(code, state)` for every button.
                    let target = l.target();
                    let mut result = Ok(());
                    if (0xe0..=0xe2).contains(&code) {
                        result = target.mouse_button((code - 0xe0) as u8, down);
                    }
                    let state = if down { 1.0 } else { 0.0 };
                    let result = result.and_then(|_| {
                        target
                            .call_path_method(
                                "inputsManager.mouseHandler",
                                "IG_OnMouseEvent",
                                &[(code as f64).into(), state.into()],
                            )
                            .map(|_| ())
                    });
                    if let Err(e) = result {
                        warn!("Pause movie mouse: {}", target.describe(&e));
                    }
                    report_uncaught(target, "Pause");
                }
                Command::Wheel(delta) => {
                    let Some(l) = loaded.as_mut() else { continue };
                    changed = true;
                    let target = l.target();
                    if let Err(e) = target.mouse_wheel(delta) {
                        warn!("Pause movie wheel: {}", target.describe(&e));
                    }
                    report_uncaught(target, "Pause");
                }
                Command::Tick(dt, _sent) => {
                    let Some(l) = loaded.as_mut() else { continue };
                    // `IggyPlayerReadyToTick`/`FUN_141021b40`: one tick per frame interval.
                    l.pending += dt;
                    if l.pending >= l.frame_interval {
                        changed = true;
                        let step = l.pending.min(l.frame_interval);
                        l.pending = (l.pending - l.frame_interval).max(0.0);
                        if let Err(e) = l.player.tick(step) {
                            warn!("Pause movie tick: {}", l.player.describe(&e));
                        }
                        report_uncaught(&mut l.player, "Pause");
                        if let Some(g) = l.pause.boxes.global() {
                            if let Err(e) = g.tick(step) {
                                warn!("Message box movie tick: {}", g.describe(&e));
                            }
                            report_uncaught(g, "Global");
                        }
                    }
                    let pressed = l.pressed.take();
                    changed |= pressed.is_some();
                    let handled = l.pause.update(&mut l.player, pressed).and_then(|mut r| {
                        r.extend(
                            l.pause
                                .handle_notifications(&mut l.player, &mut unhandled)?,
                        );
                        r.extend(
                            l.pause
                                .handle_global_notifications(&mut l.player, &mut unhandled)?,
                        );
                        Ok(r)
                    });
                    match handled {
                        Ok(requests) => {
                            changed |= !requests.is_empty();
                            for request in requests {
                                match request {
                                    Request::Resume => {
                                        let _ = outbox.send(Event::Resume);
                                    }
                                    Request::Quit => {
                                        let _ = outbox.send(Event::Quit);
                                    }
                                    Request::ScreenFx(on) => {
                                        let _ = outbox.send(Event::ScreenFx(on));
                                    }
                                    Request::SoundEvent(id) => {
                                        let _ = outbox.send(Event::Sound(id));
                                    }
                                    Request::Save { command, slot } => {
                                        let _ = outbox.send(Event::SaveCommand(command, slot));
                                    }
                                    // The window follows the cvars (`display_settings`).
                                    Request::DisplayChanged => {}
                                    // `FUN_140033b50` / `FUN_140034360`.
                                    Request::Focus(movie, true) => l.focus.push(movie),
                                    Request::Focus(movie, false) => l.focus.retain(|m| *m != movie),
                                    Request::GlobalChanged => {
                                        generation += 1;
                                        l.global_cache = render::Cache::default();
                                        if let (Ok(catalog), Some((global, _))) = (
                                            installed_catalog(),
                                            l.pause.boxes.global_with_resources(),
                                        ) {
                                            let stage = global.state.borrow().stage_size;
                                            let display = (l.screen.0 as u32, l.screen.1 as u32);
                                            l.global_cache.set_font_caching(
                                                pause_state::font_caching(
                                                    &catalog,
                                                    crate::gameplay::message_box::MOVIE,
                                                    stage,
                                                    display,
                                                ),
                                            );
                                        }
                                        if let Err(e) = l.rebuild_images() {
                                            warn!("Message box movie: {e}");
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => warn!("Pause movie: {e}"),
                    }
                    changed |= !unhandled.is_empty();
                    for name in unhandled.drain(..) {
                        debug!("Pause movie notification not handled yet: {name}");
                    }
                    let frame = match last_frame
                        .as_ref()
                        .filter(|f| !changed && f.generation == generation)
                    {
                        Some(f) => f.clone(),
                        None => {
                            let mut list =
                                render::draw_list_cached(&l.player.vm, &mut l.draw_cache);
                            if let Some(g) = l.pause.boxes.global() {
                                // The message box player is replaced on GlobalChanged.
                                render::stack(
                                    &mut list,
                                    render::draw_list_cached(&g.vm, &mut l.global_cache),
                                );
                            }
                            serial += 1;
                            FlashFrame {
                                game_images: Default::default(),
                                list: Arc::new(list),
                                images: l.images.clone(),
                                generation,
                                serial,
                            }
                        }
                    };
                    last_frame = Some(frame.clone());
                    changed = false;
                    let _ = outbox.send(Event::Frame(frame));
                }
            }
        }
    }
}

/// The PAUSE binding opens the pause state; while it is open the game is
/// paused, keys go to the movie and its draw list is published for the UI
/// pass. `ResumeGame` from the movie closes it.
#[allow(clippy::too_many_arguments)]
pub fn update_pause_menu(
    mut menu: NonSendMut<PauseMenu>,
    loading: Res<super::loading_screen::Acquisition>,
    input_events: (
        MessageReader<KeyboardInput>,
        MessageReader<bevy::input::gamepad::GamepadButtonStateChangedEvent>,
    ),
    mut buttons: MessageReader<MouseButtonInput>,
    mut wheels: MessageReader<MouseWheel>,
    time: Res<Time>,
    windows: Query<&Window>,
    mut cursors: Query<(Entity, &mut CursorOptions)>,
    mut paused: ResMut<GamePaused>,
    mut frame: ResMut<FlashUiFrame>,
    mut exit: MessageWriter<AppExit>,
    mut screen_fx: Option<ResMut<super::pause_fx::PauseScreenFx>>,
    mut sound_events: MessageWriter<super::audio::SoundEvent>,
    mut image_service: super::resident_images::UiImageService,
    hud_data: (
        Option<Res<super::interaction_focus::FocusedInteraction>>,
        Option<Res<super::heart::Hearts>>,
        Option<ResMut<super::player::PlayerState>>,
        Option<ResMut<super::interaction_focus::DiscoveredDocuments>>,
        Option<ResMut<super::physics_scene::PhysicsScene>>,
        Option<Res<crate::frame_profile::CpuFrameProfile>>,
        ResMut<super::save_coordinator::SaveCoordinator>,
    ),
    mut journal_data: journal::Data,
) {
    let menu = &mut *menu;
    let (mut keys, mut gamepad) = input_events;
    let (
        focused,
        hearts,
        mut player_state,
        mut documents,
        mut physics_scene,
        profile,
        mut save_coordinator,
    ) = hud_data;
    let modal_screen = windows.iter().next().map_or((1920, 1080), |window| {
        pause_state::screen_size(
            (window.physical_width(), window.physical_height()),
            (window.physical_width(), window.physical_height()),
        )
    });
    if menu.hud_interval > 0.0 && !menu.hud_objectives.is_empty() {
        let updates = std::mem::take(&mut menu.hud_objectives);
        let _ = menu.commands.send(Command::HudObjectives(updates));
    }
    if !super::loading_screen::is_loading(&loading) && !menu.power_wheel_open {
        if let Err(error) = menu.modal.update(
            menu.hud_epoch,
            modal_screen,
            &mut journal_data,
            player_state
                .as_deref_mut()
                .and_then(|runtime| runtime.player.as_mut()),
            &menu.commands,
            time.delta_secs_f64(),
            menu.open,
        ) {
            warn!("Journal/reading state: {error}");
        }
    }
    let hud_starting = !super::loading_screen::is_loading(&loading) && !menu.hud_started;
    if hud_starting {
        let size = windows
            .iter()
            .next()
            .map_or((1920, 1080), |w| (w.physical_width(), w.physical_height()));
        if let Err(error) = menu.commands.send(Command::StartHud {
            screen: pause_state::screen_size(size, size),
            epoch: menu.hud_epoch,
        }) {
            menu.hud_failed = true;
            warn!("HUD request could not reach its worker: {error}");
        }
        menu.hud_started = true;
    }
    // The Heart sensor is ambient context. A concrete focused object owns the
    // one HUD interaction slot until that focus is gone. Publishing both
    // independently lets the asynchronous movie combine a stale Heart title
    // with the new object's action, which is how edible pickups were shown as
    // rune/amulet prompts.
    let heart_prompt = focused
        .as_ref()
        .is_none_or(|focus| focus.current.is_none())
        && hearts
            .as_ref()
            .is_some_and(|owner| owner.nearby_message());
    let focus_changed = focused.as_ref().is_some_and(|focus| focus.is_changed())
        || (focused.is_none() && menu.hud_interaction.is_some())
        || heart_prompt != menu.hud_heart_prompt;
    if menu.hud_started
        && !menu.hud_failed
        && !super::loading_screen::is_loading(&loading)
        && (hud_starting || focus_changed)
    {
        let interaction = focused
            .as_ref()
            .and_then(|focus| focus.current.as_ref())
            .map(|prompt| super::hud_movie::Interaction {
                entity: prompt.entity.clone(),
                kind: prompt.interaction_type,
                action_label: prompt.usage_text.clone(),
                game_action: prompt.binding.clone(),
                name: prompt.name.clone(),
                name_postfix: prompt.name_postfix.clone(),
                hold: prompt.hold,
                locked: prompt.locked,
            })
            .or_else(|| heart_prompt.then(|| super::hud_movie::Interaction {
                entity: "heart_sensor".to_owned(),
                kind: 0,
                action_label: String::new(),
                game_action: String::new(),
                name: "There is a rune or amulet nearby".to_owned(),
                name_postfix: String::new(),
                hold: false,
                locked: false,
            }));
        if interaction != menu.hud_interaction {
            let _ = menu
                .commands
                .send(Command::HudInteraction(interaction.clone()));
            menu.hud_interaction = interaction;
            menu.hud_force = true;
        }
        menu.hud_heart_prompt = heart_prompt;
    }
    if menu.hud_started
        && !menu.hud_failed
        && !menu.open
        && !menu.power_wheel_open
        && menu.modal.active.is_none()
        && !super::loading_screen::is_loading(&loading)
        && (menu.hud_interval > 0.0 || menu.hud_force)
    {
        let player = player_state
            .as_ref()
            .and_then(|state| state.player.as_ref());
        let oxygen = player.map(|player| {
            let underwater = player.is_underwater();
            super::hud_movie::Oxygen {
                underwater,
                breath: if underwater { player.breath() } else { 0.0 },
            }
        });
        if oxygen.map(|value| value.underwater) != menu.hud_oxygen.map(|value| value.underwater) {
            menu.hud_force = true;
        }
        menu.hud_elapsed += time.delta_secs_f64();
        menu.hud_phase += time.delta_secs_f64();
        let due = menu.hud_interval > 0.0 && menu.hud_phase >= menu.hud_interval;
        if !menu.hud_in_flight && (menu.hud_force || due) {
            if due {
                menu.hud_phase -= menu.hud_interval;
            }
            if let Ok(mut mailbox) = menu.hud_notifications.lock() {
                while let Some(pickup) = mailbox.pending.front() {
                    if menu
                        .commands
                        .send(Command::HudPickup(menu.hud_epoch, pickup.clone()))
                        .is_err()
                    {
                        break;
                    }
                    mailbox.pending.pop_front();
                }
            }
            if oxygen != menu.hud_oxygen {
                let _ = menu.commands.send(Command::HudOxygen(oxygen));
                menu.hud_oxygen = oxygen;
            }
            if let Some(player) = player {
                if let Some(inventory) = documents.as_deref() {
                    let preview = inventory.shortcut_preview().is_some();
                    let state = (inventory.shortcut_input, preview);
                    if state != menu.hud_shortcuts {
                        let update = super::hud_movie::shortcuts::snapshot(
                            player,
                            inventory,
                            menu.hud_shortcuts,
                        );
                        let _ = menu
                            .commands
                            .send(Command::HudShortcuts(menu.hud_epoch, update));
                        menu.hud_shortcuts = state;
                    }
                    let equipment = super::hud_movie::equipment_snapshot(player, inventory);
                    if menu.hud_equipment != Some(equipment) {
                        let _ = menu.commands.send(Command::HudEquipment(equipment));
                        menu.hud_equipment = Some(equipment);
                    }
                }
                let admitted = player.possession_state() == Some(14)
                    && !player
                        .active_player_states()
                        .iter()
                        .any(|state| matches!(state.0, 26 | 39 | 44 | 56 | 60 | 62 | 63));
                if Some(admitted) != menu.hud_admission {
                    let _ = menu.commands.send(Command::HudAdmission(admitted));
                    menu.hud_admission = Some(admitted);
                }
                if let (Some(powers), Some(documents)) =
                    (journal_data.powers.as_deref(), documents.as_deref())
                {
                    let (current, maximum, regen_target, extension, suppressed, lock_flags) =
                        player.mana_hud_values();
                    let has_mark = powers.has_mark(documents);
                    let mana = super::hud_movie::Mana {
                        current,
                        maximum,
                        regen_target,
                        extension,
                        suppressed,
                        lock_flags,
                        has_mark,
                    };
                    if Some(mana) != menu.hud_mana {
                        let _ = menu.commands.send(Command::HudMana(mana));
                        menu.hud_mana = Some(mana);
                    }
                }
                if let Some((current, maximum, projected, low, extensions)) = player.health_hud() {
                    let health = super::hud_movie::Health {
                        current,
                        maximum,
                        projected,
                        low,
                        extensions,
                    };
                    if Some(health) != menu.hud_health {
                        let _ = menu.commands.send(Command::HudHealth(health));
                        menu.hud_health = Some(health);
                    }
                }
            }
            let elapsed = std::mem::take(&mut menu.hud_elapsed);
            let force = std::mem::take(&mut menu.hud_force);
            let heading = player.map_or(0., |player| {
                let forward = player.physics.axis().x_axis;
                forward.y.atan2(forward.x)
            });
            if let Some(scene) = physics_scene.as_deref_mut() {
                for hit in std::mem::take(&mut scene.damage_feedback)
                    .into_iter()
                    .flatten()
                {
                    let _ = menu
                        .commands
                        .send(Command::HudDamage(menu.hud_epoch, hit, heading));
                }
            }
            match menu
                .commands
                .send(Command::HudTick(elapsed, force, heading))
            {
                Ok(()) => {
                    menu.hud_in_flight = true;
                    menu.hud_in_flight_force = force;
                    menu.hud_in_flight_before_ready = menu.hud_interval <= 0.0;
                }
                Err(error) => {
                    menu.hud_failed = true;
                    warn!("HUD worker unavailable: {error}");
                }
            }
        }
    }
    for input in keys.read() {
        if menu.power_wheel_open {
            continue;
        }
        if super::loading_screen::is_loading(&loading) {
            continue;
        }
        // Engine keyboard events do not repeat.
        if input.repeat {
            continue;
        }
        // Diagnostic: F11 dumps the open menu; the key still reaches the movie.
        if menu.open && input.key_code == KeyCode::F11 && input.state == ButtonState::Pressed {
            let window = windows
                .iter()
                .next()
                .map_or((0, 0), |w| (w.physical_width(), w.physical_height()));
            let _ = menu.commands.send(Command::DebugDump { window });
        }
        let Some(key) = super::engine_keys::engine_key(input.key_code) else {
            continue;
        };
        let down = input.state == ButtonState::Pressed;
        if menu.modal.active.is_some() {
            menu.modal.input(
                menu.hud_epoch,
                journal::Operation::Key { down, key },
                &menu.commands,
            );
        } else if down
            && !menu.open
            && crate::platform::console::shared()
                .read()
                .bindings
                .keys_for_action(bindings::IN_GAME, 44)
                .contains(&key)
        {
            if let Err(error) = menu.modal.open_journal(
                menu.hud_epoch,
                modal_screen,
                &mut journal_data,
                documents.as_deref(),
                &menu.commands,
            ) {
                warn!("Journal: {error}");
            }
        } else if menu.open {
            let _ = menu.commands.send(Command::Key { down, key });
        } else if down
            && crate::platform::console::shared()
                .read()
                .bindings
                .keys_for_action(bindings::IN_GAME, PAUSE_ACTION)
                .contains(&key)
        {
            // `SwitchState(GAME_LOGIC_STATE_PAUSE)`; the UI renders at window size.
            let size = windows
                .iter()
                .next()
                .map_or((1920, 1080), |w| (w.physical_width(), w.physical_height()));
            let screen = pause_state::screen_size(size, size);
            if let Err(error) = menu.modal.begin_pause(&mut journal_data) {
                warn!("Pause: {error}");
                continue;
            }
            let _ = menu.commands.send(Command::Open { screen });
            menu.open = true;
            menu.ready = false;
            // The prepared player is used up; prepare again after closing.
            menu.prepared_for = None;
        }
    }
    // Controller entry uses the same configured action owner as keyboard.
    // Movie navigation still follows its own supported input callbacks.
    for event in gamepad.read() {
        if menu.power_wheel_open {
            continue;
        }
        let Some(key) = super::engine_keys::gamepad_key(event.button) else {
            continue;
        };
        if event.state != ButtonState::Pressed || menu.open || menu.modal.active.is_some() {
            continue;
        }
        if crate::platform::console::shared().read().bindings.sets[bindings::IN_GAME][key as usize]
            .action
            != 44
        {
            continue;
        }
        if super::loading_screen::is_loading(&loading) {
            continue;
        }
        if let Err(error) = menu.modal.open_journal(
            menu.hud_epoch,
            modal_screen,
            &mut journal_data,
            documents.as_deref(),
            &menu.commands,
        ) {
            warn!("Journal: {error}");
        }
    }
    if menu.modal.active.is_some() {
        if let Some(window) = windows.iter().next() {
            if let Some(cursor) = window.cursor_position() {
                menu.modal.input(
                    menu.hud_epoch,
                    journal::Operation::Cursor {
                        x: cursor.x as f64 * 1920.0 / window.width() as f64,
                        y: cursor.y as f64 * 1080.0 / window.height() as f64,
                    },
                    &menu.commands,
                );
            }
        }
        for button in buttons.read() {
            let button_id = match button.button {
                MouseButton::Left => 0,
                MouseButton::Right => 1,
                MouseButton::Middle => 2,
                MouseButton::Back => 3,
                MouseButton::Forward => 4,
                MouseButton::Other(id) if id < 7 => id as u8,
                _ => continue,
            };
            menu.modal.input(
                menu.hud_epoch,
                journal::Operation::Button {
                    down: button.state == ButtonState::Pressed,
                    button: button_id,
                },
                &menu.commands,
            );
        }
        for wheel in wheels.read() {
            let delta = match wheel.unit {
                MouseScrollUnit::Line => wheel.y as i32,
                MouseScrollUnit::Pixel => (wheel.y / 120.0) as i32,
            };
            if delta != 0 {
                menu.modal.input(
                    menu.hud_epoch,
                    journal::Operation::Wheel(delta.signum()),
                    &menu.commands,
                );
            }
        }
    } else if menu.open {
        if let Some(window) = windows.iter().next() {
            // The UI fills the window: movie pixels = window pixels × 1920 / width.
            if let Some(c) = window.cursor_position() {
                let x = c.x as f64 * 1920.0 / window.width() as f64;
                let y = c.y as f64 * 1080.0 / window.height() as f64;
                let _ = menu.commands.send(Command::Cursor { x, y });
            }
        }
        for b in buttons.read() {
            // DirectInput buttons 0..6 are engine codes 0xe0..0xe6.
            let code = match b.button {
                MouseButton::Left => 0xe0,
                MouseButton::Right => 0xe1,
                MouseButton::Middle => 0xe2,
                MouseButton::Back => 0xe3,
                MouseButton::Forward => 0xe4,
                MouseButton::Other(n) if n < 7 => 0xe0 + n as u32,
                _ => continue,
            };
            let _ = menu.commands.send(Command::MouseButton {
                code,
                down: b.state == ButtonState::Pressed,
            });
        }
        for w in wheels.read() {
            let notches = match w.unit {
                MouseScrollUnit::Line => w.y as i32,
                MouseScrollUnit::Pixel => (w.y / 120.0) as i32,
            };
            if notches != 0 {
                let _ = menu.commands.send(Command::Wheel(notches.signum()));
            }
        }
        let _ = menu.commands.send(Command::Tick(
            time.delta_secs_f64(),
            std::time::Instant::now(),
        ));
    } else {
        buttons.clear();
        wheels.clear();
    }
    // The game ticks its Flash players within the frame, so this frame shows
    // this frame's input: once the movie is loaded, wait for the draw list
    // of the tick just sent.
    menu.modal.tick(menu.hud_epoch, &menu.commands);
    let mut framed = false;
    let mut movie_wait = std::time::Duration::ZERO;
    loop {
        let event = match menu.events.try_recv() {
            Ok(e) => e,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                menu.hud_in_flight = false;
                menu.hud_failed = true;
                if !menu.open
                    && !menu.power_wheel_open
                    && menu.modal.active.is_none()
                    && !super::loading_screen::is_loading(&loading)
                {
                    frame.0 = None;
                }
                break;
            }
            Err(std::sync::mpsc::TryRecvError::Empty)
                if menu.hud_in_flight
                    && !menu.open
                    && menu.modal.active.is_none()
                    && !super::loading_screen::is_loading(&loading) =>
            {
                break
            }
            Err(std::sync::mpsc::TryRecvError::Empty)
                if (menu.open && menu.ready && !framed) || menu.hud_in_flight =>
            {
                // Host handoff: keep the native synchronous tick ordering,
                // but pump Iggy texture requests and failures while waiting.
                let wait_started = profile.as_ref().map(|_| std::time::Instant::now());
                let result = menu.events.recv_timeout(FRAME_WAIT);
                if let Some(wait_started) = wait_started {
                    movie_wait += wait_started.elapsed();
                }
                match result {
                    Ok(e) => e,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) if menu.hud_in_flight => {
                        continue
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        menu.hud_in_flight = false;
                        menu.hud_failed = true;
                        if !menu.open
                            && !menu.power_wheel_open
                            && menu.modal.active.is_none()
                            && !super::loading_screen::is_loading(&loading)
                        {
                            frame.0 = None;
                        }
                        break;
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
        };
        match event {
            Event::HudMarkersReturned(epoch, buffer) => {
                if epoch == menu.hud_epoch {
                    menu.marker_buffer = Some(buffer);
                }
            }
            Event::HudTasksNotified(epoch, ids) => {
                if epoch == menu.hud_epoch {
                    journal_data.tasks_notified(ids);
                }
            }
            Event::Modal(event) => {
                if event.epoch == menu.hud_epoch {
                    if let journal::Notification::ScreenFx(on) = &event.payload {
                        if let Some(fx) = screen_fx.as_mut() {
                            fx.requested = Some(*on);
                        }
                    }
                }
                if let Err(error) = menu.modal.event(
                    menu.hud_epoch,
                    event,
                    modal_screen,
                    &mut journal_data,
                    documents.as_deref_mut(),
                    player_state
                        .as_deref_mut()
                        .and_then(|runtime| runtime.player.as_mut()),
                    &mut frame,
                    &menu.commands,
                ) {
                    warn!("Journal/reading UI: {error}");
                }
                menu.hud_force = true;
            }
            Event::TexturePending => image_service.service(menu, &loading.catalog),
            Event::HudFrame(epoch, f, ticked) if epoch == menu.hud_epoch => {
                menu.hud_in_flight = false;
                let forced = std::mem::take(&mut menu.hud_in_flight_force);
                if std::mem::take(&mut menu.hud_in_flight_before_ready)
                    && ticked
                    && menu.hud_interval > 0.0
                {
                    // The first forced frame may tick before the host learns
                    // the authored rate. Account for that consumed phase once.
                    menu.hud_phase = (menu.hud_phase - menu.hud_interval).max(0.0);
                }
                if f.is_none() && forced {
                    menu.hud_force = true;
                }
                if !menu.open
                    && !menu.power_wheel_open
                    && menu.modal.active.is_none()
                    && !super::loading_screen::is_loading(&loading)
                {
                    if let Some(f) = f {
                        frame.0 = Some(f);
                    }
                } else if f.is_some() {
                    menu.hud_force = true;
                }
            }
            Event::HudFrame(_, _, _) => {}
            Event::HudReady(epoch, interval)
                if epoch == menu.hud_epoch
                    && menu.hud_started
                    && !super::loading_screen::is_loading(&loading)
                    && interval.is_finite()
                    && interval > 0.0 =>
            {
                menu.modal.hud_ready();
                menu.hud_interval = interval;
                menu.hud_force = true;
            }
            Event::HudReady(_epoch, _interval) => {}
            Event::HudFailed(epoch, error) if epoch == menu.hud_epoch => {
                menu.hud_in_flight = false;
                menu.hud_in_flight_force = false;
                menu.hud_in_flight_before_ready = false;
                menu.hud_failed = true;
                warn!("HUD movie unavailable: {error}");
                if !menu.open
                    && !menu.power_wheel_open
                    && menu.modal.active.is_none()
                    && !super::loading_screen::is_loading(&loading)
                {
                    frame.0 = None;
                }
            }
            Event::HudFailed(_, _) => {}
            Event::HudSound(epoch, id) | Event::ModalSound(epoch, id)
                if epoch == menu.hud_epoch && !super::loading_screen::is_loading(&loading) =>
            {
                sound_events.write(super::audio::SoundEvent(
                    crate::gameplay::sound::Request::Post {
                        event: id,
                        emitter: crate::gameplay::sound::Emitter::Menu,
                    },
                ));
            }
            Event::HudSound(_, _) | Event::ModalSound(_, _) => {}
            Event::Frame(f) if menu.open => {
                framed = true;
                menu.ready = true;
                frame.0 = Some(f);
            }
            Event::Frame(_) => {}
            Event::Resume => {
                menu.modal.end_pause(&mut journal_data);
                // `FUN_14078ca40` pops the state; OnExit unloads the movie.
                let _ = menu.commands.send(Command::Close);
                menu.open = false;
                menu.hud_force = true;
            }
            // The `quit` command ends the application.
            Event::Quit => {
                exit.write(AppExit::Success);
            }
            Event::ScreenFx(on) => {
                if let Some(fx) = screen_fx.as_mut() {
                    fx.requested = Some(on);
                }
            }
            Event::Sound(id) => {
                sound_events.write(super::audio::SoundEvent(
                    crate::gameplay::sound::Request::Post {
                        event: id,
                        emitter: crate::gameplay::sound::Emitter::Menu,
                    },
                ));
            }
            Event::SaveCommand(command, slot) => {
                menu.save_view.begin(command);
                save_coordinator.request(command, slot);
                warn!(
                    ?command,
                    state=%menu.save_view.summary(),
                    "Pause save command queued for native save coordinator"
                );
            }
            Event::Failed(e) => {
                menu.modal.end_pause(&mut journal_data);
                error!("Pause menu unavailable: {e}");
                menu.open = false;
                menu.hud_force = true;
            }
        }
    }
    if let Some(profile) = profile.as_deref() {
        profile.record_duration(crate::frame_profile::HUD_MOVIE_WAIT, movie_wait);
    }
    if !menu.open {
        // Build the next open's player while the menu is closed.
        if let Some(w) = windows.iter().next() {
            let size = (w.physical_width(), w.physical_height());
            let screen = pause_state::screen_size(size, size);
            if menu.prepared_for != Some(screen) {
                let _ = menu.commands.send(Command::Prepare { screen });
                menu.prepared_for = Some(screen);
            }
        }
    }
    // The movie draws its own cursor; the OS cursor is released and hidden
    // while the pause state is open (whether the game hides it is not traced).
    //The wheel owns its source slowdown/input lease and cursor while open.
    //Do not replace those with the Pause state's complete game-clock pause.
    if menu.power_wheel_open {
        return;
    }
    let ui_open = menu.open || menu.modal.active.is_some();
    if ui_open != paused.0 && !super::loading_screen::is_loading(&loading) {
        crate::platform::console::shared().write(|c| {
            if ui_open {
                pause_state::enter(&mut c.cvars)
            } else {
                pause_state::exit(&mut c.cvars)
            }
        });
    }
    if ui_open != menu.cursor_ui_open && !super::loading_screen::is_loading(&loading) {
        for (entity, mut cursor) in &mut cursors {
            if ui_open {
                menu.cursor_restore
                    .insert(entity, (cursor.grab_mode, cursor.visible));
                cursor.grab_mode = CursorGrabMode::None;
                cursor.visible = false;
            } else if let Some((grab_mode, visible)) = menu.cursor_restore.remove(&entity) {
                cursor.grab_mode = grab_mode;
                cursor.visible = visible;
            }
        }
        if !ui_open {
            menu.cursor_restore.clear();
        }
        menu.cursor_ui_open = ui_open;
    }
    paused.0 = ui_open || super::loading_screen::is_loading(&loading);
}

/// Run condition for gameplay input: the pause decl blocks player input
/// (`m_blockPlayerInput`, binding set EMPTY) while the pause state is active.
pub fn game_not_paused(paused: Res<GamePaused>) -> bool {
    !paused.0
}
