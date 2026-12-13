#![cfg(not(target_arch = "wasm32"))]

use sfxcraft_audio::{is_ucs_cat_id, scan_local_folder, scan_local_folder_cached};
use std::path::PathBuf;

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

/// Minimal valid mono 8 kHz WAV carrying bext + iXML chunks.
fn tagged_wav(cat_id: &str) -> Vec<u8> {
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&8000u32.to_le_bytes());
    fmt.extend_from_slice(&16000u32.to_le_bytes());
    fmt.extend_from_slice(&2u16.to_le_bytes());
    fmt.extend_from_slice(&16u16.to_le_bytes());
    let mut bext = vec![0u8; 602];
    bext[..9].copy_from_slice(b"Door slam");
    let xml =
        format!("<BWFXML><USER><CATEGORY>DOORS</CATEGORY><CATID>{cat_id}</CATID></USER></BWFXML>");
    let mut body = b"WAVE".to_vec();
    body.extend(chunk(b"fmt ", &fmt));
    body.extend(chunk(b"bext", &bext));
    body.extend(chunk(b"iXML", xml.as_bytes()));
    body.extend(chunk(b"data", &[0u8; 16000]));
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("sfxcraft_scan_meta").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn scan_fills_item_from_embedded_metadata() {
    let root = temp_root("fills");
    std::fs::write(root.join("slam.wav"), tagged_wav("DOORWood")).unwrap();
    let items = scan_local_folder(&root);
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item.description, "Door slam");
    assert_eq!(item.category, "DOORS");
    assert_eq!(item.ucs_code, "DOORWood");
    assert_eq!(item.metadata.cat_id, "DOORWood");
}

#[test]
fn non_ucs_cat_id_keeps_local_placeholder() {
    let root = temp_root("nonucs");
    std::fs::write(root.join("slam.wav"), tagged_wav("not a catid")).unwrap();
    let items = scan_local_folder(&root);
    assert_eq!(items[0].ucs_code, "LOCAL");
}

#[test]
fn cache_from_before_metadata_is_reprobed() {
    let root = temp_root("oldcache");
    std::fs::write(root.join("slam.wav"), tagged_wav("DOORWood")).unwrap();
    let (_, mut cache) = scan_local_folder_cached(&root, &Default::default());
    // Simulate an index written by a build that did not read metadata.
    for e in cache.values_mut() {
        e.data_version = 0;
        e.item.description.clear();
        e.item.metadata = Default::default();
    }
    let (items, _) = scan_local_folder_cached(&root, &cache);
    assert_eq!(items[0].description, "Door slam");
}

#[test]
fn old_index_json_without_new_fields_still_loads() {
    let root = temp_root("oldjson");
    std::fs::write(root.join("slam.wav"), tagged_wav("DOORWood")).unwrap();
    let (_, cache) = scan_local_folder_cached(&root, &Default::default());
    let mut v: serde_json::Value =
        serde_json::to_value(cache.values().collect::<Vec<_>>()).unwrap();
    let entry = &mut v[0];
    entry.as_object_mut().unwrap().remove("data_version");
    entry["item"].as_object_mut().unwrap().remove("metadata");
    let back: Vec<sfxcraft_audio::CachedEntry> = serde_json::from_value(v).unwrap();
    assert_eq!(back[0].data_version, 0);
    assert!(back[0].item.metadata.is_empty());
}

#[test]
fn ucs_cat_id_shape() {
    assert!(is_ucs_cat_id("DOORWood"));
    assert!(is_ucs_cat_id("DSGNBoom"));
    assert!(!is_ucs_cat_id("LOCAL"));
    assert!(!is_ucs_cat_id("door wood"));
    assert!(!is_ucs_cat_id("DOOR_Wood"));
    assert!(!is_ucs_cat_id(""));
}
