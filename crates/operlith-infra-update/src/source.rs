//! 校验更新来源，只接受 Operlith 的稳定版本和发行资产。

use reqwest::Url;
use semver::Version;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ReleaseSource;

impl ReleaseSource {
    pub(super) fn from_url(url: &Url) -> Option<(Self, &str)> {
        if !trusted_https(url) || url.host_str() != Some("github.com") || url.query().is_some() {
            return None;
        }
        url.path()
            .strip_prefix("/bruceblink/operlith/releases/")
            .map(|path| (Self, path))
    }

    pub(super) fn release_url(self, path: &str) -> String {
        format!("https://github.com/bruceblink/operlith/releases/{path}")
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

// GitHub 的发行 CDN 使用仓库数字 ID。签名参数仅允许出现在 CDN 地址。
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
        return old_path == new_path
            && (tagged_asset(old_path) || old_path.strip_prefix("tag/").is_some_and(stable_tag));
    }
    tagged_asset(old_path) && release_cdn(next)
}
