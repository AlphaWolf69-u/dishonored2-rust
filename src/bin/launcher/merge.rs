//! Putting the enabled mods' patches onto the rewrite: each mod's patches
//! are applied to the revision they were made against (`rewrite` in its
//! mod.toml), then that commit is merged three-way onto the result so far.
//! Cargo manifests both sides changed merge by key (`manifest`); a lock
//! file both changed keeps the merged side, and cargo adds what the other
//! side's dependencies need during the build.
//!
//! Every conflict is recorded (`resolutions::Conflict`); a stored
//! resolution of it applies, otherwise the merge continues with the earlier
//! side so the later mods' conflicts are found too, and `prepare` refuses to
//! build until all are resolved.
use std::path::Path;

use dishonored2_rust::platform::home::ModInfo;
use git2::{build::CheckoutBuilder, Commit, Diff, Index, Oid, Repository, Signature, Tree};

use super::{
    manifest,
    resolutions::{self, Conflict, Store},
    source,
};

fn signature() -> Signature<'static> {
    Signature::now("Dishonored 2 rewrite launcher", "launcher@localhost").expect("signature")
}

fn git(e: git2::Error) -> String {
    e.message().to_string()
}

/// The commit of one mod: its patches on its base revision.
fn mod_commit(repo: &Repository, m: &ModInfo) -> Result<Oid, String> {
    let base = repo
        .find_commit(source::resolve(repo, &m.rewrite).map_err(|e| format!("{}: {e}", m.name))?)
        .map_err(git)?;
    let mut tree = base.tree().map_err(git)?;
    for patch in m.patches() {
        let bytes = std::fs::read(&patch).map_err(|e| format!("{}: {e}", patch.display()))?;
        let name = patch
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let diff = Diff::from_buffer(&bytes)
            .map_err(|e| format!("{} {name}: not a patch: {}", m.name, e.message()))?;
        let mut index = repo.apply_to_tree(&tree, &diff, None).map_err(|e| {
            format!(
                "{} {name} does not apply to rewrite {}: {}",
                m.name,
                m.rewrite,
                e.message()
            )
        })?;
        let id = index.write_tree_to(repo).map_err(git)?;
        tree = repo.find_tree(id).map_err(git)?;
    }
    let sig = signature();
    repo.commit(
        None,
        &sig,
        &sig,
        &format!("{} {}", m.name, m.version),
        &tree,
        &[&base],
    )
    .map_err(git)
}

fn is_manifest(path: &str) -> bool {
    path == "Cargo.toml" || path.ends_with("/Cargo.toml")
}

fn is_lock(path: &str) -> bool {
    path == "Cargo.lock" || path.ends_with("/Cargo.lock")
}

/// The Cargo files changed on both sides since `base`.
fn changed_on_both(
    repo: &Repository,
    base: &Tree,
    ours: &Tree,
    theirs: &Tree,
) -> Result<Vec<String>, String> {
    let changed = |tree: &Tree| -> Result<Vec<String>, String> {
        let diff = repo
            .diff_tree_to_tree(Some(base), Some(tree), None)
            .map_err(git)?;
        Ok(diff
            .deltas()
            .filter_map(|d| {
                d.new_file()
                    .path()
                    .or(d.old_file().path())
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
            })
            .filter(|p| is_manifest(p) || is_lock(p))
            .collect())
    };
    let ours = changed(ours)?;
    Ok(changed(theirs)?
        .into_iter()
        .filter(|p| ours.contains(p))
        .collect())
}

fn blob_at(tree: &Tree, path: &str) -> Option<(Oid, u32)> {
    tree.get_path(Path::new(path))
        .ok()
        .map(|e| (e.id(), e.filemode() as u32))
}

fn text(repo: &Repository, id: Option<Oid>, path: &str) -> Result<Option<String>, String> {
    let Some(id) = id else { return Ok(None) };
    let blob = repo.find_blob(id).map_err(git)?;
    String::from_utf8(blob.content().to_vec())
        .map(Some)
        .map_err(|_| format!("{path} is not UTF-8"))
}

/// Put `id` at `path` in the merge result (`None` removes it), resolving
/// any conflict there.
fn put(index: &mut Index, path: &str, id: Option<Oid>, mode: u32) -> Result<(), String> {
    let _ = index.conflict_remove(Path::new(path));
    let Some(id) = id else {
        let _ = index.remove_path(Path::new(path));
        return Ok(());
    };
    let entry = git2::IndexEntry {
        ctime: git2::IndexTime::new(0, 0),
        mtime: git2::IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size: 0,
        id,
        flags: 0,
        flags_extended: 0,
        path: path.as_bytes().to_vec(),
    };
    index.add(&entry).map_err(git)
}

/// The enabled mods merged onto the rewrite, and every conflict met.
pub struct Merged {
    pub commit: Oid,
    pub conflicts: Vec<Conflict>,
}

impl Merged {
    pub fn unresolved(&self) -> impl Iterator<Item = &Conflict> {
        self.conflicts.iter().filter(|c| c.choice.is_none())
    }
}

struct Step<'a> {
    repo: &'a Repository,
    store: &'a Store,
    module: &'a str,
    earlier: String,
    conflicts: Vec<Conflict>,
}

