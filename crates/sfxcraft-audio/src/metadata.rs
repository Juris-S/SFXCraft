//! Embedded metadata reader (BWF `bext`, iXML, RIFF INFO, ID3, Vorbis comments).
//!
//! Read-only: files are opened for reading and never written. Every parser is
//! bounded (chunk size caps, no recursion) and failure of any one source yields an
//! empty field instead of an error, so a corrupt tag never hides the sound itself.

use sfxcraft_core::SoundMetadata;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const MAX_BEXT: u32 = 64 * 1024;
const MAX_IXML: u32 = 2 * 1024 * 1024;
const MAX_INFO: u32 = 256 * 1024;
/// Stop walking RIFF chunks after this many, so a hostile file cannot loop forever.
const MAX_CHUNKS: usize = 4096;

/// Read embedded metadata for a file of the given lower-case extension.
pub fn read(path: &Path, ext: &str) -> SoundMetadata {
    match ext {
        "wav" => read_wav(path).unwrap_or_default(),
        "flac" => read_flac(path).unwrap_or_default(),
        "ogg" => read_ogg(path).unwrap_or_default(),
        "mp3" => read_mp3(path).unwrap_or_default(),
        _ => SoundMetadata::default(),
    }
}

/// Decode text from a tag: lossy UTF-8, NULs and surrounding whitespace removed.
fn clean(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

// ---------------------------------------------------------------- WAV / RIFF

fn read_wav(path: &Path) -> Option<SoundMetadata> {
    let mut f = BufReader::new(File::open(path).ok()?);
    let mut head = [0u8; 12];
    f.read_exact(&mut head).ok()?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return None;
    }
    let file_len = f.get_ref().metadata().ok()?.len();
    let mut meta = SoundMetadata::default();
    let mut pos = 12u64;

    for _ in 0..MAX_CHUNKS {
        if pos + 8 > file_len {
            break;
        }
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut hdr = [0u8; 8];
        if f.read_exact(&mut hdr).is_err() {
            break;
        }
        let id = [hdr[0], hdr[1], hdr[2], hdr[3]];
        let size = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
        let body = pos + 8;
        match &id {
            b"bext" if (346..=MAX_BEXT).contains(&size) => {
                if let Some(buf) = read_exact_vec(&mut f, size) {
                    parse_bext(&buf, &mut meta);
                }
            }
            b"iXML" if size <= MAX_IXML => {
                if let Some(buf) = read_exact_vec(&mut f, size) {
                    parse_ixml(&buf, &mut meta);
                }
            }
            b"LIST" if (4..=MAX_INFO).contains(&size) => {
                if let Some(buf) = read_exact_vec(&mut f, size) {
                    if &buf[0..4] == b"INFO" {
                        parse_info(&buf[4..], &mut meta);
                    }
                }
            }
            _ => {}
        }
        // Chunks are word aligned.
        pos = body + size as u64 + (size as u64 & 1);
    }
    Some(meta)
}

fn read_exact_vec(f: &mut BufReader<File>, size: u32) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; size as usize];
    f.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn parse_bext(b: &[u8], m: &mut SoundMetadata) {
    m.bext_description = clean(&b[0..256]);
    m.originator = clean(&b[256..288]);
    m.originator_date = clean(&b[320..330]);
    m.originator_time = clean(&b[330..338]);
    let lo = u32::from_le_bytes([b[338], b[339], b[340], b[341]]) as u64;
    let hi = u32::from_le_bytes([b[342], b[343], b[344], b[345]]) as u64;
    m.time_reference = Some((hi << 32) | lo);
}

fn parse_info(mut b: &[u8], m: &mut SoundMetadata) {
    while b.len() >= 8 {
        let id = &b[0..4];
        let size = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
        let end = 8usize.saturating_add(size).min(b.len());
        let text = clean(&b[8..end]);
        match id {
            b"INAM" => m.title = text,
            b"IART" => m.artist = text,
            b"IPRD" => m.album = text,
            b"ICRD" => m.year = text,
            b"IGNR" => m.genre = text,
            b"ICMT" => m.comment = text,
            _ => {}
        }
        let next = end.saturating_add(size & 1);
        if next >= b.len() {
            break;
        }
        b = &b[next..];
    }
}

