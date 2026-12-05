//! Inspect an installed Iggy movie: root, character kinds and its AS3 code.
//!
//! Usage: iggy-audit <resource> [--classes] [--ops] [--disassemble <class>]
use std::{collections::BTreeMap, env};

use dishonored2_rust::assets::{archive::Catalog, iggy::IggyFile, installation};
use swf::{
    avm2::{
        read::Reader,
        types::{AbcFile, Index, Multiname, Namespace, Op},
    },
    extensions::ReadSwfExt,
};

fn string(abc: &AbcFile, index: &Index<String>) -> String {
    match index.0 {
        0 => "*".into(),
        i => abc
            .constant_pool
            .strings
            .get(i as usize - 1)
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .unwrap_or_else(|| format!("<string {i}>")),
    }
}

fn namespace(abc: &AbcFile, index: &Index<Namespace>) -> String {
    if index.0 == 0 {
        return "*".into();
    }
    match abc.constant_pool.namespaces.get(index.0 as usize - 1) {
        Some(
            Namespace::Namespace(s)
            | Namespace::Package(s)
            | Namespace::PackageInternal(s)
            | Namespace::Protected(s)
            | Namespace::Explicit(s)
            | Namespace::StaticProtected(s)
            | Namespace::Private(s),
        ) => string(abc, s),
        None => format!("<ns {}>", index.0),
    }
}

fn multiname(abc: &AbcFile, index: &Index<Multiname>) -> String {
    if index.0 == 0 {
        return "*".into();
    }
    match abc.constant_pool.multinames.get(index.0 as usize - 1) {
        Some(Multiname::QName {
            namespace: ns,
            name,
        }) => {
            let ns = namespace(abc, ns);
            let name = string(abc, name);
            if ns.is_empty() {
                name
            } else {
                format!("{ns}:{name}")
            }
        }
        Some(Multiname::Multiname { name, .. } | Multiname::RTQName { name }) => string(abc, name),
        Some(Multiname::TypeName {
            base_type,
            parameters,
        }) => {
            let params: Vec<_> = parameters.iter().map(|p| multiname(abc, p)).collect();
            format!("{}.<{}>", multiname(abc, base_type), params.join(","))
        }
        Some(other) => format!("{other:?}"),
        None => format!("<multiname {}>", index.0),
    }
}