impl Step<'_> {
    /// Record a conflict; apply its resolution, or keep the earlier side.
    fn conflict(
        &mut self,
        index: &mut Index,
        path: &str,
        ids: [Option<Oid>; 3],
        mode: u32,
        detail: String,
    ) -> Result<(), String> {
        let [base, ours, theirs] = ids;
        let id = resolutions::key(path, base, ours, theirs);
        let mut c = Conflict {
            choice: self.store.choice(&id),
            id,
            path: path.into(),
            module: self.module.into(),
            earlier: self.earlier.clone(),
            detail,
            base,
            ours,
            theirs,
        };
        let resolved = self.store.resolved(self.repo, &c);
        let put_id = match resolved {
            Ok(Some(id)) => id,
            Ok(None) => ours,
            Err(e) => {
                // The edited file is gone: unresolved again.
                c.choice = None;
                c.detail = if c.detail.is_empty() {
                    e
                } else {
                    format!("{}; {e}", c.detail)
                };
                ours
            }
        };
        put(index, path, put_id, mode)?;
        self.conflicts.push(c);
        Ok(())
    }

    /// Merge the Cargo files both sides changed into `index` (the textual
    /// merge of `ours` and `theirs`).
    fn cargo_files(
        &mut self,
        index: &mut Index,
        ours: &Commit,
        theirs: &Commit,
    ) -> Result<(), String> {
        let repo = self.repo;
        let base = repo
            .find_commit(repo.merge_base(ours.id(), theirs.id()).map_err(git)?)
            .map_err(git)?;
        let (b, o, t) = (
            base.tree().map_err(git)?,
            ours.tree().map_err(git)?,
            theirs.tree().map_err(git)?,
        );
        for path in changed_on_both(repo, &b, &o, &t)? {
            let (bb, ob, tb) = (blob_at(&b, &path), blob_at(&o, &path), blob_at(&t, &path));
            let mode = ob.or(tb).map_or(0o100644, |e| e.1);
            if is_lock(&path) {
                if ob.is_some() {
                    put(index, &path, ob.map(|e| e.0), mode)?;
                }
                continue;
            }
            let ids = [bb.map(|e| e.0), ob.map(|e| e.0), tb.map(|e| e.0)];
            let (bt, ot, tt) = (
                text(repo, ids[0], &path)?,
                text(repo, ids[1], &path)?,
                text(repo, ids[2], &path)?,
            );
            let (Some(ot), Some(tt)) = (ot, tt) else {
                self.conflict(
                    index,
                    &path,
                    ids,
                    mode,
                    "removed on one side, changed on the other".into(),
                )?;
                continue;
            };
            match manifest::merge(bt.as_deref().unwrap_or(""), &ot, &tt) {
                Ok(merged) => put(
                    index,
                    &path,
                    Some(repo.blob(merged.as_bytes()).map_err(git)?),
                    mode,
                )?,
                Err(keys) => self.conflict(index, &path, ids, mode, keys)?,
            }
        }
        Ok(())
    }
}

/// `target` with the mods merged onto it in load order, using the stored
/// resolutions.
pub fn merge_mods(
    repo: &Repository,
    target: Oid,
    mods: &[ModInfo],
    store: &Store,
) -> Result<Merged, String> {
    let sig = signature();
    let mut current = repo.find_commit(target).map_err(git)?;
    let mut merged: Vec<&str> = Vec::new();
    let mut conflicts = Vec::new();
    for m in mods.iter().filter(|m| !m.patches().is_empty()) {
        let theirs = repo.find_commit(mod_commit(repo, m)?).map_err(git)?;
        let mut index = repo.merge_commits(&current, &theirs, None).map_err(git)?;
        let earlier = if merged.is_empty() {
            "the rewrite".to_string()
        } else {
            format!("the rewrite with {}", merged.join(", "))
        };
        let mut step = Step {
            repo,
            store,
            module: &m.name,
            earlier,
            conflicts: Vec::new(),
        };
        step.cargo_files(&mut index, &current, &theirs)?;
        let textual: Vec<git2::IndexConflict> = index.conflicts().map_err(git)?.flatten().collect();
        for c in textual {
            let Some(entry) = c.our.as_ref().or(c.their.as_ref()).or(c.ancestor.as_ref()) else {
                continue;
            };
            let path = String::from_utf8_lossy(&entry.path).into_owned();
            let ids = [
                c.ancestor.as_ref().map(|e| e.id),
                c.our.as_ref().map(|e| e.id),
                c.their.as_ref().map(|e| e.id),
            ];
            step.conflict(&mut index, &path, ids, entry.mode, String::new())?;
        }
        conflicts.append(&mut step.conflicts);
        let tree = repo
            .find_tree(index.write_tree_to(repo).map_err(git)?)
            .map_err(git)?;
        let id = repo
            .commit(
                None,
                &sig,
                &sig,
                &format!("Merge {}", m.name),
                &tree,
                &[&current, &theirs],
            )
            .map_err(git)?;
        current = repo.find_commit(id).map_err(git)?;
        merged.push(&m.name);
    }
    Ok(Merged {
        commit: current.id(),
        conflicts,
    })
}

/// Merge the mods (load order) onto `target` and check the result out into
/// the source folder; every conflict must be resolved.
pub fn prepare(repo: &Repository, target: Oid, mods: &[ModInfo]) -> Result<Oid, String> {
    let merged = merge_mods(repo, target, mods, &Store::home())?;
    let open: Vec<String> = merged.unresolved().map(Conflict::describe).collect();
    if !open.is_empty() {
        return Err(format!(
            "{} unresolved conflict(s): {}. Resolve them first.",
            open.len(),
            open.join("; ")
        ));
    }
    let tree = repo
        .find_commit(merged.commit)
        .and_then(|c| c.tree())
        .map_err(git)?;
    repo.checkout_tree(
        tree.as_object(),
        Some(CheckoutBuilder::new().force().remove_untracked(true)),
    )
    .map_err(|e| format!("Writing the source failed: {}", e.message()))?;
    repo.set_head_detached(merged.commit).map_err(git)?;
    Ok(merged.commit)
}
