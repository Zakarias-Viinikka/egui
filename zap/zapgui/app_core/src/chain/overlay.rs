//! Path-shape overlay: what does the filesystem look like at this point
//! in the chain? Starts from disk and records each played step's effect.
//! Answers only shape questions (absent / file / dir, empty dir?),
//! never content. Content stays in play_forward's `files` map.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    File,
    Dir,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    shape: Shape,
    /// True for a Dir entry made by this chain. Its disk children are
    /// ignored: a fresh dir is empty as far as the chain is concerned.
    fresh: bool,
}

pub struct Overlay {
    entries: HashMap<PathBuf, Entry>,
}

impl Overlay {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// What is `path` right now, in chain time?
    pub fn kind(&self, path: &Path) -> Option<Shape> {
        // Own entry first.
        if let Some(e) = self.entries.get(path) {
            return match e.shape {
                Shape::Gone => None,
                Shape::File => Some(Shape::File),
                Shape::Dir => Some(Shape::Dir),
            };
        }
        // An ancestor that is Gone, a File, or a fresh Dir makes this absent.
        let mut cur = path.parent();
        while let Some(a) = cur {
            if let Some(e) = self.entries.get(a) {
                match e.shape {
                    Shape::Gone => return None,
                    Shape::File => return None,
                    Shape::Dir if e.fresh => return None,
                    Shape::Dir => break,
                }
            }
            cur = a.parent();
        }
        // Ask the disk. Symlinks resolve to whatever they point at; a
        // broken symlink reads as a File, which is close enough for the
        // checks play_one makes.
        match std::fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_symlink() => {
                // symlink_metadata on a symlink gives us the link, not the
                // target. Follow with metadata to see if it's a dir.
                match std::fs::metadata(path) {
                    Ok(m2) if m2.is_dir() => Some(Shape::Dir),
                    _ => Some(Shape::File),
                }
            }
            Ok(m) if m.is_dir() => Some(Shape::Dir),
            Ok(_) => Some(Shape::File),
            Err(_) => None,
        }
    }

    pub fn exists(&self, path: &Path) -> bool {
        self.kind(path).is_some()
    }

    pub fn is_file(&self, path: &Path) -> bool {
        matches!(self.kind(path), Some(Shape::File))
    }

    pub fn is_dir(&self, path: &Path) -> bool {
        matches!(self.kind(path), Some(Shape::Dir))
    }

    /// Is `path` a directory with no children right now (in chain time)?
    pub fn dir_is_empty(&self, path: &Path) -> bool {
        if !self.is_dir(path) {
            return false;
        }
        let fresh = matches!(self.entries.get(path), Some(e) if e.fresh);
        if !fresh {
            if let Ok(rd) = std::fs::read_dir(path) {
                for e in rd.flatten() {
                    let child = e.path();
                    if self.kind(&child).is_some() {
                        return false;
                    }
                }
            }
        }
        // Overlay entries whose parent is this folder and which are not
        // Gone also count as children.
        for (p, e) in &self.entries {
            if p.parent() == Some(path) && e.shape != Shape::Gone {
                return false;
            }
        }
        true
    }

    // ---- mutators ----

    pub fn add_file(&mut self, path: &Path) {
        self.record_missing_ancestors(path);
        self.entries.insert(
            path.to_path_buf(),
            Entry {
                shape: Shape::File,
                fresh: false,
            },
        );
    }

    pub fn add_dir(&mut self, path: &Path) {
        self.record_missing_ancestors(path);
        self.entries.insert(
            path.to_path_buf(),
            Entry {
                shape: Shape::Dir,
                fresh: true,
            },
        );
    }

    pub fn remove_file(&mut self, path: &Path) {
        self.entries.insert(
            path.to_path_buf(),
            Entry {
                shape: Shape::Gone,
                fresh: false,
            },
        );
    }

    pub fn remove_dir(&mut self, path: &Path) {
        // Removing a dir seals it: every overlay entry under it drops,
        // and any disk children stop mattering (via the ancestor rule).
        self.entries.retain(|p, _| !p.starts_with(path));
        self.entries.insert(
            path.to_path_buf(),
            Entry {
                shape: Shape::Gone,
                fresh: false,
            },
        );
    }

    pub fn move_file(&mut self, from: &Path, to: &Path) {
        self.remove_file(from);
        self.add_file(to);
    }

    /// Walk up from `path`'s parent, recording every missing ancestor as
    /// a fresh Dir so a later query for `path` doesn't have to hit the
    /// disk for its parents.
    fn record_missing_ancestors(&mut self, path: &Path) {
        let mut missing: Vec<PathBuf> = Vec::new();
        let mut cur = path.parent();
        while let Some(a) = cur {
            if self.entries.contains_key(a) || a.exists() {
                break;
            }
            missing.push(a.to_path_buf());
            cur = a.parent();
        }
        for p in missing {
            self.entries.insert(
                p,
                Entry {
                    shape: Shape::Dir,
                    fresh: true,
                },
            );
        }
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let mut p = std::env::temp_dir();
        p.push(format!("zap_overlay_test_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    #[test]
    fn disk_fallback_reports_shape() {
        let dir = tmp();
        let file = dir.join("a.txt");
        let sub = dir.join("sub");
        fs::write(&file, "x\n").expect("write");
        fs::create_dir_all(&sub).expect("mkdir");
        let ov = Overlay::new();
        assert_eq!(ov.kind(&file), Some(Shape::File));
        assert_eq!(ov.kind(&sub), Some(Shape::Dir));
        assert_eq!(ov.kind(&dir.join("nope")), None);
        assert!(ov.is_file(&file));
        assert!(ov.is_dir(&sub));
        assert!(!ov.exists(&dir.join("nope")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn add_file_shadows_disk_absent() {
        let dir = tmp();
        let file = dir.join("a.txt");
        let mut ov = Overlay::new();
        ov.add_file(&file);
        assert_eq!(ov.kind(&file), Some(Shape::File));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_file_shadows_disk_file() {
        let dir = tmp();
        let file = dir.join("a.txt");
        fs::write(&file, "x\n").expect("write");
        let mut ov = Overlay::new();
        ov.remove_file(&file);
        assert_eq!(ov.kind(&file), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_out_of_folder_makes_it_empty() {
        let dir = tmp();
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).expect("mkdir");
        let a = sub.join("a.txt");
        let b = sub.join("b.txt");
        fs::write(&a, "x\n").expect("write");
        fs::write(&b, "y\n").expect("write");
        let mut ov = Overlay::new();
        assert!(!ov.dir_is_empty(&sub));
        let dest = dir.join("moved");
        fs::create_dir_all(&dest).expect("mkdir");
        ov.move_file(&a, &dest.join("a.txt"));
        assert!(!ov.dir_is_empty(&sub));
        ov.move_file(&b, &dest.join("b.txt"));
        assert!(ov.dir_is_empty(&sub), "sub should be empty after both moves");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_child_left_keeps_folder_non_empty() {
        let dir = tmp();
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).expect("mkdir");
        let a = sub.join("a.txt");
        fs::write(&sub.join("b.txt"), "y\n").expect("write");
        fs::write(&a, "x\n").expect("write");
        let mut ov = Overlay::new();
        ov.move_file(&a, &dir.join("a_moved"));
        assert!(!ov.dir_is_empty(&sub));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mkdir_then_rmdir() {
        let dir = tmp();
        let sub = dir.join("fresh");
        let mut ov = Overlay::new();
        ov.add_dir(&sub);
        assert_eq!(ov.kind(&sub), Some(Shape::Dir));
        assert!(ov.dir_is_empty(&sub));
        ov.remove_dir(&sub);
        assert_eq!(ov.kind(&sub), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_then_add() {
        let dir = tmp();
        let file = dir.join("a.txt");
        fs::write(&file, "x\n").expect("write");
        let mut ov = Overlay::new();
        ov.remove_file(&file);
        assert_eq!(ov.kind(&file), None);
        ov.add_file(&file);
        assert_eq!(ov.kind(&file), Some(Shape::File));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_and_move_back() {
        let dir = tmp();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, "x\n").expect("write");
        let mut ov = Overlay::new();
        ov.move_file(&a, &b);
        assert_eq!(ov.kind(&a), None);
        assert_eq!(ov.kind(&b), Some(Shape::File));
        ov.move_file(&b, &a);
        assert_eq!(ov.kind(&a), Some(Shape::File));
        assert_eq!(ov.kind(&b), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_parents_are_recorded_as_fresh_dirs() {
        let dir = tmp();
        let deep = dir.join("a").join("b").join("c").join("f.txt");
        let mut ov = Overlay::new();
        ov.add_file(&deep);
        assert!(ov.is_dir(&dir.join("a")));
        assert!(ov.is_dir(&dir.join("a").join("b")));
        assert!(ov.is_dir(&dir.join("a").join("b").join("c")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn removed_dir_hides_children() {
        let dir = tmp();
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).expect("mkdir");
        let inside = sub.join("a.txt");
        fs::write(&inside, "x\n").expect("write");
        let mut ov = Overlay::new();
        ov.remove_dir(&sub);
        assert_eq!(ov.kind(&sub), None);
        assert_eq!(ov.kind(&inside), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fresh_dir_ignores_disk_children() {
        let dir = tmp();
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).expect("mkdir");
        fs::write(sub.join("x.txt"), "x\n").expect("write");
        let mut ov = Overlay::new();
        // Pretend the chain made this folder fresh.
        ov.remove_dir(&sub);
        ov.add_dir(&sub);
        assert!(ov.dir_is_empty(&sub));
        let _ = fs::remove_dir_all(&dir);
    }


}