fn op_name(op: &Op) -> String {
    let text = format!("{op:?}");
    text.split([' ', '{', '('])
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let resource = args
        .first()
        .ok_or("usage: iggy-audit <resource> [--classes] [--ops] [--disassemble <class>] | --fonts [path] | --ui-fonts [movie]")?;
    if resource == "--fonts" {
        return fonts(&args);
    }
    let catalog = Catalog::open(&installation::game_base().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if resource == "--ui-fonts" {
        return ui_fonts(&catalog, args.get(1).map(String::as_str));
    }
    if resource == "--all-sounds" {
        use dishonored2_rust::assets::iggy::timeline::Command;
        let mut movies = 0usize;
        let mut sounds = 0usize;
        for path in catalog.paths_with_suffix(".iggy") {
            let Some(bytes) = catalog.read(&path).map_err(|e| e.to_string())? else {
                continue;
            };
            let Ok(file) = IggyFile::parse(bytes) else {
                continue;
            };
            let Ok(movie) = file.movie() else { continue };
            let mut timelines = vec![file.main_timeline().map_err(|e| e.to_string())?];
            for id in 0..movie.character_count as usize {
                if let Ok(Some(timeline)) = file.sprite(id) {
                    timelines.push(timeline);
                }
            }
            let mut found = BTreeMap::<(u16, bool), usize>::new();
            for timeline in &timelines {
                for commands in timeline.frames() {
                    for command in commands {
                        if let Command::StartSound {
                            character, stop, ..
                        } = command
                        {
                            *found.entry((*character, *stop)).or_default() += 1;
                        }
                    }
                }
            }
            if found.is_empty() {
                continue;
            }
            movies += 1;
            sounds += found.values().sum::<usize>();
            println!("{path}: {found:?}");
        }
        println!("{movies} movies, {sounds} StartSound timeline commands");
        return Ok(());
    }
    let bytes = catalog
        .read(resource)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{resource} is not indexed"))?;
    let file = IggyFile::parse(bytes).map_err(|e| e.to_string())?;
    let movie = file.movie().map_err(|e| e.to_string())?;
    println!("{movie:#?}");
    let mut kinds = BTreeMap::<Option<u8>, usize>::new();
    for i in 0..movie.character_count as usize {
        let kind = file
            .character(i)
            .map_err(|e| e.to_string())?
            .map(|c| c.u8(0).map_err(|e| e.to_string()))
            .transpose()?;
        *kinds.entry(kind).or_default() += 1;
    }
    println!("character kinds (None = imported): {kinds:?}");
    // Timeline clip layers (placement flag 0x80): sprite, depth, clip depth.
    if args.iter().any(|a| a == "--clips") {
        use dishonored2_rust::assets::iggy::timeline::Command;
        let mut timelines = vec![(None, file.main_timeline().map_err(|e| e.to_string())?)];
        for i in 0..movie.character_count as usize {
            if let Ok(Some(t)) = file.sprite(i) {
                timelines.push((Some(i), t));
            }
        }
        let mut count = 0;
        for (sprite, timeline) in &timelines {
            for (frame, commands) in timeline.frames().iter().enumerate() {
                for c in commands.iter() {
                    if let Command::Place(p) = c {
                        if p.has(0x80) {
                            count += 1;
                            println!("clip layer: sprite {sprite:?} frame {frame} depth {} clip_depth {} character {:?} name {:?}", p.depth, p.clip_depth, p.character, p.name);
                        }
                    }
                }
            }
        }
        println!("{count} clip layer placements");
        let mut blends = BTreeMap::<u8, usize>::new();
        let mut filters = BTreeMap::<String, usize>::new();
        for (_, timeline) in &timelines {
            for commands in timeline.frames() {
                for c in commands.iter() {
                    if let Command::Place(p) = c {
                        *blends.entry(p.blend).or_default() += 1;
                        if !p.filters.is_empty() {
                            println!(
                                "filters: depth {} character {:?} name {:?} {:?}",
                                p.depth, p.character, p.name, p.filters
                            );
                        }
                        for f in &p.filters {
                            let name = format!("{f:?}");
                            *filters
                                .entry(
                                    name.split([' ', '{'])
                                        .next()
                                        .unwrap_or_default()
                                        .to_string(),
                                )
                                .or_default() += 1;
                        }
                    }
                }
            }
        }
        println!("placement blends: {blends:?}");
        println!("placement filters: {filters:?}");
    }
    if args.iter().any(|a| a == "--sounds") {
        use dishonored2_rust::assets::iggy::timeline::Command;
        let mut timelines = vec![(None, file.main_timeline().map_err(|e| e.to_string())?)];
        for i in 0..movie.character_count as usize {
            if let Ok(Some(t)) = file.sprite(i) {
                timelines.push((Some(i), t));
            }
        }
        for (sprite, timeline) in &timelines {
            for (frame, commands) in timeline.frames().iter().enumerate() {
                for command in commands.iter() {
                    if let Command::StartSound {
                        character,
                        stop,
                        no_multiple,
                    } = command
                    {
                        let kind = file
                            .character_kind(*character as usize)
                            .map_err(|error| error.to_string())?;
                        println!("sprite={sprite:?} frame={frame} character={character} kind={kind:?} stop={stop} no_multiple={no_multiple}");
                    }
                }
            }
        }
    }
    let Some(abc) = file.abc().map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let abc = Reader::new(abc).read().map_err(|e| e.to_string())?;
    println!(
        "abc: {} classes, {} methods, {} bodies, {} scripts",
        abc.classes.len(),
        abc.methods.len(),
        abc.method_bodies.len(),
        abc.scripts.len()
    );
    if args.iter().any(|a| a == "--classes") {
        for instance in &abc.instances {
            println!(
                "class {} extends {}",
                multiname(&abc, &instance.name),
                multiname(&abc, &instance.super_name)
            );
        }
    }
    if args.iter().any(|a| a == "--imports") {
        // Package-qualified names outside the movie's own code: the host API it needs.
        let mut names = std::collections::BTreeSet::new();
        for m in &abc.constant_pool.multinames {
            if let Multiname::QName {
                namespace: ns,
                name,
            } = m
            {
                let ns = namespace(&abc, ns);
                if ns.starts_with("flash.") || ns.starts_with("iggy") || ns == "__AS3__.vec" {
                    names.insert(format!("{ns}:{}", string(&abc, name)));
                }
            }
        }
        for name in names {
            println!("{name}");
        }
    }
    if args.iter().any(|a| a == "--external-names") {
        // Names used by property ops that no trait of this ABC declares.
        use swf::avm2::types::Trait;
        let mut declared = hashbrown::HashSet::new();
        let mut add = |traits: &[Trait]| {
            for t in traits {
                if let Some(Multiname::QName { name, .. }) =
                    abc.constant_pool.multinames.get(t.name.0 as usize - 1)
                {
                    declared.insert(string(&abc, name));
                }
            }
        };
        for i in &abc.instances {
            add(&i.traits);
        }
        for c in &abc.classes {
            add(&c.traits);
        }
        for s in &abc.scripts {
            add(&s.traits);
        }
        let mut used = BTreeMap::<String, usize>::new();
        for body in &abc.method_bodies {
            let mut reader = Reader::new(&body.code);
            while reader.pos(&body.code) < body.code.len() {
                let op = reader.read_op().map_err(|e| e.to_string())?;
                let index = match &op {
                    Op::GetProperty { index }
                    | Op::SetProperty { index }
                    | Op::InitProperty { index }
                    | Op::GetLex { index }
                    | Op::FindPropStrict { index }
                    | Op::CallProperty { index, .. }
                    | Op::CallPropVoid { index, .. }
                    | Op::ConstructProp { index, .. }
                    | Op::CallSuper { index, .. }
                    | Op::CallSuperVoid { index, .. }
                    | Op::GetSuper { index }
                    | Op::SetSuper { index } => index,
                    _ => continue,
                };
                let name = match abc.constant_pool.multinames.get(index.0 as usize - 1) {
                    Some(Multiname::QName { name, .. } | Multiname::Multiname { name, .. }) => {
                        string(&abc, name)
                    }
                    _ => continue,
                };
                if !declared.contains(&name) {
                    *used.entry(name).or_default() += 1;
                }
            }
        }
        for (name, n) in used {
            println!("{n:6} {name}");
        }
    }
    if args.iter().any(|a| a == "--ops") {
        let mut ops = BTreeMap::<String, usize>::new();
        for body in &abc.method_bodies {
            let mut reader = Reader::new(&body.code);
            while reader.pos(&body.code) < body.code.len() {
                let op = reader.read_op().map_err(|e| e.to_string())?;
                *ops.entry(op_name(&op)).or_default() += 1;
            }
        }
        let mut ops: Vec<_> = ops.into_iter().collect();
        ops.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        for (name, n) in ops {
            println!("{n:8} {name}");
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--disassemble") {
        let wanted = args.get(i + 1).ok_or("--disassemble needs a class name")?;
        for (index, instance) in abc.instances.iter().enumerate() {
            let name = multiname(&abc, &instance.name);
            if !name.ends_with(wanted.as_str()) {
                continue;
            }
            let class = &abc.classes[index];
            let mut methods = vec![("<init>".to_owned(), instance.init_method.0)];
            methods.push(("<cinit>".to_owned(), class.init_method.0));
            for trait_ in instance.traits.iter().chain(&class.traits) {
                use swf::avm2::types::TraitKind;
                if let TraitKind::Method { method, .. }
                | TraitKind::Getter { method, .. }
                | TraitKind::Setter { method, .. } = &trait_.kind
                {
                    methods.push((multiname(&abc, &trait_.name), method.0));
                }
            }
            println!("== {name}");
            for (method_name, method) in methods {
                let Some(body) = abc.method_bodies.iter().find(|b| b.method.0 == method) else {
                    continue;
                };
                println!(
                    "-- {method_name} (locals {}, stack {})",
                    body.num_locals, body.max_stack
                );
                let mut reader = Reader::new(&body.code);
                while reader.pos(&body.code) < body.code.len() {
                    let at = reader.pos(&body.code);
                    let op = reader.read_op().map_err(|e| e.to_string())?;
                    let text = match &op {
                        Op::GetProperty { index }
                        | Op::SetProperty { index }
                        | Op::InitProperty { index }
                        | Op::FindPropStrict { index }
                        | Op::FindProperty { index }
                        | Op::GetLex { index }
                        | Op::GetSuper { index }
                        | Op::SetSuper { index } => {
                            format!("{} {}", op_name(&op), multiname(&abc, index))
                        }
                        Op::CallProperty { index, num_args }
                        | Op::CallPropVoid { index, num_args }
                        | Op::ConstructProp { index, num_args }
                        | Op::CallSuper { index, num_args }
                        | Op::CallSuperVoid { index, num_args } => {
                            format!("{} {} ({num_args})", op_name(&op), multiname(&abc, index))
                        }
                        Op::PushString { value } => format!("PushString {:?}", string(&abc, value)),
                        Op::PushDouble { value } => format!(
                            "PushDouble {}",
                            abc.constant_pool
                                .doubles
                                .get(value.0 as usize - 1)
                                .copied()
                                .unwrap_or(f64::NAN)
                        ),
                        other => format!("{other:?}"),
                    };
                    println!("{at:6} {text}");
                }
            }
        }
    }
    Ok(())
}

/// Per-font metadata/eager/lazy timing and outline equality over installed UI font movies.
fn fonts(args: &[String]) -> Result<(), String> {
    let base = installation::game_base().map_err(|e| e.to_string())?;
    let catalog = Catalog::open(&base).map_err(|e| e.to_string())?;
    let paths = match args.get(1) {
        Some(path) => vec![path.clone()],
        None => catalog
            .paths_containing("ui/lib_loc_")
            .into_iter()
            .filter(|path| path.ends_with("_font.iggy"))
            .collect(),
    };
    for path in paths {
        let file = std::rc::Rc::new(
            IggyFile::parse(
                catalog
                    .read(&path)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("missing {path}"))?,
            )
            .map_err(|e| e.to_string())?,
        );
        let ids = (0..file.movie().map_err(|e| e.to_string())?.character_count as usize)
            .filter(|&id| file.font_metadata(id).ok().flatten().is_some())
            .collect::<Vec<_>>();
        let rounds = 200;
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            for &id in &ids {
                std::hint::black_box(file.font_metadata(id).map_err(|e| e.to_string())?);
            }
        }
        let metadata = started.elapsed();
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            for &id in &ids {
                std::hint::black_box(file.font(id).map_err(|e| e.to_string())?);
            }
        }
        let eager = started.elapsed();
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            for &id in &ids {
                std::hint::black_box(file.shared_font(id).map_err(|e| e.to_string())?);
            }
        }
        let lazy = started.elapsed();
        let mut glyphs = 0;
        let mut points = 0;
        let mut different = 0;
        for &id in &ids {
            let eager = file.font(id).map_err(|e| e.to_string())?.unwrap();
            let lazy = file.shared_font(id).map_err(|e| e.to_string())?.unwrap();
            for index in 0..eager.glyphs.len() {
                glyphs += 1;
                let before = eager.glyphs.get(index);
                let after = lazy.glyphs.get(index);
                different += usize::from(before != after);
                points += before
                    .into_iter()
                    .flat_map(|shape| &shape.layers)
                    .map(|layer| layer.points.capacity())
                    .sum::<usize>();
            }
        }
        println!("{path}: fonts={} glyphs={glyphs} point_capacity_bytes={} outline_differences={different} rounds={rounds} metadata_us={} eager_us={} lazy_us={}",
            ids.len(), points * std::mem::size_of::<dishonored2_rust::assets::iggy::shape::PathPoint>(),
            metadata.as_micros(), eager.as_micros(), lazy.as_micros());
    }
    Ok(())
}

