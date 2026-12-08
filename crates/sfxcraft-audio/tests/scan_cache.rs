#![cfg(not(target_arch = "wasm32"))]

use sfxcraft_audio::{scan_local_folder_cached, ScanCache};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_copy_of_fixtures(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dst =
        std::env::temp_dir().join(format!("sfxcraft_scan_cache_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dst);
    fs::create_dir_all(&dst).unwrap();
    for entry in fs::read_dir(&src).unwrap().flatten() {
        if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), dst.join(entry.file_name())).unwrap();
        }
    }
    dst
}

#[test]
fn unchanged_files_reuse_cache_changed_files_reprobe_deleted_files_drop() {
    let root = temp_copy_of_fixtures("incr");
    let (items, mut cache) = scan_local_folder_cached(&root, &ScanCache::new());
    assert!(items.len() >= 4, "expected all fixture formats");
    assert_eq!(cache.len(), items.len());

    // Sentinel on every cached item: survives only if the file is not re-probed.
    for e in cache.values_mut() {
        e.item.description = "sentinel".to_string();
    }

    // Change one file (size differs), delete another.
    let mut files: Vec<PathBuf> = cache.keys().cloned().collect();
    files.sort();
    let changed = files[0].clone();
    let deleted = files[1].clone();
    let mut bytes = fs::read(&changed).unwrap();
    bytes.extend_from_slice(&[0u8; 16]);
    fs::write(&changed, bytes).unwrap();
    fs::remove_file(&deleted).unwrap();

    let (items2, cache2) = scan_local_folder_cached(&root, &cache);
    assert_eq!(items2.len(), items.len() - 1);
    assert!(
        !cache2.contains_key(&deleted),
        "deleted file must be pruned"
    );
    assert_eq!(
        cache2[&changed].item.description, "",
        "changed file must be re-probed"
    );
    for (path, e) in &cache2 {
        if path != &changed {
            assert_eq!(
                e.item.description,
                "sentinel",
                "{} was re-probed",
                path.display()
            );
        }
    }
    let _ = fs::remove_dir_all(&root);
}
