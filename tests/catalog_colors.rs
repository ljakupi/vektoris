//! Colours of the two untextured Kenney kits in the bundled catalog (issue #146). Their files
//! store sRGB values in `baseColorFactor`, so their entries have `base_color_encoding: srgb`.
//!
//! AC6: `Catalog::verify()` on the bundled index is covered by `catalog.rs` and
//! `catalog_core_set.rs`; the descriptions are checked against renders by the reviewer.

use std::collections::BTreeMap;

use serde_json::Value;
use vektoris_assets::catalog::{Catalog, CatalogEntry};
use vektoris_assets::gltf_import::ColorEncoding;
use vektoris_assets::normalize::Axis;
use vektoris_testkit::paths::workspace_root;

const FIELD: &str = "base_color_encoding";

/// The kits with sRGB factors: folder, number of models, `license.source_name` and
/// `license.source_url`.
const SRGB_KITS: [(&str, usize, &str, &str); 2] = [
    (
        "kenney_nature_kit",
        329,
        "Nature Kit",
        "https://kenney.nl/assets/nature-kit",
    ),
    (
        "kenney_furniture_kit",
        140,
        "Furniture Kit",
        "https://kenney.nl/assets/furniture-kit",
    ),
];

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("bundled catalog: {e}"),
    }
}

fn in_kit(file: &str, folder: &str) -> bool {
    file.starts_with(&format!("core/kenney/{folder}/"))
}

// AC4: in the JSON text of the index exactly the entries of the two kits (329 and 140) have
// `"srgb"`; every other entry has no such field, so it is written as before. The licences of
// the two kits are unchanged.
#[test]
fn exactly_the_two_untextured_kits_are_srgb() {
    let catalog = bundled();
    let text = std::fs::read_to_string(catalog.root().join("index.json")).expect("read index.json");
    let index: Value = serde_json::from_str(&text).expect("index.json is JSON");
    let entries = index["entries"].as_array().expect("entries is an array");

    let mut srgb = BTreeMap::new();
    let mut wrong = Vec::new();
    for entry in entries {
        let file = entry["file"].as_str().expect("file is a string");
        let kit = SRGB_KITS.iter().find(|kit| in_kit(file, kit.0));
        let expected = kit.map(|_| Value::from("srgb"));
        if entry.get(FIELD) != expected.as_ref() {
            wrong.push(format!("{}: {:?}", entry["id"], entry.get(FIELD)));
        } else if let Some((folder, _, name, url)) = kit {
            *srgb.entry(*folder).or_insert(0_usize) += 1;
            let license = &entry["license"];
            let license_ok = license["spdx"] == "CC0-1.0"
                && license["author"] == "Kenney"
                && license["source_name"] == *name
                && license["source_url"] == *url;
            assert!(license_ok, "{}: licence {license}", entry["id"]);
        }
    }
    assert!(
        wrong.is_empty(),
        "{} entries with a wrong {FIELD}, first: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(5)]
    );
    let expected: BTreeMap<&str, usize> = SRGB_KITS.iter().map(|k| (k.0, k.1)).collect();
    assert_eq!(srgb, expected, "srgb entries per kit");
}

// AC4: the setting comes from the pack manifests: the two kits have `"srgb"`, and no other
// manifest has the field. A later ingestion therefore keeps it.
#[test]
fn only_the_two_manifests_have_the_setting() {
    let mut found = BTreeMap::new();
    for item in std::fs::read_dir(workspace_root().join("catalog/packs")).expect("read packs") {
        let path = item.expect("directory entry").path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read the manifest");
        let manifest: Value = serde_json::from_str(&text).expect("the manifest is JSON");
        if let Some(value) = manifest.get(FIELD) {
            let pack = manifest["pack"].as_str().expect("pack is a string");
            found.insert(pack.to_owned(), value.clone());
        }
    }
    let expected: BTreeMap<String, Value> = SRGB_KITS
        .iter()
        .map(|kit| (kit.0.to_owned(), Value::from("srgb")))
        .collect();
    assert_eq!(found, expected, "manifests with {FIELD}");
}

/// Facts about an entry that the colour setting must not change, as recorded before #146.
struct Recorded {
    id: &'static str,
    sha256: &'static str,
    dimensions_m: [f32; 3],
    scale: f32,
    forward: Axis,
    encoding: ColorEncoding,
}