/// Rasterise a pause menu with eager vs lazy outline decoding; compare pixels and font bytes.
#[cfg(feature = "game")]
fn ui_fonts(catalog: &Catalog, movie: Option<&str>) -> Result<(), String> {
    use dishonored2_rust::flash::{raster::Images, render, Player};
    let movie = movie.unwrap_or("ui/corvo_pause_menu.iggy");
    for eager in [true, false] {
        let before = dishonored2_rust::platform::allocation_tags::report()
            .into_iter()
            .collect::<hashbrown::HashMap<_, _>>();
        env::set_var(
            "DH2_DEBUG_EAGER_FONT_OUTLINES",
            if eager { "1" } else { "0" },
        );
        let (player, resources) =
            Player::load_installed(catalog, "english", movie).map_err(|e| e.to_string())?;
        let mut images = Images::default();
        for (library, path) in resources {
            images
                .load(
                    catalog,
                    library,
                    &path,
                    &player.state.borrow().file(library),
                )
                .map_err(|e| e.to_string())?;
        }
        let registered = player
            .state
            .borrow()
            .fonts
            .iter()
            .map(|font| font.glyphs.decoded_count())
            .sum::<usize>();
        let mut cache = render::Cache::default();
        cache.set_font_caching(dishonored2_rust::gameplay::pause_state::font_caching(
            catalog,
            movie,
            player.state.borrow().stage_size,
            (1366, 768),
        ));
        let mut digest = blake3::Hasher::new();
        let mut first = None;
        for _ in 0..200 {
            let list = render::debug_draw_all_cached(&player.vm, &mut cache);
            if first.is_none() {
                let pixels =
                    dishonored2_rust::flash::raster::rasterize(&list, &images, 1366, 768, [0; 4]);
                digest.update(&pixels);
                first = Some((
                    list.vertices.len(),
                    list.batches.len(),
                    list.glyph_pages
                        .iter()
                        .map(|page| page.coverage.len())
                        .sum::<usize>(),
                ));
            }
        }
        println!("eager={eager} registered_outlines={registered} decoded_outlines={} vertices_batches_page_bytes={first:?} pixel_hash={}",
            player.state.borrow().fonts.iter().map(|font| font.glyphs.decoded_count()).sum::<usize>(), digest.finalize());
        for (tag, bytes) in dishonored2_rust::platform::allocation_tags::report()
            .into_iter()
            .filter(|(tag, _)| tag.starts_with("font "))
        {
            println!(
                "eager={eager} allocation_tag={tag:?} acquired_bytes={}",
                bytes - before.get(tag).copied().unwrap_or(0)
            );
        }
    }
    env::remove_var("DH2_DEBUG_EAGER_FONT_OUTLINES");
    Ok(())
}

#[cfg(not(feature = "game"))]
fn ui_fonts(_catalog: &Catalog, _movie: Option<&str>) -> Result<(), String> {
    Err("--ui-fonts requires the game feature".into())
}
