use std::collections::BTreeMap;
use std::process::Command;

use serde_json::Value;

const ALLOWED: &[(&str, &[&str])] = &[
    ("lazyai-domain", &[]),
    ("lazyai-app", &["lazyai-domain"]),
    ("lazyai-infra", &["lazyai-domain", "lazyai-app"]),
    ("lazyai-tui", &["lazyai-domain", "lazyai-app"]),
    (
        "lazyai",
        &["lazyai-domain", "lazyai-app", "lazyai-infra", "lazyai-tui"],
    ),
];

const DOMAIN_EXTERNAL: &[&str] = &["thiserror"];
const APP_EXTERNAL: &[&str] = &["serde"];

fn workspace_dependencies() -> BTreeMap<String, Vec<String>> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(output.status.success(), "cargo metadata failed");
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("metadata is json");
    metadata["packages"]
        .as_array()
        .expect("packages array")
        .iter()
        .map(|package| {
            let dependencies = package["dependencies"]
                .as_array()
                .expect("dependencies array")
                .iter()
                .filter(|d| d["kind"].is_null())
                .map(|d| d["name"].as_str().expect("name").to_string())
                .collect();
            (
                package["name"].as_str().expect("name").to_string(),
                dependencies,
            )
        })
        .collect()
}

#[test]
fn layers_depend_only_on_lower_layers() {
    let packages = workspace_dependencies();
    for (package, allowed) in ALLOWED {
        let dependencies = packages
            .get(*package)
            .unwrap_or_else(|| panic!("{package} is a workspace member"));
        for dependency in dependencies.iter().filter(|d| d.starts_with("lazyai")) {
            assert!(
                allowed.contains(&dependency.as_str()),
                "{package} must not depend on {dependency}"
            );
        }
    }
}

#[test]
fn inner_layers_stay_free_of_io_crates() {
    let packages = workspace_dependencies();
    for (package, external) in [
        ("lazyai-domain", DOMAIN_EXTERNAL),
        ("lazyai-app", APP_EXTERNAL),
    ] {
        for dependency in &packages[package] {
            assert!(
                dependency.starts_with("lazyai") || external.contains(&dependency.as_str()),
                "{package} must not depend on {dependency}"
            );
        }
    }
}