const RECORDED: [Recorded; 6] = [
    Recorded {
        id: "nature/tree_oak",
        sha256: "d7fd8773674928c50c11b66d12c636d49bdcc15a8b1c7fbb98e6f63a3439a3f3",
        dimensions_m: [1.921_662, 3.678_719_8, 2.218_944],
        scale: 3.0,
        forward: Axis::NegZ,
        encoding: ColorEncoding::Srgb,
    },
    Recorded {
        id: "prop/bed",
        sha256: "ed064d4d9e6cf0c87f9146cb38a652d0df5427b60d0486fed190ab74d9510df4",
        dimensions_m: [1.004_592_9, 0.821_216_7, 2.241_977_7],
        scale: 3.0,
        forward: Axis::NegZ,
        encoding: ColorEncoding::Srgb,
    },
    Recorded {
        id: "furniture/table",
        sha256: "ff1a94498d023957f4bc3ff6f55a7a82977d336dbf01a573b3364f03afe5ff61",
        dimensions_m: [1.767_124_7, 0.686_141_3, 0.939_483_94],
        scale: 2.1,
        forward: Axis::PosZ,
        encoding: ColorEncoding::Srgb,
    },
    Recorded {
        id: "furniture/chair",
        sha256: "c8a11eec93e89e31250ba91afc1b8d56c3bec7ae86640fd1239f595ff4180883",
        dimensions_m: [0.42, 0.987, 0.42],
        scale: 2.1,
        forward: Axis::PosZ,
        encoding: ColorEncoding::Srgb,
    },
    Recorded {
        id: "food/apple",
        sha256: "2a80ab65d5bc2cb4f2bca1e8176cbb591849a288596d4b2e76e411338761a526",
        dimensions_m: [0.070_666_04, 0.068_671_234, 0.070_666_04],
        scale: 0.36,
        forward: Axis::PosX,
        encoding: ColorEncoding::Linear,
    },
    Recorded {
        id: "building/commercial_a",
        sha256: "5cf220f90ee3f21e7abe38055ca409a48aa8ef1d5ffab6e2deb99e5a5e1ed5e0",
        dimensions_m: [5.301_527_5, 7.758, 5.64],
        scale: 6.0,
        forward: Axis::NegZ,
        encoding: ColorEncoding::Linear,
    },
];

// AC4: a sample of entries keeps its ID, file hash, size (±0.1 mm) and normalisation, and has
// the encoding of its kit. (The hashes and sizes of all entries are checked against the files
// by `Catalog::verify()`, see the module doc.)
#[test]
fn the_setting_changes_nothing_else() {
    let catalog = bundled();
    let mut wrong_encoding = Vec::new();
    for r in &RECORDED {
        let Some(e) = catalog.get(r.id) else {
            panic!("{}: missing", r.id);
        };
        let CatalogEntry {
            sha256,
            normalize,
            dimensions_m,
            ..
        } = e;
        assert_eq!(sha256, r.sha256, "{}: sha256", r.id);
        assert_eq!(normalize.scale, r.scale, "{}: scale", r.id);
        assert_eq!(normalize.up, Axis::PosY, "{}: up", r.id);
        assert_eq!(normalize.forward, r.forward, "{}: forward", r.id);
        let size_ok = dimensions_m
            .iter()
            .zip(r.dimensions_m)
            .all(|(a, e)| (a - e).abs() <= 1e-4);
        assert!(size_ok, "{}: dimensions_m {dimensions_m:?}", r.id);
        if e.base_color_encoding != r.encoding {
            wrong_encoding.push(r.id);
        }
    }
    assert!(
        wrong_encoding.is_empty(),
        "wrong {FIELD}: {wrong_encoding:?}"
    );
}

// AC5: real models show the stored colours.
// - `nature/tree_oak`, material `leafsGreen`: factor (0.160784, 0.788235, 0.670588) × 255 =
//   (41, 201, 171) = #29c9ab. Read as linear it would be (112, 230, 214).
// - `furniture/table`, its only material `wood`: factor (0.896226, 0.601571, 0.393156) × 255 =
//   (228.5, 153.4, 100.3), #e49a64 within 1. Read as linear it would be (243, 204, 168).
#[test]
fn oak_and_table_have_their_stored_colours() {
    let catalog = bundled();
    let mut problems = Vec::new();
    for (id, expected) in [
        ("nature/tree_oak", [0x29_u8, 0xc9, 0xab]),
        ("furniture/table", [0xe4, 0x9a, 0x64]),
    ] {
        let model = match catalog.load_model(id) {
            Ok(m) => m,
            Err(e) => panic!("{id}: load failed: {e}"),
        };
        let colors: Vec<_> = model
            .meshes
            .iter()
            .map(|m| m.base_color().to_srgb8())
            .collect();
        let found = colors.iter().any(|c| {
            [c.r, c.g, c.b]
                .iter()
                .zip(expected)
                .all(|(a, e)| a.abs_diff(e) <= 2)
        });
        if !found {
            let colors: Vec<String> = colors.iter().map(ToString::to_string).collect();
            problems.push(format!("{id}: no part near {expected:?}, got {colors:?}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
