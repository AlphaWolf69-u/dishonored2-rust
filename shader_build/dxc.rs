use std::path::{Path, PathBuf};
#[cfg(not(windows))]
fn windows_sdk_root() -> Option<PathBuf> {
    None
}
fn compiler_in(directory: &Path) -> Option<PathBuf> {
    let compiler = directory.join("dxc.exe");
    (compiler.is_file()
        && directory.join("dxcompiler.dll").is_file()
        && directory.join("dxil.dll").is_file())
    .then_some(compiler)
}

pub(super) fn installed_dxc() -> Option<PathBuf> {
    // The Windows SDK or a packaged developer toolchain supplies DXC.
    let paths = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_owned))
        .into_iter()
        .chain(
            std::env::var_os("PATH")
                .into_iter()
                .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>()),
        );
    for directory in paths {
        if let Some(compiler) = compiler_in(&directory) {
            return Some(compiler);
        }
    }
    let mut roots: Vec<_> = std::env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(root) = windows_sdk_root() {
        roots.push(root);
    }
    let architecture = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => return None,
    };
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root.join("bin")) else {
            continue;
        };
        let mut versions: Vec<_> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name();
                let parts: Vec<u32> = name
                    .to_str()?
                    .split('.')
                    .map(str::parse)
                    .collect::<Result<_, _>>()
                    .ok()?;
                let version: [u32; 4] = parts.try_into().ok()?;
                Some((version, entry.path()))
            })
            .collect();
        versions.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        for (_, version) in versions {
            if let Some(compiler) = compiler_in(&version.join(architecture)) {
                return Some(compiler);
            }
        }
    }
    None
}

#[cfg(windows)]
fn windows_sdk_root() -> Option<PathBuf> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: isize,
            subkey: *const u16,
            name: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut std::ffi::c_void,
            bytes: *mut u32,
        ) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let subkey = wide("SOFTWARE\\Microsoft\\Windows Kits\\Installed Roots");
    let name = wide("KitsRoot10");
    let mut data = [0u16; 4096];
    let mut bytes = std::mem::size_of_val(&data) as u32;
    // SAFETY: HKLM is the predefined registry handle; all pointers reference
    // live, NUL-terminated UTF-16 arrays and the stated writable buffer size.
    let result = unsafe {
        RegGetValueW(
            0x8000_0002u32 as i32 as isize,
            subkey.as_ptr(),
            name.as_ptr(),
            2,
            std::ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if result != 0 {
        return None;
    }
    let end = data.iter().position(|&ch| ch == 0)?;
    Some(PathBuf::from(String::from_utf16(&data[..end]).ok()?))
}

use std::{fs, process::Command};

pub(super) fn compile(
    records: &std::collections::BTreeMap<String, super::Stage>,
    target: &Path,
) -> std::collections::BTreeMap<[u8; 32], Vec<u8>> {
    for key in ["WindowsSdkDir", "PATH"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let compiler = installed_dxc().expect("Install the Windows SDK with dxc.exe or add it to PATH");
    let mut stamp = blake3::Hasher::new();
    const MODEL: &str = "6_0";
    const FLAGS: &[&str] = &["-HV", "2018", "-no-warnings", "-Ges"];
    stamp.update(MODEL.as_bytes());
    for flag in FLAGS {
        stamp.update(flag.as_bytes());
        stamp.update(&[0]);
    }
    for file in ["dxc.exe", "dxcompiler.dll", "dxil.dll"] {
        let path = compiler.with_file_name(file);
        println!("cargo:rerun-if-changed={}", path.display());
        stamp.update(&fs::read(path).unwrap());
    }
    let dir = target.join(stamp.finalize().to_hex().as_str());
    fs::create_dir_all(&dir).unwrap();
    let pending = std::sync::Mutex::new(records.iter());
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(8));
    std::thread::scope(|scope| {
        let worker = || {
            let mut blobs = Vec::new();
            while let Some((id, stage)) = {
                let mut jobs = pending.lock().unwrap();
                jobs.next()
            } {
                let key = id;
                let path = dir.join(format!("{key}.dxil"));
                let check = dir.join(format!("{key}.sum"));
                let blob = if let Some(blob) = fs::read(&path).ok().filter(|blob| {
                    fs::read(&check).ok().as_deref()
                        == Some(blake3::hash(blob).as_bytes().as_slice())
                }) {
                    blob
                } else {
                    let input = path.with_extension("hlsl");
                    fs::write(&input, &stage.source).unwrap();
                    let output = Command::new(&compiler)
                        .args(["-T", &format!("{}_{MODEL}", stage.kind), "-E", &stage.entry])
                        .args(FLAGS)
                        .arg("-Fo")
                        .arg(&path)
                        .arg(&input)
                        .output()
                        .unwrap();
                    if !output.status.success() {
                        panic!(
                            "DXC {} {key}: {}{}",
                            stage.entry,
                            String::from_utf8_lossy(&output.stdout),
                            String::from_utf8_lossy(&output.stderr)
                        );
                    }
                    let blob = fs::read(&path).unwrap();
                    fs::write(check, blake3::hash(&blob).as_bytes()).unwrap();
                    fs::remove_file(input).unwrap();
                    blob
                };
                assert!(
                    blob.starts_with(b"DXBC")
                        && blob.len() >= 32
                        && u32::from_le_bytes(blob[24..28].try_into().unwrap()) as usize
                            == blob.len()
                        && blob.windows(4).any(|s| s == b"DXIL"),
                    "invalid DXIL {key}"
                );
                blobs.push((*blake3::Hash::from_hex(id).unwrap().as_bytes(), blob));
            }
            blobs
        };
        (0..workers)
            .map(|_| scope.spawn(worker))
            .collect::<Vec<_>>()
            .into_iter()
            .flat_map(|job| job.join().unwrap())
            .collect()
    })
}
