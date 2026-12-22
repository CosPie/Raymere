//! Keep the first Windows instance key as the settings key across a cable
//! move. Never resolve by friendly name, connector order or model alone.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

#[derive(Default)]
pub(super) struct Descriptor {
    pub key: Option<String>,
    pub pq: bool,
}
fn valid(block: &[u8; 128]) -> bool {
    block.iter().fold(0u8, |sum, v| sum.wrapping_add(*v)) == 0
}

fn has_pq(block: &[u8; 128]) -> bool {
    if !valid(block) || block[0] != 2 || !(4..=127).contains(&block[2]) {
        return false;
    }
    let end = usize::from(block[2]);
    let mut offset = 4;
    while offset < end {
        let tag = block[offset];
        let len = usize::from(tag & 31);
        offset += 1;
        if offset + len > end {
            break;
        }
        // CTA extended data block, HDR Static Metadata, ST 2084 EOTF.
        if tag >> 5 == 7 && len >= 3 && block[offset] == 6 && block[offset + 1] & 4 != 0 {
            return true;
        }
        offset += len;
    }
    false
}

fn parse(bytes: &[u8]) -> Descriptor {
    let ([base, extensions @ ..], _) = bytes.as_chunks::<128>() else {
        return Descriptor::default();
    };
    if !valid(base) || base[..8] != [0, 255, 255, 255, 255, 255, 255, 0] {
        return Descriptor::default();
    }
    let pq = extensions.iter().take(base[126] as usize).any(has_pq);
    let (descriptors, _) = base[54..126].as_chunks::<18>();
    let serial = descriptors
        .iter()
        .find(|v| v[..5] == [0, 0, 0, 255, 0])
        .and_then(|v| std::str::from_utf8(&v[5..]).ok())
        .unwrap_or("")
        .trim_matches(|c: char| c.is_ascii_whitespace() || c == '\0');
    let number = u32::from_le_bytes(base[12..16].try_into().unwrap());
    let serial = if serial.len() >= 4
        && serial.is_ascii()
        && !serial.eq_ignore_ascii_case("default")
        && serial.as_bytes().iter().any(|b| *b != serial.as_bytes()[0])
        && serial != "12345678"
    {
        serial.as_bytes()
    } else if !matches!(number, 0 | 1 | 0xffffffff | 0x01010101 | 0x12345678) {
        &base[12..16]
    } else {
        return Descriptor { key: None, pq };
    };
    // Deterministic local lookup key. No serial text in the diagnostics.
    let hash = base[8..12]
        .iter()
        .chain(serial)
        .fold(0xcbf29ce484222325u64, |acc, byte| {
            (acc ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
    Descriptor {
        key: Some(format!("{hash:016x}")),
        pq,
    }
}

pub(super) fn descriptor(id: &str) -> Descriptor {
    if !id.starts_with("DISPLAY\\") {
        return Descriptor::default();
    }
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(format!(
            "SYSTEM\\CurrentControlSet\\Enum\\{id}\\Device Parameters"
        ))
        .and_then(|k| k.get_raw_value("EDID"))
        .map(|v| parse(&v.bytes))
        .unwrap_or_default()
}

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
struct Anchors {
    ids: BTreeMap<String, String>,
    duplicate: std::collections::BTreeSet<String>,
}
fn resolve(entries: &[(&str, Option<&str>)], map: &mut Anchors) -> Vec<(String, &'static str)> {
    let mut seen = HashSet::new();
    for key in entries.iter().filter_map(|(_, key)| *key) {
        if !seen.insert(key) {
            map.duplicate.insert(key.to_string());
            map.ids.remove(key);
        }
    }
    let mut used = HashSet::new();
    entries
        .iter()
        .map(|&(path, key)| {
            let mut kind = "path";
            let mut id = path.to_string();
            if let Some(key) = key {
                if map.duplicate.contains(key) {
                    kind = "duplicate";
                } else {
                    kind = "serial";
                    if let Some(anchor) = map.ids.get(key) {
                        id.clone_from(anchor);
                    } else {
                        // A different monitor can reuse the previous dock port.
                        if map.ids.values().any(|old| old == path) {
                            id = format!("{path}~{key}");
                        }
                        if map.ids.len() < 512 {
                            map.ids.insert(key.to_owned(), id.clone());
                        }
                    }
                }
            } else if map.ids.values().any(|old| old == path) {
                // Missing EDID must not inherit a known panel's calibration.
                id.push_str("~path");
            }
            if !used.insert(id.clone()) {
                kind = "duplicate";
                id = format!("{path}~{}", used.len());
                used.insert(id.clone());
            }
            (id, kind)
        })
        .collect()
}

pub(super) fn assign(paths: &mut [super::Path], persist: bool) {
    let file = crate::config::data_dir().join("display-anchors.json");
    let old: Anchors = std::fs::read(&file)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    let mut map = old.clone();
    let entries = paths
        .iter()
        .map(|p| (p.id.as_str(), p.edid.key.as_deref()))
        .collect::<Vec<_>>();
    let identities = resolve(&entries, &mut map);
    for (p, (key, kind)) in paths.iter_mut().zip(identities) {
        p.anchor = key;
        p.identity = kind;
    }
    if persist
        && map != old
        && let Err(error) = crate::config::atomic_save(&file, &map)
    {
        eprintln!("display identity cache: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swapping_two_identical_models_between_ports_keeps_the_right_settings() {
        let mut map = Anchors::default();
        resolve(&[("A", Some("left")), ("B", Some("right"))], &mut map);
        for _ in 0..10 {
            assert_eq!(
                resolve(&[("A", Some("right")), ("B", Some("left"))], &mut map),
                [("B".into(), "serial"), ("A".into(), "serial")]
            );
            assert_eq!(resolve(&[("dock", Some("left"))], &mut map)[0].0, "A");
        }
        assert_ne!(resolve(&[("A", Some("replacement"))], &mut map)[0].0, "A");
    }
    #[test]
    fn duplicate_serial_never_follows_one_of_the_twins() {
        let mut map = Anchors::default();
        let twins = resolve(&[("A", Some("same")), ("B", Some("same"))], &mut map);
        assert_ne!(twins[0].0, twins[1].0);
        assert_eq!(
            resolve(&[("dock", Some("same"))], &mut map)[0],
            ("dock".into(), "duplicate")
        );
    }
    #[test]
    fn validate_edid_and_cta_boundaries() {
        let mut b = [0u8; 256];
        b[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
        b[12] = 42;
        b[126] = 1;
        b[128..136].copy_from_slice(&[2, 3, 8, 0, 0xe3, 6, 4, 0]);
        for chunk in b.as_chunks_mut::<128>().0 {
            chunk[127] = 0u8.wrapping_sub(chunk.iter().fold(0u8, |s, n| s.wrapping_add(*n)));
        }
        assert!(parse(&b[..127]).key.is_none());
        let truncated = parse(&b[..255]);
        assert!(!truncated.pq && truncated.key.is_some());
        assert!(parse(&b).pq && parse(&b).key.is_some());
        b[130] = 255;
        assert!(!parse(&b).pq);
        b[12] = 0;
        assert!(parse(&b).key.is_none());
    }
}