fn parse_ixml(raw: &[u8], m: &mut SoundMetadata) {
    // iXML is frequently NUL padded and sometimes carries a BOM.
    let end = raw.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    let text = String::from_utf8_lossy(&raw[..end]);
    let text = text.trim_start_matches('\u{feff}').trim();
    let opts = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: 50_000,
    };
    let Ok(doc) = roxmltree::Document::parse_with_options(text, opts) else {
        return;
    };
    let find = |names: &[&str]| -> String {
        for name in names {
            let hit = doc
                .descendants()
                .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name))
                .and_then(|n| n.text())
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty());
            if let Some(v) = hit {
                return v;
            }
        }
        String::new()
    };
    m.category = find(&["CATEGORY"]);
    m.subcategory = find(&["SUBCATEGORY"]);
    m.user_category = find(&["USER_CATEGORY"]);
    m.cat_id = find(&["CATID", "USER_CATID"]);
    m.scene = find(&["SCENE"]);
    m.take = find(&["TAKE"]);
    m.tape = find(&["TAPE"]);
    m.user_comment = find(&["USER_COMMENT", "USER_DESCRIPTION", "NOTE"]);
}

// ------------------------------------------------------------ tag-based formats

/// Apply a Vorbis-comment style key (case-insensitive) to the metadata.
fn apply_tag(m: &mut SoundMetadata, key: &str, value: &str) {
    let value = value.trim().to_string();
    if value.is_empty() {
        return;
    }
    match key.to_ascii_uppercase().as_str() {
        "TITLE" => m.title = value,
        "ARTIST" => m.artist = value,
        "ALBUM" => m.album = value,
        "DATE" | "YEAR" => m.year = value,
        "GENRE" => m.genre = value,
        "COMMENT" | "DESCRIPTION" => m.comment = value,
        _ => {}
    }
}

fn read_flac(path: &Path) -> Option<SoundMetadata> {
    let reader = claxon::FlacReader::open(path).ok()?;
    let mut m = SoundMetadata::default();
    for (k, v) in reader.tags() {
        apply_tag(&mut m, k, v);
    }
    Some(m)
}

fn read_ogg(path: &Path) -> Option<SoundMetadata> {
    let reader =
        lewton::inside_ogg::OggStreamReader::new(BufReader::new(File::open(path).ok()?)).ok()?;
    let mut m = SoundMetadata::default();
    for (k, v) in &reader.comment_hdr.comment_list {
        apply_tag(&mut m, k, v);
    }
    Some(m)
}

