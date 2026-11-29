//! Run an installed Iggy movie in the rewrite's player and write a PNG of its
//! stage (CPU reference rasterizer).
//!
//! Usage: iggy-preview <movie resource> <out.png> [frames] [--call <method>]...
//!        [--pause-state] [--tree] [--debug-ignore-visibility] [--debug-language <name>]
//!        [--debug-invoke path.method=number,true,null,string@frame]
//!        [--debug-draw-data] [--debug-no-raster]
//!
//! `--pause-state` writes the pause state's data and shows the menu as the
//! game does (`gameplay::pause_state`).
use dishonored2_rust::assets::{archive::Catalog, installation, lang};
use dishonored2_rust::flash::{raster, render, Player};
use dishonored2_rust::gameplay::pause_state;
use std::env;

fn main() -> Result<(), String> {
    // Debug builds nest deep AS3 call chains on the native stack.
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(run)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "preview panicked".to_string())?
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (movie_path, out) = match (args.first(), args.get(1)) {
        (Some(m), Some(o)) => (m.clone(), o.clone()),
        _ => {
            return Err(
                "usage: iggy-preview <movie resource> <out.png> [frames] [--call <method>]..."
                    .into(),
            )
        }
    };
    let frames: u32 = args.get(2).and_then(|f| f.parse().ok()).unwrap_or(1);
    let calls: Vec<String> = args
        .windows(2)
        .filter(|w| w[0] == "--call")
        .map(|w| w[1].clone())
        .collect();
    let base = installation::game_base().map_err(|e| e.to_string())?;
    let catalog = Catalog::open(&base).map_err(|e| e.to_string())?;
    // Diagnostic: --debug-language replaces the installed text language.
    let language = match args.windows(2).find(|w| w[0] == "--debug-language") {
        Some(w) => w[1].clone(),
        None => lang::read_text_language(&base)?.to_string(),
    };
    let (mut player, resources) = Player::load_installed(&catalog, &language, &movie_path)?;
    let frame_rate = player.state.borrow().frame_rate;
    let size = player.state.borrow().stage_size;
    // `--debug-set-cvar NAME=VALUE` sets a cvar of the shared console first
    // (the client's come from the user's config).
    for w in args.windows(2).filter(|w| w[0] == "--debug-set-cvar") {
        if let Some((name, value)) = w[1].split_once('=') {
            dishonored2_rust::platform::console::shared().write(|c| {
                if let Some(i) = c.cvars.find(name) {
                    c.cvars.set(i, Some(value), true);
                }
            });
        }
    }
    let mut pause = None;
    if args.iter().any(|a| a == "--pause-state") {
        // The preview renders at stage size, so the RGB and viewport sizes match.
        let screen = pause_state::screen_size(
            (size.0 as u32, size.1 as u32),
            (size.0 as u32, size.1 as u32),
        );
        pause_state::file_ready(&mut player, screen)?;
        // `--map <maps/....map>` stands in for the level the client loaded.
        if let Some(w) = args.windows(2).find(|w| w[0] == "--map") {
            dishonored2_rust::gameplay::map_info::set_current_map(&w[1]);
        }
        let state = pause_state::current_state(&player, &language, &catalog);
        // The preview never writes the user's config.
        let global_base = base.clone();
        let global_language = language.clone();
        let load_global = Box::new(move || {
            let catalog = Catalog::open(&global_base).map_err(|e| e.to_string())?;
            let (mut g, resources) = Player::load_installed(
                &catalog,
                &global_language,
                dishonored2_rust::gameplay::message_box::MOVIE,
            )?;
            pause_state::file_ready(&mut g, screen)?;
            Ok((g, resources))
        });
        let mut p =
            pause_state::Pause::new(&mut player, &catalog, &base, state, None, load_global)?;
        p.on_flash_loaded(&mut player)?;
        p.show(&mut player)?;
        pause = Some(p);
    }
    for call in &calls {
        player
            .call_root_method(call, &[])
            .map_err(|e| format!("{call}: {}", player.describe(&e)))?;
    }
    // Diagnostic input: `--debug-click X,Y@FRAME` clicks the left button at
    // movie pixel (X, Y); `--debug-notify NAME=NUMBER@FRAME` queues a movie
    // notification as if the AS3 had sent it; `--debug-key CODE@FRAME`
    // presses an engine key (the options key capture reads it).
    let at = |flag: &str| -> Vec<(u32, String)> {
        args.windows(2)
            .filter(|w| w[0] == flag)
            .filter_map(|w| {
                w[1].rsplit_once('@')
                    .and_then(|(v, f)| Some((f.parse().ok()?, v.to_string())))
            })
            .collect()
    };
    let clicks = at("--debug-click");
    // `--debug-move X,Y@FRAME` moves the mouse without clicking.
    let moves = at("--debug-move");
    let notifies = at("--debug-notify");
    let keys = at("--debug-key");
    // `--debug-set PATH=NUMBER@FRAME` sets a movie value (as a user edit would).
    let sets = at("--debug-set");
    let invokes = at("--debug-invoke");
    let mut unhandled = Vec::new();
    for frame in 0..frames {
        for (_, xy) in clicks.iter().filter(|c| c.0 == frame) {
            let (x, y) = xy.split_once(',').ok_or("--debug-click X,Y@FRAME")?;
            let (x, y): (f64, f64) = (
                x.parse().map_err(|_| "click x")?,
                y.parse().map_err(|_| "click y")?,
            );
            // Input goes to the top focus entry: an open box's global movie.
            let target = match pause.as_mut().and_then(|p| p.boxes.global()) {
                Some(g) => g,
                None => &mut player,
            };
            target.mouse_move(x, y).map_err(|e| target.describe(&e))?;
            target
                .mouse_button(0, true)
                .map_err(|e| target.describe(&e))?;
            target
                .mouse_button(0, false)
                .map_err(|e| target.describe(&e))?;
        }
        for (_, xy) in moves.iter().filter(|c| c.0 == frame) {
            let (x, y) = xy.split_once(',').ok_or("--debug-move X,Y@FRAME")?;
            let (x, y): (f64, f64) = (
                x.parse().map_err(|_| "move x")?,
                y.parse().map_err(|_| "move y")?,
            );
            let target = match pause.as_mut().and_then(|p| p.boxes.global()) {
                Some(g) => g,
                None => &mut player,
            };
            target.mouse_move(x, y).map_err(|e| target.describe(&e))?;
        }
        for (_, n) in notifies.iter().filter(|c| c.0 == frame) {
            let (name, arg) = n.split_once('=').unwrap_or((n.as_str(), ""));
            let args = arg
                .parse::<f64>()
                .map(|v| vec![v.into()])
                .unwrap_or_default();
            player
                .state
                .borrow_mut()
                .notifications
                .push((name.to_string(), args));
        }
        for (_, a) in sets.iter().filter(|c| c.0 == frame) {
            let (path, v) = a.split_once('=').ok_or("--debug-set PATH=NUMBER@FRAME")?;
            let v: f64 = v.parse().map_err(|_| "--debug-set value")?;
            player
                .set_value(path, v.into())
                .map_err(|e| player.describe(&e))?;
        }
        for (_, invocation) in invokes.iter().filter(|c| c.0 == frame) {
            let (method, arguments) = invocation.split_once('=').unwrap_or((invocation, ""));
            let arguments = if arguments.is_empty() {
                Vec::new()
            } else {
                arguments
                    .split(',')
                    .map(|argument| {
                        use dishonored2_rust::flash::avm2::value::Value;
                        match argument.trim() {
                            "true" => true.into(),
                            "false" => false.into(),
                            "null" => Value::Null,
                            value => value
                                .parse::<f64>()
                                .map(Into::into)
                                .unwrap_or_else(|_| value.trim_matches('"').into()),
                        }
                    })
                    .collect()
            };
            let result = match method.rsplit_once('.') {
                Some((path, method)) => player.call_path_method(path, method, &arguments),
                None => player.call_root_method(method, &arguments),
            };
            result.map_err(|e| format!("{method}: {}", player.describe(&e)))?;
        }
        let pressed = keys
            .iter()
            .find(|k| k.0 == frame)
            .and_then(|k| k.1.parse::<u32>().ok());
        player
            .tick(1.0 / frame_rate)
            .map_err(|e| format!("frame {frame}: {}", player.describe(&e)))?;
        if let Some(p) = pause.as_mut() {
            if let Some(g) = p.boxes.global() {
                g.tick(1.0 / frame_rate)
                    .map_err(|e| format!("global frame {frame}: {}", g.describe(&e)))?;
            }
            let mut requests = p.update(&mut player, pressed)?;
            requests.extend(p.handle_notifications(&mut player, &mut unhandled)?);
            requests.extend(p.handle_global_notifications(&mut player, &mut unhandled)?);
            for r in requests {
                eprintln!("frame {frame}: request {r:?}");
            }
        }
    }
    if !unhandled.is_empty() {
        eprintln!("unhandled notifications: {unhandled:?}");
    }
    // `--debug-cvar NAME` prints a cvar of the pause state's console.
    for w in args.windows(2).filter(|w| w[0] == "--debug-cvar") {
        if let Some(c) = dishonored2_rust::platform::console::shared()
            .read()
            .cvars
            .get(&w[1])
        {
            eprintln!("cvar {} = {:?}", c.name, c.value);
        }
    }
    for e in player.state.borrow().uncaught.iter() {
        eprintln!("uncaught: {e}");
    }
    // `--debug-texts` prints each visible text field's path and text.
    if args.iter().any(|a| a == "--debug-texts") {
        use dishonored2_rust::flash::display::{children, display_ref, DisplayKind};
        fn walk(o: &dishonored2_rust::flash::avm2::object::Obj, path: &str) {
            let Some(d) = display_ref(o) else { return };
            if !d.visible {
                return;
            }
            let path = format!("{path}.{}", d.name);
            let kind = d.kind;
            drop(d);
            if kind == DisplayKind::Text {
                if let Some(t) = dishonored2_rust::flash::text::text_object(o) {
                    eprintln!("text {path} = {:?}", t.text());
                }
            }
            for c in children(o) {
                walk(&c, &path);
            }
        }
        if let Some(stage) = player.state.borrow().stage.clone() {
            walk(&stage, "");
        }
    }
    if args.iter().any(|a| a == "--tree") {
        let mut tree = String::new();
        if let Some(stage) = player.state.borrow().stage.clone() {
            dishonored2_rust::flash::display::debug_tree(&stage, 0, &mut tree);
        }
        eprintln!("{tree}");
    }
    let mut images = raster::Images::default();
    let no_raster = args.iter().any(|argument| argument == "--debug-no-raster");
    for (index, path) in resources.iter().filter(|_| !no_raster) {
        let file = player.state.borrow().file(*index);
        images.load(&catalog, *index, path, &file)?;
    }
    let mut list = if args.iter().any(|a| a == "--debug-ignore-visibility") {
        render::debug_draw_all(&player.vm)
    } else {
        // The movie's glyph bitmap cache; `--debug-vector-glyphs` draws
        // every glyph as vectors.
        let mut cache = render::Cache::default();
        if !args.iter().any(|a| a == "--debug-vector-glyphs") {
            cache.set_font_caching(pause_state::font_caching(
                &catalog,
                &movie_path,
                size,
                (size.0 as u32, size.1 as u32),
            ));
        }
        render::draw_list_cached(&player.vm, &mut cache)
    };
    // An open message box's global movie draws above the pause movie.
    if let Some((g, g_resources)) = pause.as_ref().and_then(|p| p.boxes.global_with_resources()) {
        let mut top = raster::Images::default();
        for (index, path) in g_resources {
            let file = g.state.borrow().file(*index);
            top.load(&catalog, *index, path, &file)?;
        }
        for (mut c, image) in top.images {
            c.library += render::LAYER_LIBRARY_OFFSET;
            images.images.insert(c, image);
        }
        render::stack(&mut list, render::draw_list(&g.vm));
    }
    eprintln!(
        "{} batches, {} vertices",
        list.batches.len(),
        list.vertices.len()
    );
    if args.iter().any(|argument| argument == "--debug-draw-data") {
        for (index, batch) in list.batches.iter().enumerate() {
            let mut bounds = [
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            ];
            for vertex in &list.vertices[batch.first as usize..(batch.first + batch.count) as usize]
            {
                for axis in 0..2 {
                    bounds[axis] = bounds[axis].min(vertex.position[axis]);
                    bounds[axis + 2] = bounds[axis + 2].max(vertex.position[axis]);
                }
            }
            eprintln!("batch {index} texture={:?} vertices={} test={:#04x} set={:#04x} clear={:#04x} bounds={bounds:?}",
                batch.texture, batch.count, batch.stencil_test, batch.stencil_set, batch.stencil_clear);
        }
        fn masks(object: &dishonored2_rust::flash::avm2::object::Obj, path: &str) {
            use dishonored2_rust::flash::{display, graphics};
            let Some(display) = display::display_ref(object) else {
                return;
            };
            let path = format!("{path}.{}", display.name);
            if display.mask.is_some() || display.clip_depth != 0 {
                eprintln!(
                    "mask target={path} clip={} script={} matrix={:?}",
                    display.clip_depth,
                    display.mask.is_some(),
                    display.matrix
                );
            }
            if let Some(graphics) = &display.graphics {
                if let Some(state) = graphics::state(graphics) {
                    let layers = state.layers.len();
                    let points = state
                        .layers
                        .iter()
                        .map(|layer| layer.points.len())
                        .sum::<usize>();
                    let fills = state
                        .layers
                        .iter()
                        .map(|layer| layer.fills.len())
                        .sum::<usize>();
                    drop(state);
                    eprintln!("graphics target={path} layers={layers} points={points} fills={fills} bounds={:?}", graphics::bounds(graphics));
                }
            }
            drop(display);
            for child in display::children(object) {
                masks(&child, &path);
            }
        }
        if let Some(stage) = player.state.borrow().stage.clone() {
            masks(&stage, "");
        }
    }
    for l in &list.layers {
        eprintln!(
            "layer batches {}..{} bounds {:?} filters {:?}",
            l.first, l.end, l.bounds, l.filters
        );
    }
    if no_raster {
        return Ok(());
    }
    let (w, h) = (size.0 as u32, size.1 as u32);
    let rgba = raster::rasterize(&list, &images, w, h, [0, 0, 0, 255]);
    let file = std::fs::File::create(&out).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut wr| wr.write_image_data(&rgba))
        .map_err(|e| e.to_string())?;
    println!("wrote {out}");
    Ok(())
}
