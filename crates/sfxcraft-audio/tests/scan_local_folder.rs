#![cfg(not(target_arch = "wasm32"))]

use sfxcraft_audio::scan_local_folder;
use std::collections::HashMap;
use std::path::Path;

#[test]
fn scan_reads_real_metadata_for_each_format() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let items = scan_local_folder(&root);
    let by_ext: HashMap<String, _> = items
        .into_iter()
        .map(|s| (s.file_format.clone(), s))
        .collect();

    for ext in ["wav", "flac", "ogg", "mp3"] {
        let item = by_ext
            .get(ext)
            .unwrap_or_else(|| panic!("missing {ext} fixture"));
        assert_eq!(item.sample_rate, 44100, "{ext} sample rate");
        assert_eq!(item.channels, 2, "{ext} channels");
        assert!(
            (item.duration_secs - 2.0).abs() < 0.1,
            "{ext} duration was {}",
            item.duration_secs
        );
        assert_eq!(item.pack_name, "fixtures");
        assert_eq!(item.subfolder, "Root");
        assert!(item.is_local_disk);
        assert!(item.name.starts_with("probe_test"));
    }

    // Lossless formats keep their true bit depth; lossy probes report the 16-bit placeholder.
    assert_eq!(by_ext["wav"].bit_depth, 16);
    assert_eq!(by_ext["flac"].bit_depth, 16);
}
