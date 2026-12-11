//! Validate and query the installed archive catalog without the client.
//!
//! Usage: catalog-audit <summary|verify|verify-levels|find|extract> <base> [query] [output]
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use dishonored2_rust::{
    archive::index::{archive_path, load_catalog, read_entry, IndexEntry as Entry},
    entities,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn check_bounds(base: &Path, entries: &[Entry]) -> Result<()> {
    let mut lengths = BTreeMap::new();
    for entry in entries {
        if entry.stored_size == 0 {
            continue;
        }
        let path = archive_path(base, entry.group, entry.archive_slot)?;
        let length = match lengths.get(&path) {
            Some(length) => *length,
            None => {
                let length = fs::metadata(&path)?.len();
                lengths.insert(path.clone(), length);
                length
            }
        };
        let end = entry
            .offset
            .checked_add(entry.stored_size as u64)
            .ok_or_else(|| invalid("resource offset overflow"))?;
        if end > length {
            return Err(invalid(format!(
                "out-of-bounds resource {} in {}",
                entry.path,
                path.display()
            ))
            .into());
        }
    }
    println!(
        "Validated {} records against {} archive files",
        entries.len(),
        lengths.len()
    );
    Ok(())
}

/// Decode bytes as UTF-8, mapping the Windows-1252 control range.
fn decode_game_text(bytes: &[u8]) -> String {
    const WINDOWS_1252: [char; 32] = [
        '€', '\u{0081}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{008D}', 'Ž',
        '\u{008F}', '\u{0090}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ',
        '\u{009D}', 'ž', 'Ÿ',
    ];
    let mut output = String::with_capacity(bytes.len());
    let mut remaining = bytes;
    while !remaining.is_empty() {
        match std::str::from_utf8(remaining) {
            Ok(valid) => {
                output.push_str(valid);
                break;
            }
            Err(error) => {
                let valid_len = error.valid_up_to();
                if let Ok(valid) = std::str::from_utf8(&remaining[..valid_len]) {
                    output.push_str(valid);
                }
                remaining = &remaining[valid_len..];
                let bad_len = error.error_len().unwrap_or(remaining.len());
                for &byte in &remaining[..bad_len] {
                    let character = if (0x80..=0x9f).contains(&byte) {
                        WINDOWS_1252[(byte - 0x80) as usize]
                    } else {
                        char::from(byte)
                    };
                    output.push(character);
                }
                remaining = &remaining[bad_len..];
            }
        }
    }
    output
}

fn run() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        return Err("Usage: catalog-audit <summary|verify|verify-levels|find|extract> <Dishonored2/base> [query] [output]".into());
    }
    let base = Path::new(&args[2]);
    if args[1] == "decode-lzss" {
        let input = Path::new(
            args.get(3)
                .ok_or("decode-lzss requires Arithmetic output")?,
        );
        let expected: usize = args
            .get(4)
            .ok_or("decode-lzss requires expected output bytes")?
            .parse()
            .map_err(|_| "invalid expected output bytes")?;
        let output = Path::new(args.get(5).ok_or("decode-lzss requires output path")?);
        let bytes = std::fs::read(input)?;
        let decoded = dishonored2_rust::savegame::format::lzss::decode(&bytes, expected)?;
        std::fs::write(output, decoded)?;
        println!("decoded_lzss={expected} output={}", output.display());
        return Ok(());
    }
    if args[1] == "decode-native" {
        let path = Path::new(args.get(3).ok_or("decode-native requires checkpoint.dat")?);
        let arithmetic_bytes: usize = args
            .get(4)
            .ok_or("decode-native requires arithmetic output bytes")?
            .parse()
            .map_err(|_| "invalid arithmetic output bytes")?;
        let input_offset: usize = args
            .get(5)
            .and_then(|value| value.parse().ok())
            .unwrap_or(4);
        let input_bytes: Option<usize> = args.get(6).and_then(|value| value.parse().ok());
        let bytes = std::fs::read(path)?;
        let input_end = input_bytes
            .map_or(bytes.len(), |length| input_offset.saturating_add(length))
            .min(bytes.len());
        let decoded = dishonored2_rust::savegame::format::arithmetic::decode(
            &bytes[input_offset..input_end],
            arithmetic_bytes,
        )?;
        let output = Path::new(
            args.get(7)
                .or_else(|| args.get(5))
                .ok_or("decode-native requires output path")?,
        );
        std::fs::write(output, decoded)?;
        println!(
            "decoded_arithmetic={arithmetic_bytes} output={}",
            output.display()
        );
        return Ok(());
    }
    if args[1] == "checksum" {
        let path = Path::new(args.get(3).ok_or("checksum requires a file")?);
        let bytes = std::fs::read(path)?;
        println!(
            "md5_block_checksum={:08x}",
            dishonored2_rust::savegame::format::md5_checksum::block_checksum(&bytes)
        );
        return Ok(());
    }
    if args[1] == "inspect-profile" {
        let save_root = Path::new(&args[2]);
        let profile = dishonored2_rust::savegame::format::profile::read(save_root)
            .ok_or("native profile.bin is missing or malformed")?;
        println!("profile_pairs={}", profile.len());
        for (key, value) in profile
            .iter()
            .filter(|(key, _)| key.starts_with("campaign") || key.starts_with("PlayTime_"))
        {
            println!("{key}={value}");
        }
        return Ok(());
    }
    if args[1] == "clone-slot" {
        let source = Path::new(args.get(3).ok_or("clone-slot requires source SLOT")?);
        let destination = Path::new(args.get(4).ok_or("clone-slot requires destination SLOT")?);
        dishonored2_rust::savegame::format::slot::clone_slot(source, destination, 2)?;
        println!("cloned native slot to {}", destination.display());
        return Ok(());
    }
    if args[1] == "inspect-checkpoint" {
        let path = Path::new(
            args.get(3)
                .ok_or("inspect-checkpoint requires checkpoint.dat")?,
        );
        let chunk = dishonored2_rust::savegame::format::chunks::Chunk::checkpoint(
            path.parent().ok_or("checkpoint has no parent")?,
        )?;
        let header =
            dishonored2_rust::savegame::format::checkpoint_header::Header::parse(&chunk.bytes);
        println!(
            "checkpoint={} bytes={} header={header:?}",
            chunk.path.display(),
            chunk.bytes.len()
        );
        return Ok(());
    }
    if args[1] == "inspect-slot" {
        let slot = Path::new(
            args.get(3)
                .ok_or("inspect-slot requires a SLOT directory")?,
        );
        let slot = dishonored2_rust::savegame::document::Slot::read(slot)?;
        println!(
            "slot={} map={:?} save_version={} checkpoint_bytes={} corrupted={}",
            slot.header.name,
            slot.header.values.get("mapName"),
            slot.header.int("savegameVersion"),
            slot.checkpoint.bytes.len(),
            slot.header.corrupted
        );
        return Ok(());
    }
    let entries = load_catalog(base)?;
    match args[1].as_str() {
        "summary" => {
            let mut by_group = [0usize; 4];
            let mut by_kind = BTreeMap::<&str, usize>::new();
            for entry in &entries {
                by_group[entry.group as usize - 1] += 1;
                *by_kind.entry(&entry.kind).or_default() += 1;
            }
            for (group, count) in by_group.iter().enumerate() {
                println!("game{}: {count} records", group + 1);
            }
            println!("{} resource types", by_kind.len());
            let mut ranked: Vec<_> = by_kind.into_iter().collect();
            ranked.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            for (kind, count) in ranked.into_iter().take(15) {
                println!("  {kind}: {count}");
            }
        }
        "verify" => check_bounds(base, &entries)?,
        "verify-levels" => {
            let mut checked = 0;
            for entry in entries
                .iter()
                .filter(|entry| entry.path.ends_with(".entities") && entry.size > 0)
            {
                let text = decode_game_text(&read_entry(base, entry)?);
                let document = entities::parse(&text)
                    .map_err(|error| invalid(format!("{}: {error}", entry.path)))?;
                if document.version != 6 {
                    return Err(invalid(format!(
                        "{}: unsupported version {}",
                        entry.path, document.version
                    ))
                    .into());
                }
                checked += 1;
            }
            println!("Parsed {checked} level definitions");
        }
        "find" => {
            let query = args
                .get(3)
                .ok_or("find requires a substring")?
                .to_lowercase();
            for entry in entries
                .iter()
                .filter(|entry| entry.path.to_lowercase().contains(&query))
                .take(100)
            {
                println!(
                    "game{} id={} {} {} [{} bytes; source={}]",
                    entry.group, entry.id, entry.kind, entry.path, entry.size, entry.source
                );
            }
        }
        "extract" => {
            let query = args
                .get(3)
                .ok_or("extract requires an exact resource path")?;
            let output = Path::new(args.get(4).ok_or("extract requires an output file")?);
            let matching: Vec<_> = entries
                .iter()
                .filter(|entry| entry.path.eq_ignore_ascii_case(query))
                .collect();
            let first = matching.first().ok_or("resource not indexed")?;
            let bytes = read_entry(base, first)?;
            for duplicate in &matching[1..] {
                if read_entry(base, duplicate)? != bytes {
                    return Err(format!(
                        "{} has {} different indexed copies; extraction is ambiguous",
                        query,
                        matching.len()
                    )
                    .into());
                }
            }
            let base = fs::canonicalize(base)?;
            let parent = output
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let destination = fs::canonicalize(parent)?
                .join(output.file_name().ok_or("output must be a file path")?);
            if destination.exists() || destination.starts_with(&base) {
                return Err("output must be a new file outside the game directory".into());
            }
            let mut file = File::create_new(&destination)?;
            file.write_all(&bytes)?;
            println!(
                "Extracted {} bytes to {}",
                bytes.len(),
                destination.display()
            );
        }
        _ => return Err("unknown command".into()),
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}
