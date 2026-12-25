use super::metadata::{parse_manifest, parse_release_permalink};
use super::source::ReleaseSource;
use super::*;

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn parses_stable_manifest_and_digest() {
    let body = format!(
        r#"{{
            "schema_version":1,
            "version":"1.2.3",
            "tag_name":"v1.2.3",
            "notes":"changes",
            "published_at":"2026-08-06T00:00:00Z",
            "assets":[{{
                "name":"Ramag-1.2.3-macos-arm64.dmg",
                "size":123,
                "sha256":"{HASH}"
            }}]
        }}"#
    );
    let release =
        parse_manifest(body.as_bytes(), ReleaseSource::Legacy).expect("manifest should parse");
    assert_eq!(release.version, "1.2.3");
    assert_eq!(release.notes, "changes");
    assert_eq!(release.assets[0].sha256.as_deref(), Some(HASH));
    assert_eq!(
        release.assets[0].download_url,
        "https://github.com/bruceblink/ramag-platform/releases/download/v1.2.3/Ramag-1.2.3-macos-arm64.dmg"
    );
}

#[test]
fn optional_delta_is_validated_without_breaking_full_installer() {
    let body = format!(
        r#"{{"schema_version":1,"version":"1.2.3","tag_name":"v1.2.3",
        "assets":[{{"name":"Ramag-1.2.3-linux-amd64.deb","size":1000,"sha256":"{HASH}",
        "delta":{{"from_version":"1.2.2","base_name":"Ramag-1.2.2-linux-amd64.deb",
        "base_size":900,"base_sha256":"{HASH}","patch_name":"Ramag-1.2.3-linux-amd64.deb.from-1.2.2.bsdiff",
        "patch_size":100,"patch_sha256":"{HASH}"}}}}]}}"#
    );
    let release = parse_manifest(body.as_bytes(), ReleaseSource::Legacy).expect("valid manifest");
    let delta = release.assets[0].delta.as_ref().expect("valid delta");
    assert_eq!(delta.from_version, "1.2.2");
    let invalid = body.replace("\"patch_size\":100", "\"patch_size\":1000");
    let release = parse_manifest(invalid.as_bytes(), ReleaseSource::Legacy)
        .expect("full installer remains usable");
    assert!(release.assets[0].delta.is_none());
    let invalid_base = body.replace("Ramag-1.2.2-linux-amd64.deb\"", "other.deb\"");
    assert!(
        parse_manifest(invalid_base.as_bytes(), ReleaseSource::Legacy)
            .expect("full installer")
            .assets[0]
            .delta
            .is_none()
    );
    let invalid_type = body.replace("\"from_version\":\"1.2.2\"", "\"from_version\":42");
    assert!(
        parse_manifest(invalid_type.as_bytes(), ReleaseSource::Legacy)
            .expect("full installer")
            .assets[0]
            .delta
            .is_none()
    );
}

#[test]
fn rejects_prerelease_manifest() {
    let body = br#"{
        "schema_version":1,
        "version":"1.2.3-beta.1",
        "tag_name":"v1.2.3-beta.1",
        "assets":[]
    }"#;
    assert!(parse_manifest(body, ReleaseSource::Legacy).is_err());
}

#[test]
fn latest_release_permalink_accepts_only_canonical_stable_tag() {
    let release = parse_release_permalink(
        &Url::parse("https://github.com/bruceblink/ramag-platform/releases/tag/v1.2.3")
            .expect("valid URL"),
    )
    .expect("stable release permalink");
    assert_eq!(release.version, "1.2.3");
    assert!(release.assets.is_empty());

    let prerelease =
        Url::parse("https://github.com/bruceblink/ramag-platform/releases/tag/v1.2.3-beta.1")
            .expect("valid URL");
    assert!(parse_release_permalink(&prerelease).is_err());
    let foreign = Url::parse("https://example.com/bruceblink/ramag-platform/releases/tag/v1.2.3")
        .expect("valid URL");
    assert!(parse_release_permalink(&foreign).is_err());
}

