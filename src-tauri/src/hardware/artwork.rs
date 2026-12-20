//! A thumbnail follows the resolved display identity, never the primary flag.
//! Automatic assignments stay outside preferences. Manual overrides can
//! be cleared without losing the original picture.
use crate::config::ARTWORK_COUNT as COUNT;
use std::{
    collections::{BTreeMap, HashSet},
    hash::{BuildHasher, RandomState},
    path::Path,
};

#[derive(Default)]
pub(super) struct Gallery {
    saved: BTreeMap<String, u8>,
    active: HashSet<u8>,
    dirty: bool,
    random: RandomState,
}
impl Gallery {
    pub fn load(path: &Path, ids: impl Iterator<Item = impl AsRef<str>>) -> Self {
        let mut saved: BTreeMap<String, u8> = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        saved.retain(|_, n| *n < COUNT);
        let active = ids
            .filter_map(|id| saved.get(id.as_ref()).copied())
            .collect();
        Self {
            saved,
            active,
            ..Default::default()
        }
    }
    pub fn picture(&mut self, id: &str) -> u8 {
        if let Some(&slot) = self.saved.get(id) {
            self.active.insert(slot);
            return slot;
        }
        let mut usage = [0usize; COUNT as usize];
        for slot in self.saved.values() {
            usage[*slot as usize] += 1;
        }
        // Prefer unused pictures, then those seen least often on other desks.
        let slot = (0..COUNT)
            .min_by_key(|n| {
                (
                    self.active.contains(n),
                    usage[*n as usize],
                    self.random.hash_one((id, n)),
                )
            })
            .unwrap();
        self.active.insert(slot);
        self.saved.insert(id.to_owned(), slot);
        self.dirty = true;
        slot
    }
    pub fn save(&self, path: &Path) {
        if self.dirty
            && let Err(error) = crate::config::atomic_save(path, &self.saved)
        {
            eprintln!("display artwork cache: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_eight_are_unique_and_survive_restart_reordering_and_disconnect() {
        let mut g = Gallery::default();
        let names: Vec<_> = (0..8).map(|i| format!("port-{i}")).collect();
        let slots: Vec<_> = names.iter().map(|id| g.picture(id)).collect();
        assert_eq!(slots.iter().collect::<HashSet<_>>().len(), 8);
        let dir = std::env::temp_dir().join(format!("lumatray-art-{}", std::process::id()));
        let path = dir.join("art.json");
        g.save(&path);
        let mut next = Gallery::load(&path, names.iter().skip(1));
        std::fs::remove_file(path).unwrap();
        let _ = std::fs::remove_dir(dir);
        for i in (1..8).rev() {
            assert_eq!(next.picture(&names[i]), slots[i]);
        }
        assert!(!next.dirty);
        assert_eq!(next.picture("extra"), slots[0]);
        assert_eq!(next.picture(&names[0]), slots[0]);
        assert!(next.picture("ten") < COUNT);
    }
}
