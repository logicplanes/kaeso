use std::path::{Path, PathBuf};

use super::*;

fn package(
    name: &str,
    license: Option<&str>,
    source: Option<&str>,
    kinds: &[&str],
) -> serde_json::Value {
    serde_json::json!({
        "id": format!("{name} 1.0.0"),
        "name": name,
        "version": "1.0.0",
        "license": license,
        "license_file": null,
        "repository": format!("https://example.com/{name}"),
        "source": source,
        "manifest_path": format!("/registry/{name}/Cargo.toml"),
        "authors": [format!("{name} Author <{name}@example.com>")],
        "targets": kinds.iter().map(|k| serde_json::json!({ "kind": [k] })).collect::<Vec<_>>(),
    })
}

fn dep(name: &str, kind: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "pkg": format!("{name} 1.0.0"), "dep_kinds": [{ "kind": kind }] })
}

const REGISTRY: Option<&str> = Some("registry+https://github.com/rust-lang/crates.io-index");

// app -> lib (normal) -> deep (normal); app -> macro (proc macro), app -> builder (build), app -> tester (dev);
// app -> sibling, a workspace member, -> sibdep.
fn metadata() -> Metadata {
    serde_json::from_value(serde_json::json!({
        "packages": [
            package("app", Some("MIT"), None, &["bin"]),
            package("sibling", Some("MIT"), None, &["lib"]),
            package("lib", Some("MIT OR Apache-2.0"), REGISTRY, &["lib"]),
            package("deep", Some("ISC"), REGISTRY, &["lib", "custom-build"]),
            package("sibdep", Some("BSD-3-Clause"), Some("git+https://example.com/sibdep"), &["lib"]),
            package("macro", Some("MIT"), REGISTRY, &["proc-macro"]),
            package("macro-built", Some("MIT"), REGISTRY, &["proc-macro", "custom-build"]),
            package("builder", Some("MIT"), REGISTRY, &["lib"]),
            package("tester", Some("MIT"), REGISTRY, &["lib"]),
        ],
        "resolve": { "nodes": [
            { "id": "app 1.0.0", "deps": [dep("lib", None), dep("macro", None), dep("macro-built", None), dep("builder", Some("build")), dep("tester", Some("dev")), dep("sibling", None)] },
            { "id": "lib 1.0.0", "deps": [dep("deep", None)] },
            { "id": "sibling 1.0.0", "deps": [dep("sibdep", None)] },
            { "id": "deep 1.0.0", "deps": [] },
        ]},
    }))
    .unwrap()
}

fn names(packages: &[&Package]) -> Vec<String> {
    packages.iter().map(|p| p.name.clone()).collect()
}

#[test]
fn a_binary_ships_its_normal_dependencies_followed_through_and_no_macros_build_or_dev_crates() {
    let metadata = metadata();
    assert_eq!(
        names(&shipped(&metadata, &["app"]).unwrap()),
        ["deep", "lib", "sibdep"]
    );
    assert_eq!(
        names(&shipped(&metadata, &["sibling"]).unwrap()),
        ["sibdep"]
    );
}

#[test]
fn an_unknown_package_or_metadata_without_a_graph_is_refused() {
    let metadata = metadata();
    assert_eq!(
        shipped(&metadata, &["lib"]).unwrap_err(),
        Error::UnknownRoot("lib".into())
    );
    assert_eq!(
        shipped(&metadata, &["nope"]).unwrap_err().to_string(),
        "no workspace package is named nope"
    );
    let flat = Metadata {
        packages: vec![],
        resolve: None,
    };
    assert!(
        shipped(&flat, &["app"])
            .unwrap_err()
            .to_string()
            .contains("without --no-deps")
    );
}

#[test]
fn licence_files_are_found_by_name_in_any_case() {
    for name in [
        "LICENSE",
        "LICENSE-MIT",
        "license-apache",
        "LICENCE.txt",
        "COPYING",
        "NOTICE",
        "UNLICENSE",
        "LICENSE.md",
    ] {
        assert!(is_licence_file(name), "{name}");
    }
    for name in [
        "license.rs",
        "README.md",
        "Cargo.toml",
        "licenses.html",
        "src",
    ] {
        assert!(!is_licence_file(name), "{name}");
    }
}

#[test]
fn the_ids_of_a_licence_expression_leave_out_operators_and_exceptions() {
    assert_eq!(licence_ids("MIT OR Apache-2.0"), ["MIT", "Apache-2.0"]);
    assert_eq!(
        licence_ids("(MIT OR Apache-2.0) AND Unicode-3.0"),
        ["MIT", "Apache-2.0", "Unicode-3.0"]
    );
    assert_eq!(
        licence_ids("Apache-2.0 WITH LLVM-exception"),
        ["Apache-2.0"]
    );
    assert_eq!(licence_ids("MIT/Apache-2.0"), ["MIT", "Apache-2.0"]);
}

