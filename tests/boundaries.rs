//! Crate boundary enforcement.
//!
//! Each workspace crate may depend only on the crates listed for it below. This keeps
//! the dependency graph acyclic and layered, and keeps heavy dependencies in one crate
//! each: `wgpu` only in render, `parry3d` only in validate, `gltf` only in assets,
//! `tokio`/`rmcp` only in mcp.
//!
//! Changing an allowlist is a design decision: it is made in the issue and written by
//! the test writer, never by the implementer.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

/// Allowed normal (non-dev) dependencies per crate.
fn allowed_normal() -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let table: &[(&str, &[&str])] = &[
        ("vektoris-core", &["glam", "serde", "thiserror"]),
        (
            "vektoris-schema",
            &[
                "vektoris-core",
                "serde",
                "serde_json",
                "ron",
                "schemars",
                "serde_path_to_error",
                "thiserror",
            ],
        ),
        (
            "vektoris-assets",
            &[
                "vektoris-core",
                "serde",
                "serde_json",
                "gltf",
                "sha2",
                "thiserror",
            ],
        ),
        ("vektoris-anim", &["vektoris-core", "serde", "thiserror"]),
        ("vektoris-camera", &["vektoris-core", "serde", "thiserror"]),
        (
            "vektoris-scene",
            &[
                "vektoris-core",
                "vektoris-schema",
                "vektoris-assets",
                "vektoris-anim",
                "vektoris-camera",
                "serde",
                "thiserror",
            ],
        ),
        (
            "vektoris-validate",
            &[
                "vektoris-core",
                "vektoris-scene",
                // #25 (owner decision 2026-12-15): framing needs `Camera::project`,
                // validator tests build `Scene::new(Camera::look_at(..))`.
                "vektoris-camera",
                "parry3d",
                "serde",
                "thiserror",
            ],
        ),
        (
            "vektoris-render",
            &[
                "vektoris-core",
                "vektoris-scene",
                "vektoris-camera",
                "wgpu",
                "pollster",
                "bytemuck",
                "image",
                "thiserror",
            ],
        ),
        (
            "vektoris",
            &[
                "vektoris-core",
                "vektoris-schema",
                "vektoris-assets",
                "vektoris-anim",
                "vektoris-camera",
                "vektoris-scene",
                "vektoris-validate",
                "vektoris-render",
                // #10: the facade's `Error` derives `thiserror::Error` and
                // `render_gltf_still` returns (and re-exports) `image::RgbaImage`.
                "image",
                "thiserror",
                // #23: `ErrorReport` is serde-serialisable with a `serde_json::Value`
                // `details` object (shared by cli and mcp).
                "serde",
                "serde_json",
            ],
        ),
        (
            "vektoris-cli",
            &["vektoris", "clap", "anyhow", "serde", "serde_json"],
        ),
        (
            "vektoris-mcp",
            &[
                "vektoris",
                "rmcp",
                "tokio",
                "anyhow",
                "serde",
                "serde_json",
                "schemars",
            ],
        ),
        (
            "vektoris-testkit",
            &["image", "serde", "serde_json", "thiserror"],
        ),
    ];
    table
        .iter()
        .map(|(name, deps)| (*name, deps.iter().copied().collect()))
        .collect()
}

/// Dev-dependencies every crate may use in addition to its normal allowlist.
const ALLOWED_DEV: &[&str] = &["vektoris-testkit", "approx", "tempfile", "serde_json"];

/// Workspace members exempt from allowlists (test-only packages).
const EXEMPT: &[&str] = &["vektoris-tests"];

#[derive(Debug)]
struct Member {
    name: String,
    normal: Vec<String>,
    dev: Vec<String>,
}

fn workspace_members() -> Vec<Member> {
    let cargo = option_env!("CARGO").unwrap_or("cargo");
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(vektoris_testkit::paths::workspace_root())
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let meta: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse cargo metadata");
    let packages = meta["packages"].as_array().expect("packages array");
    packages
        .iter()
        .map(|p| {
            let mut normal = Vec::new();
            let mut dev = Vec::new();
            for d in p["dependencies"].as_array().expect("dependencies array") {
                let name = d["name"].as_str().expect("dep name").to_owned();
                match d["kind"].as_str() {
                    None => normal.push(name),
                    Some("dev") => dev.push(name),
                    Some(_) => normal.push(name), // build-dependencies count as normal
                }
            }
            Member {
                name: p["name"].as_str().expect("package name").to_owned(),
                normal,
                dev,
            }
        })
        .collect()
}

#[test]
fn every_member_has_an_allowlist() {
    let allowed = allowed_normal();
    let unknown: Vec<String> = workspace_members()
        .into_iter()
        .map(|m| m.name)
        .filter(|n| !allowed.contains_key(n.as_str()) && !EXEMPT.contains(&n.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "workspace members without a boundary allowlist: {unknown:?}. A new crate needs a design decision in its issue."
    );
}

#[test]
fn dependencies_respect_crate_boundaries() {
    let allowed = allowed_normal();
    let mut violations = Vec::new();
    for member in workspace_members() {
        let Some(list) = allowed.get(member.name.as_str()) else {
            continue;
        };
        for dep in &member.normal {
            if !list.contains(dep.as_str()) {
                violations.push(format!("{} -> {dep} (dependency)", member.name));
            }
        }
        for dep in &member.dev {
            if !list.contains(dep.as_str()) && !ALLOWED_DEV.contains(&dep.as_str()) {
                violations.push(format!("{} -> {dep} (dev-dependency)", member.name));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "crate boundary violations (see CLAUDE.md, Crate boundaries):\n  {}",
        violations.join("\n  ")
    );
}