#[test]
fn selects_exact_checksum_entry() {
    let body = format!(
        "{HASH}  first.dmg\nffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff  second.dmg\n"
    );
    assert_eq!(
        parse_checksum(body.as_bytes(), "first.dmg").expect("hash"),
        HASH
    );
    assert!(parse_checksum(body.as_bytes(), "missing.dmg").is_err());
}

#[test]
fn download_url_must_match_repository_tag_and_asset() {
    assert!(
        validate_download_url(
            "https://github.com/bruceblink/ramag-platform/releases/download/v1.0.0/Ramag-1.0.0.dmg",
            "v1.0.0",
            "Ramag-1.0.0.dmg"
        )
        .is_ok()
    );
    assert!(
        validate_download_url(
            "https://example.com/Ramag-1.0.0.dmg",
            "v1.0.0",
            "Ramag-1.0.0.dmg"
        )
        .is_err()
    );
}

#[test]
fn asset_name_rejects_empty_paths_and_separators() {
    assert!(is_safe_asset_name("Ramag-1.2.3.dmg"));
    assert!(!is_safe_asset_name(""));
    assert!(!is_safe_asset_name("../Ramag.dmg"));
    assert!(!is_safe_asset_name("folder/Ramag.dmg"));
}

#[test]
fn cached_file_requires_exact_size_and_sha256() {
    use sha2::{Digest, Sha256};

    let directory = std::env::temp_dir().join(format!(
        "ramag-update-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&directory).expect("create temp directory");
    let file = directory.join("update.bin");
    std::fs::write(&file, b"ramag-update").expect("write fixture");
    let expected = hex::encode(Sha256::digest(b"ramag-update"));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("create test runtime");

    assert!(
        runtime
            .block_on(verify_file(&file, 12, &expected))
            .expect("verify cached file")
    );
    assert!(
        !runtime
            .block_on(verify_file(&file, 11, &expected))
            .expect("reject wrong size")
    );
    assert!(
        !runtime
            .block_on(verify_file(&file, 12, HASH))
            .expect("reject wrong hash")
    );
    std::fs::remove_dir_all(directory).expect("remove temp directory");
}

#[cfg(unix)]
#[test]
fn cache_preparation_rejects_symlinked_updates_directory() {
    use std::os::unix::fs::symlink;

    let root = std::env::temp_dir().join(format!(
        "ramag-update-link-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos()
    ));
    let target = root.join("target");
    std::fs::create_dir_all(&target).expect("create target directory");
    symlink(&target, root.join("updates")).expect("create updates symlink");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("create test runtime");

    assert!(
        runtime
            .block_on(prepare_cache_dir(&root.join("updates").join("1.2.3")))
            .is_err()
    );
    std::fs::remove_dir_all(root).expect("remove test directory");
}

#[test]
fn operlith_manifest_keeps_legacy_package_names_and_hashes() {
    let body = format!(
        r#"{{"schema_version":1,"version":"1.2.3","tag_name":"v1.2.3","assets":[{{"name":"Ramag-1.2.3-macos-arm64.dmg","size":123,"sha256":"{HASH}"}}]}}"#
    );
    let release = parse_manifest(body.as_bytes(), ReleaseSource::Operlith).expect("manifest");
    assert_eq!(
        release.release_url,
        "https://github.com/bruceblink/operlith/releases/tag/v1.2.3"
    );
    assert_eq!(
        release.assets[0].download_url,
        "https://github.com/bruceblink/operlith/releases/download/v1.2.3/Ramag-1.2.3-macos-arm64.dmg"
    );
    validate_release_and_asset(&release, &release.assets[0]).expect("bound asset");
    let mut asset = release.assets[0].clone();
    asset.download_url = asset.download_url.replace("/operlith/", "/ramag-platform/");
    assert!(validate_release_and_asset(&release, &asset).is_err());
    let mut asset = release.assets[0].clone();
    asset.sha256 = Some("x".repeat(64));
    assert!(validate_release_and_asset(&release, &asset).is_err());
}

#[test]
fn exact_sources_and_redirect_routes_are_closed() {
    use super::source::{redirect_allowed, stable_tag};
    let url = |path: &str| Url::parse(path).expect("valid URL");
    for repo in ["ramag-platform", "operlith"] {
        let page = format!("https://github.com/bruceblink/{repo}/releases/tag/v1.2.3");
        assert!(parse_release_permalink(&url(&page)).is_ok(), "{page}");
        let asset = format!("https://github.com/bruceblink/{repo}/releases/download/v1.2.3/a.dmg");
        assert!(validate_download_url(&asset, "v1.2.3", "a.dmg").is_ok());
        for suffix in ["?q=1", "#fragment", "/extra"] {
            assert!(parse_release_permalink(&url(&format!("{page}{suffix}"))).is_err());
            assert!(validate_download_url(&format!("{asset}{suffix}"), "v1.2.3", "a.dmg").is_err());
        }
        for bad in [
            page.replace("github.com", "github.com.evil.example"),
            page.replace("https:", "http:"),
            page.replace("github.com", "user@github.com"),
            page.replace("github.com", "github.com:444"),
            page.replace("bruceblink", "other-owner"),
            page.replace(&format!("/{repo}/"), &format!("/{repo}-similar/")),
            page.replace("/tag/", "/tag//"),
            page.replace("v1.2.3", "v1.2.3-beta.1"),
        ] {
            assert!(parse_release_permalink(&url(&bad)).is_err(), "{bad}");
        }
        for bad in [
            asset.replace("github.com", "githubusercontent.com"),
            asset.replace("github.com", "user@github.com"),
            asset.replace("github.com", "github.com:444"),
            asset.replace("bruceblink", "other-owner"),
            asset.replace(&format!("/{repo}/"), &format!("/{repo}-similar/")),
            asset.replace("v1.2.3", "v1.2.4"),
            asset.replace("a.dmg", "b.dmg"),
            asset.replace("a.dmg", "%61.dmg"),
            asset.replace("a.dmg", "other/../a.dmg"),
            asset.replace("github.com", "github.com:443"),
        ] {
            assert!(
                validate_download_url(&bad, "v1.2.3", "a.dmg").is_err(),
                "{bad}"
            );
        }
    }
    assert!(!stable_tag("v1.2.3-beta.1"));
    let old_latest = url("https://github.com/bruceblink/ramag-platform/releases/latest");
    let new_latest = url("https://github.com/bruceblink/operlith/releases/latest");
    let new_tag = url("https://github.com/bruceblink/operlith/releases/tag/v1.2.3");
    assert!(redirect_allowed(&old_latest, &new_latest));
    assert!(redirect_allowed(&new_latest, &new_tag));
    assert!(!redirect_allowed(
        &old_latest,
        &url("https://github.com/other/operlith/releases/latest")
    ));
    let old_asset =
        url("https://github.com/bruceblink/ramag-platform/releases/download/v1.2.3/a.dmg");
    let new_asset = url("https://github.com/bruceblink/operlith/releases/download/v1.2.3/a.dmg");
    assert!(redirect_allowed(&old_asset, &new_asset));
    for destination in [
        "https://github.com/bruceblink/operlith/releases/download/v1.2.3/b.dmg",
        "https://github.com/bruceblink/operlith/releases/download/v1.2.4/a.dmg",
        "https://github.com/bruceblink/operlith-extra/releases/download/v1.2.3/a.dmg",
        "https://github.com/bruceblink/operlith/releases/download/v1.2.3/a.dmg?x=1",
        "https://release-assets.githubusercontent.com/github-production-release-asset/1234/abcd?sig=test",
        "https://evil.githubusercontent.com/github-production-release-asset/1358779651/abcd?sig=test",
        "https://release-assets.githubusercontent.com/github-production-release-asset/13587796510/abcd",
        "https://release-assets.githubusercontent.com/github-production-release-asset/1358779651/abcd#fragment",
    ] {
        assert!(
            !redirect_allowed(&old_asset, &url(destination)),
            "{destination}"
        );
    }
    let cdn = url(
        "https://release-assets.githubusercontent.com/github-production-release-asset/1358779651/abcd-1234?sig=test",
    );
    assert!(redirect_allowed(&new_asset, &cdn));
    assert!(!redirect_allowed(&old_latest, &cdn));
    assert!(!redirect_allowed(&cdn, &new_asset));
}
