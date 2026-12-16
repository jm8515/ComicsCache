//! The project's licence is named in several places: the LICENSE file, Cargo.toml, the F-Droid recipe, the store description
//! and the Linux packages (AppStream metainfo, snap). This keeps them in step, so a release never ships saying two different things.

use std::path::Path;

fn read(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("can't read {}: {e}", path.display()))
}

#[test]
fn licence_file_is_apache_2() {
    let text = read("LICENSE");
    assert!(
        text.contains("Apache License"),
        "LICENSE isn't the Apache License"
    );
    assert!(
        text.contains("Version 2.0, January 2004"),
        "LICENSE isn't version 2.0"
    );
    assert!(!text.contains("MIT License"), "LICENSE still has MIT text");
}

#[test]
fn notice_file_is_there() {
    let text = read("NOTICE");
    assert!(
        text.starts_with("ComicsCache\n"),
        "NOTICE should start with the product name"
    );
    assert!(text.contains("Apache License, Version 2.0"));
}

#[test]
fn every_place_names_the_same_licence() {
    assert_eq!(
        env!("CARGO_PKG_LICENSE"),
        "Apache-2.0",
        "Cargo.toml licence"
    );
    assert!(
        read("docs/fdroid/app.comicscache.android.yml")
            .lines()
            .any(|l| l == "License: Apache-2.0"),
        "F-Droid recipe licence"
    );
    assert!(
        read("fastlane/metadata/android/en-US/full_description.txt").contains("(Apache 2.0)"),
        "store description licence"
    );
    assert!(
        read("packaging/linux/app.comicscache.ComicsCache.metainfo.xml")
            .contains("<project_license>Apache-2.0 AND LicenseRef-proprietary="),
        "AppStream metainfo licence"
    );
    assert!(
        read("snap/snapcraft.yaml")
            .lines()
            .any(|l| l == "license: Apache-2.0 AND Proprietary"),
        "snap licence"
    );
}
