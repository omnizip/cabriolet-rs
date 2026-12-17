//! LIT parser conformance against the Microsoft Reader fixtures.

use cabriolet::lit::{Lit, GUID_DESENCRYPT, GUID_LZXCOMPRESS};
use cabriolet::Error;

fn fixture_dir() -> String {
    std::env::var("CABRIOLET_FIXTURES_DIR")
        .unwrap_or_else(|_| "../cabriolet/spec/fixtures".to_string())
}

fn load(name: &str) -> Option<Vec<u8>> {
    let path = format!("{}/atudl_lit/{name}", fixture_dir());
    match std::fs::read(&path) {
        Ok(data) => Some(data),
        Err(e) => {
            eprintln!("skipping: fixture not readable at {path}: {e}");
            None
        }
    }
}

#[test]
fn bill_lit_parses_metadata_and_manifest() {
    let Some(data) = load("bill.lit") else {
        return;
    };
    let lit = Lit::parse(data).expect("parse bill.lit");
    assert_eq!(lit.version, 1);
    assert_eq!(lit.pieces.len(), 5);
    assert_eq!(lit.content_offset, 9176);
    let dir = lit.directory.as_ref().expect("directory");
    assert_eq!(dir.num_chunks, 1);
    assert_eq!(dir.chunk_size, 8192);
    assert_eq!(dir.entries.len(), 41);

    let manifest_entry = lit.find("/manifest").expect("manifest entry");
    assert_eq!(manifest_entry.section, 0);
    assert_eq!(manifest_entry.offset, 201);
    assert_eq!(manifest_entry.size, 276);
    let manifest_bytes = lit.extract_file("/manifest").expect("manifest bytes");
    assert_eq!(manifest_bytes.len(), 276);

    let manifest = lit.manifest.as_ref().expect("manifest");
    assert_eq!(manifest.mappings.len(), 1);
    let mapping = &manifest.mappings[0];
    assert_eq!(mapping.internal_name, "bill2");
    assert_eq!(mapping.original_name, "bill2.htm");
    assert_eq!(mapping.content_type, "text/html");
    assert_eq!(mapping.offset, 0);
    assert_eq!(mapping.group, 0);
    assert!(manifest.find_by_internal("bill2").is_some());

    assert_eq!(lit.drm_level, 1);
    let section2 = lit.sections[2].as_ref().expect("EbEncryptDS section");
    assert_eq!(section2.name, "EbEncryptDS");
    assert!(section2.encrypted);
    assert!(section2.compressed);
    assert_eq!(section2.window_size, Some(18));
    assert_eq!(section2.uncompressed_length, 3708);
    assert_eq!(section2.compressed_length, 1966);
    assert_eq!(section2.reset_interval, 32768);
    assert!(section2.reset_table.is_empty());
    assert_eq!(
        section2.transforms,
        vec![GUID_DESENCRYPT.to_string(), GUID_LZXCOMPRESS.to_string()]
    );

    let section3 = lit.sections[3].as_ref().expect("EbEncryptOnlyDS section");
    assert_eq!(section3.name, "EbEncryptOnlyDS");
    assert!(section3.encrypted);
    assert!(!section3.compressed);
    assert_eq!(section3.transforms, vec![GUID_DESENCRYPT.to_string()]);

    let namelist = lit
        .extract_file("::DataSpace/NameList")
        .expect("namelist bytes");
    assert_eq!(&namelist[..4], &[0x3c, 0x00, 0x04, 0x00]);

    let encrypted = lit.extract_file("/data/bill2/content");
    assert!(matches!(encrypted, Err(Error::Unsupported { .. })));
    assert!(lit.extract_file("/does-not-exist").is_err());
}

#[test]
fn greek_art_lit_parses() {
    let Some(data) = load("A History of Greek Art.lit") else {
        return;
    };
    let lit = Lit::parse(data).expect("parse Greek Art");
    assert_eq!(lit.pieces.len(), 5);
    assert_eq!(lit.content_offset, 9176);
    let dir = lit.directory.as_ref().expect("directory");
    assert_eq!(dir.entries.len(), 45);
    let manifest = lit.manifest.as_ref().expect("manifest");
    assert_eq!(manifest.mappings.len(), 1);
    let section2 = lit.sections[2].as_ref().expect("section 2");
    assert_eq!(section2.name, "EbEncryptDS");
    assert!(section2.encrypted && section2.compressed);
    assert_eq!(section2.window_size, Some(18));
    assert_eq!(section2.uncompressed_length, 313146);
    assert_eq!(section2.compressed_length, 107126);
    assert_eq!(section2.reset_interval, 32768);
    assert_eq!(section2.reset_table.len(), 9);
    assert_eq!(lit.drm_level, 1);
}

#[test]
fn journey_lit_parses() {
    let Some(data) = load("A Journey To The Center Of The Earth.lit") else {
        return;
    };
    let lit = Lit::parse(data).expect("parse Journey");
    let dir = lit.directory.as_ref().expect("directory");
    assert_eq!(dir.entries.len(), 134);
    let manifest = lit.manifest.as_ref().expect("manifest");
    assert_eq!(manifest.mappings.len(), 46);
    let first = &manifest.mappings[0];
    assert_eq!(first.original_name, "Chapter1.htm");
    assert_eq!(first.content_type, "text/html");
    let section2 = lit.sections[2].as_ref().expect("section 2");
    assert_eq!(section2.uncompressed_length, 542303);
    assert_eq!(section2.compressed_length, 179812);
    assert_eq!(section2.reset_table.len(), 16);
}

#[test]
fn lit_rejects_non_lit() {
    assert!(Lit::parse(b"not a lit file".to_vec()).is_err());
    assert!(Lit::parse(Vec::new()).is_err());
}
