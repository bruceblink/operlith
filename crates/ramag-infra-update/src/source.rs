//! Exact release sources during the repository rename. No product ID changes.

use reqwest::Url;
use semver::Version;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReleaseSource {
    Legacy,
    Operlith,
}

impl ReleaseSource {
    pub(super) fn from_url(url: &Url) -> Option<(Self, &str)> {
        if !trusted_https(url) || url.host_str() != Some("github.com") || url.query().is_some() {
            return None;
        }
        [
            (Self::Legacy, "/bruceblink/ramag-platform/releases/"),
            (Self::Operlith, "/bruceblink/operlith/releases/"),
        ]
        .into_iter()
        .find_map(|(source, prefix)| url.path().strip_prefix(prefix).map(|path| (source, path)))
    }

    pub(super) fn release_url(self, path: &str) -> String {
        let repo = match self {
            Self::Legacy => "ramag-platform",
            Self::Operlith => "operlith",
        };
        format!("https://github.com/bruceblink/{repo}/releases/{path}")
    }
}

fn trusted_https(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}

pub(super) fn stable_tag(tag: &str) -> bool {
    tag.strip_prefix('v')
        .and_then(|raw| Version::parse(raw).ok().map(|version| (raw, version)))
        .is_some_and(|(raw, version)| version.pre.is_empty() && version.to_string() == raw)
}

fn tagged_asset(path: &str) -> bool {
    path.strip_prefix("download/")
        .and_then(|value| value.split_once('/'))
        .is_some_and(|(tag, asset)| stable_tag(tag) && super::is_safe_asset_name(asset))
}

// GitHub's immutable repository ID (verified 1358779651) survives a rename.
// Signed CDN queries are necessary; the GitHub source paths never accept queries.
pub(super) fn release_cdn(url: &Url) -> bool {
    trusted_https(url)
        && url.host_str() == Some("release-assets.githubusercontent.com")
        && url
            .path()
            .strip_prefix("/github-production-release-asset/1358779651/")
            .is_some_and(|asset_id| {
                !asset_id.is_empty()
                    && asset_id
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
            })
}

pub(super) fn redirect_allowed(previous: &Url, next: &Url) -> bool {
    let Some((_, old_path)) = ReleaseSource::from_url(previous) else {
        return false;
    };
    if let Some((_, new_path)) = ReleaseSource::from_url(next) {
        if old_path == "latest" {
            return new_path == "latest" || new_path.strip_prefix("tag/").is_some_and(stable_tag);
        }
        // Only aliases of the same exact tag or asset may be followed.
        return old_path == new_path
            && (tagged_asset(old_path) || old_path.strip_prefix("tag/").is_some_and(stable_tag));
    }
    tagged_asset(old_path) && release_cdn(next)
}