fn read_mp3(path: &Path) -> Option<SoundMetadata> {
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::{MetadataOptions, StandardTagKey};
    use symphonia::core::probe::Hint;

    let mss = MediaSourceStream::new(Box::new(File::open(path).ok()?), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;

    let mut m = SoundMetadata::default();
    let mut take = |tags: &[symphonia::core::meta::Tag]| {
        for t in tags {
            let key = match t.std_key {
                Some(StandardTagKey::TrackTitle) => "TITLE",
                Some(StandardTagKey::Artist) => "ARTIST",
                Some(StandardTagKey::Album) => "ALBUM",
                Some(StandardTagKey::Date) => "DATE",
                Some(StandardTagKey::Genre) => "GENRE",
                Some(StandardTagKey::Comment) => "COMMENT",
                _ => continue,
            };
            if m_is_unset(&m, key) {
                apply_tag(&mut m, key, &t.value.to_string());
            }
        }
    };
    // ID3v2 found before the first frame lands in the probe result; tags found by the
    // format reader land in the container metadata.
    if let Some(rev) = probed.metadata.get().as_ref().and_then(|md| md.current()) {
        take(rev.tags());
    }
    if let Some(rev) = probed.format.metadata().current() {
        take(rev.tags());
    }
    Some(m)
}

fn m_is_unset(m: &SoundMetadata, key: &str) -> bool {
    match key {
        "TITLE" => m.title.is_empty(),
        "ARTIST" => m.artist.is_empty(),
        "ALBUM" => m.album.is_empty(),
        "DATE" => m.year.is_empty(),
        "GENRE" => m.genre.is_empty(),
        "COMMENT" => m.comment.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = id.to_vec();
        v.extend_from_slice(&(body.len() as u32).to_le_bytes());
        v.extend_from_slice(body);
        if body.len() % 2 == 1 {
            v.push(0);
        }
        v
    }

    fn wav(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&8000u32.to_le_bytes());
        fmt.extend_from_slice(&16000u32.to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        let mut body = b"WAVE".to_vec();
        body.extend(chunk(b"fmt ", &fmt));
        body.extend(chunk(b"data", &[0u8; 16]));
        for c in chunks {
            body.extend_from_slice(c);
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }

    fn bext_chunk() -> Vec<u8> {
        let mut b = vec![0u8; 602];
        b[..9].copy_from_slice(b"Door slam");
        b[256..264].copy_from_slice(b"Recorder");
        b[320..330].copy_from_slice(b"2026-12-13");
        b[330..338].copy_from_slice(b"10:11:12");
        b[338..342].copy_from_slice(&5u32.to_le_bytes());
        b[342..346].copy_from_slice(&1u32.to_le_bytes());
        chunk(b"bext", &b)
    }

    fn write_tmp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("sfxcraft_meta_tests");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::File::create(&p).unwrap().write_all(bytes).unwrap();
        p
    }

    #[test]
    fn reads_bext() {
        let p = write_tmp("bext.wav", &wav(&[bext_chunk()]));
        let m = read(&p, "wav");
        assert_eq!(m.bext_description, "Door slam");
        assert_eq!(m.originator, "Recorder");
        assert_eq!(m.originator_date, "2026-12-13");
        assert_eq!(m.originator_time, "10:11:12");
        assert_eq!(m.time_reference, Some((1u64 << 32) | 5));
    }

    #[test]
    fn reads_ixml_with_padding_and_bom() {
        let xml = "\u{feff}<BWFXML><USER><CATEGORY>DOOR</CATEGORY><SUBCATEGORY>WOOD</SUBCATEGORY>\
                   <CATID>DOORWood</CATID><USER_COMMENT>big slam</USER_COMMENT></USER>\
                   <SPEED><TAPE>T1</TAPE></SPEED><BEXT/><SCENE>12</SCENE><TAKE>3</TAKE></BWFXML>";
        let mut body = xml.as_bytes().to_vec();
        body.extend_from_slice(&[0, 0, 0]);
        let p = write_tmp("ixml.wav", &wav(&[chunk(b"iXML", &body)]));
        let m = read(&p, "wav");
        assert_eq!(m.category, "DOOR");
        assert_eq!(m.subcategory, "WOOD");
        assert_eq!(m.cat_id, "DOORWood");
        assert_eq!(m.user_comment, "big slam");
        assert_eq!(m.tape, "T1");
        assert_eq!(m.scene, "12");
        assert_eq!(m.take, "3");
    }

    #[test]
    fn reads_info_list() {
        let mut list = b"INFO".to_vec();
        list.extend(chunk(b"INAM", b"Slam\0"));
        list.extend(chunk(b"IART", b"Jo\0"));
        list.extend(chunk(b"ICMT", b"loud\0"));
        let p = write_tmp("info.wav", &wav(&[chunk(b"LIST", &list)]));
        let m = read(&p, "wav");
        assert_eq!(m.title, "Slam");
        assert_eq!(m.artist, "Jo");
        assert_eq!(m.comment, "loud");
    }

    #[test]
    fn corrupt_and_truncated_files_do_not_panic() {
        // iXML that is not XML, and a bext shorter than the fixed layout.
        let p = write_tmp(
            "bad.wav",
            &wav(&[chunk(b"iXML", b"<<<not xml"), chunk(b"bext", &[1u8; 10])]),
        );
        assert!(read(&p, "wav").is_empty());

        // A chunk that claims more bytes than the file holds.
        let mut bytes = wav(&[bext_chunk()]);
        bytes.truncate(bytes.len() - 100);
        let p = write_tmp("trunc.wav", &bytes);
        let _ = read(&p, "wav");

        // Not RIFF at all, and an empty file.
        assert!(read(&write_tmp("junk.wav", b"hello world, not a wav"), "wav").is_empty());
        assert!(read(&write_tmp("empty.wav", b""), "wav").is_empty());
        assert!(read(&write_tmp("missing.flac", b"nope"), "flac").is_empty());
    }

    #[test]
    fn reading_never_modifies_the_file() {
        let bytes = wav(&[bext_chunk()]);
        let p = write_tmp("ro.wav", &bytes);
        let _ = read(&p, "wav");
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }

    #[test]
    fn vorbis_style_keys_map_case_insensitively() {
        let mut m = SoundMetadata::default();
        apply_tag(&mut m, "title", "A");
        apply_tag(&mut m, "Description", "B");
        apply_tag(&mut m, "DATE", "  ");
        assert_eq!(m.title, "A");
        assert_eq!(m.comment, "B");
        assert!(m.year.is_empty());
    }
}