fn files(dir: &Path) -> Vec<(String, String)> {
    let mit = "Copyright (c) Lib Author\n\nPermission is hereby granted, free of charge.\n";
    match dir.to_str().unwrap() {
        "/registry/lib" => vec![
            ("LICENSE-MIT".into(), mit.into()),
            ("LICENSE-APACHE".into(), "Apache License\n".into()),
            ("src".into(), "x".into()),
        ],
        "/registry/sibdep" => vec![(
            "LICENSE".into(),
            "Copyright (c) Lib Author\r\n\r\nPermission is hereby granted,   free of charge.\r\n"
                .into(),
        )],
        other if other.ends_with("/other") => vec![("COPYING".into(), "Apache License\n".into())],
        _ => vec![],
    }
}

#[test]
fn each_crate_names_its_texts_and_every_distinct_text_appears_once() {
    let metadata = metadata();
    let packages = shipped(&metadata, &["app"]).unwrap();
    let text = render("Example: third-party notices", &packages, &files).unwrap();
    assert!(text.starts_with(
        "Example: third-party notices\n\nThis program is built from the 3 third-party crates below"
    ));
    assert!(text.contains("lib 1.0.0: MIT OR Apache-2.0, https://example.com/lib; [2] [3]\n"));
    // sibdep's file differs from lib's MIT file only in line endings and spaces, so it is the same text.
    assert!(text.contains("sibdep 1.0.0: BSD-3-Clause, https://example.com/sibdep; [3]\n"));
    assert!(text.contains("deep 1.0.0: ISC, https://example.com/deep; [1]\n"));
    assert_eq!(text.matches("Permission is hereby granted").count(), 1);
    assert!(text.contains("[2] lib 1.0.0, LICENSE-APACHE\n"));
    assert!(text.contains("[1] deep 1.0.0, ISC, standard text\n"));
    assert!(text.contains("Copyright (c) deep Author <deep@example.com>\n\nPermission to use, copy, modify, and/or distribute"));
}

#[test]
fn a_crate_with_neither_a_licence_file_nor_a_known_licence_is_refused() {
    let mut metadata = metadata();
    metadata
        .packages
        .iter_mut()
        .find(|p| p.name == "deep")
        .unwrap()
        .license = Some("LicenseRef-Custom".into());
    let packages = shipped(&metadata, &["app"]).unwrap();
    let error = render("t", &packages, &files).unwrap_err();
    assert_eq!(
        error.to_string(),
        "deep 1.0.0 publishes no licence file, and there is no standard text for LicenseRef-Custom"
    );
}

#[test]
fn a_licence_file_named_in_the_manifest_is_read_from_where_it_says() {
    let mut metadata = metadata();
    let deep = metadata
        .packages
        .iter_mut()
        .find(|p| p.name == "deep")
        .unwrap();
    deep.license_file = Some("../other/COPYING".into());
    let found = licence_files(deep, &files);
    assert_eq!(
        found,
        [("COPYING".to_owned(), "Apache License\n".to_owned())]
    );
}

#[test]
fn every_licence_kaesos_crates_use_without_a_file_has_its_standard_text() {
    for (id, opening) in [
        ("MIT", "Permission is hereby granted, free of charge"),
        ("Apache-2.0", "Apache License"),
        (
            "BSD-3-Clause",
            "Redistribution and use in source and binary forms",
        ),
        ("ISC", "Permission to use, copy, modify, and/or distribute"),
        ("MPL-2.0", "Mozilla Public License Version 2.0"),
        (
            "BSL-1.0",
            "Boost Software License - Version 1.0 - August 17th, 2003",
        ),
    ] {
        let mut metadata = metadata();
        metadata
            .packages
            .iter_mut()
            .find(|p| p.name == "deep")
            .unwrap()
            .license = Some(id.into());
        let packages = shipped(&metadata, &["app"]).unwrap();
        let text = render("t", &packages, &files).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            text.contains(&format!("deep 1.0.0, {id}, standard text\n")),
            "{id}"
        );
        assert!(
            text.contains("Copyright (c) deep Author <deep@example.com>\n\n"),
            "{id}"
        );
        assert!(text.contains(opening), "{id}");
    }
}

fn read_dir(dir: &Path) -> Vec<(String, String)> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            Some((
                e.file_name().into_string().ok()?,
                std::fs::read_to_string(e.path()).ok()?,
            ))
        })
        .collect()
}

// The real workspace: every binary Kaeso releases gets its notices, so a new dependency whose licence has no text
// fails here, not in a release build.
#[test]
fn every_released_binary_of_the_workspace_gets_its_notices() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::process::Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Metadata = serde_json::from_slice(&output.stdout).unwrap();
    for binary in ["kaeso-instance", "kaeso-updater", "kaeso-cli"] {
        let packages = shipped(&metadata, &[binary]).unwrap();
        assert!(
            packages.len() > 50,
            "{binary} lists only {} crates",
            packages.len()
        );
        assert!(
            packages.iter().all(|p| p.source.is_some()),
            "{binary} lists a workspace crate"
        );
        let text = render(binary, &packages, &read_dir).unwrap_or_else(|e| panic!("{binary}: {e}"));
        assert!(text.contains("\nserde "), "{binary} doesn't list serde");
    }
}
