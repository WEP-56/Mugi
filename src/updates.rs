use anyhow::{Context, Result, ensure};
use gpui::{App, Global};
use semver::Version;
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};

pub const REPO: &str = "https://github.com/WEP-56/Mugi";
/// Never point Windows at GitHub's `releases/latest`: once Android publishes
/// stable non-prerelease `android-v*` releases, `releases/latest` can be an
/// Android release. Query Windows tags explicitly and verify their assets.
pub const RELEASES: &str = "https://github.com/WEP-56/Mugi/releases?q=windows&expanded=true";
const LIST_API: &str = "https://api.github.com/repos/WEP-56/Mugi/releases?per_page=30";

// A prerelease build in the release workflow has a suffix only in the Git tag.
pub fn current() -> &'static str {
    let package = env!("CARGO_PKG_VERSION");
    option_env!("GITHUB_REF_NAME")
        .and_then(|tag| tag.strip_prefix('v'))
        .filter(|v| v.split('-').next() == Some(package) && Version::parse(v).is_ok())
        .unwrap_or(package)
}

#[derive(Default, Debug, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Version),
    Failed,
}
impl Global for State {}

pub fn available(cx: &App) -> bool {
    matches!(cx.global::<State>(), State::Available(_))
}

fn compare(local: &str, body: &[u8]) -> Result<State> {
    #[derive(serde::Deserialize)]
    struct Asset {
        name: String,
    }
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
        prerelease: bool,
        draft: bool,
        assets: Vec<Asset>,
    }
    let releases: Vec<Release> = serde_json::from_slice(body)?;
    let mut best: Option<Version> = None;
    for release in releases {
        let tag = release.tag_name.trim();
        // Only classic `vX.Y.Z` Windows tags; `android-v*` never matches.
        let Some(raw) = tag.strip_prefix('v') else { continue };
        let Ok(version) = Version::parse(raw) else { continue };
        if release.draft || release.prerelease || !version.pre.is_empty() {
            continue;
        }
        // Require the Windows installer asset so stray tags are never offered.
        let installer = format!("Mugi-{tag}-windows-x64-Setup.exe");
        if !release.assets.iter().any(|asset| asset.name == installer) {
            continue;
        }
        if best.as_ref().is_none_or(|b| version.cmp_precedence(b).is_gt()) {
            best = Some(version);
        }
    }
    let version = best.context("no stable Windows release found")?;
    let local_version = Version::parse(local)?;
    Ok(if version.cmp_precedence(&local_version).is_gt() {
        State::Available(version)
    } else {
        State::Current
    })
}

fn latest() -> Result<State> {
    // Use the same system client as the extension manager. Read only release
    // metadata, never follow a URL supplied by the response.
    let curl = PathBuf::from(std::env::var_os("SystemRoot").context("missing Windows directory")?)
        .join("System32/curl.exe");
    let output = Command::new(curl)
        .creation_flags(0x08000000)
        .args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--connect-timeout",
            "5",
            "--max-time",
            "12",
            "--max-filesize",
            "1048576",
            "--user-agent",
            "Mugi-Update-Check",
            LIST_API,
        ])
        .output()?;
    ensure!(
        output.status.success(),
        "GitHub release request failed ({})",
        output.status
    );
    compare(current(), &output.stdout)
}

pub fn check(cx: &mut App) {
    if matches!(cx.global::<State>(), State::Checking) {
        return;
    }
    cx.set_global(State::Checking);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        let state = cx
            .background_executor()
            .spawn(async { latest() })
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(%e, "update check");
                State::Failed
            });
        cx.update(|app| {
            app.set_global(state);
            app.refresh_windows();
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release_json(tag: &str, prerelease: bool, draft: bool, asset: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","prerelease":{prerelease},"draft":{draft},"assets":[{{"name":"{asset}"}}]}}"#
        )
    }

    #[test]
    fn compare_stable_tags_by_semantic_version() {
        let release =
            format!("[{}]", release_json("v0.10.0", false, false, "Mugi-v0.10.0-windows-x64-Setup.exe"));
        for local in ["0.9.9", "0.10.0-rc.1"] {
            assert_eq!(
                compare(local, release.as_bytes()).unwrap(),
                State::Available(Version::new(0, 10, 0))
            );
        }
        for local in ["0.10.0", "0.11.0", "1.0.0"] {
            assert_eq!(compare(local, release.as_bytes()).unwrap(), State::Current);
        }
        let other = format!(
            "[{}]",
            release_json("v1.0.1", false, false, "Mugi-v1.0.1-windows-x64-Setup.exe")
        );
        assert_eq!(
            compare("1.0.0", other.as_bytes()).unwrap(),
            State::Available(Version::new(1, 0, 1))
        );
    }

    #[test]
    fn android_releases_are_never_matched_by_windows() {
        let body = format!(
            "[{},{},{}]",
            release_json("android-v9.0.0", false, false, "Mugi-v9.0.0-android-universal.apk"),
            release_json("v0.9.0", false, false, "Mugi-v0.9.0-windows-x64-Setup.exe"),
            release_json("v0.8.0", false, false, "Mugi-v0.8.0-android-universal.apk"),
        );
        assert_eq!(
            compare("0.8.0", body.as_bytes()).unwrap(),
            State::Available(Version::new(0, 9, 0))
        );
        assert!(compare("0.1.0", format!("[{}]", release_json("android-v9.0.0", false, false, "Mugi-v9.0.0-android-universal.apk")).as_bytes()).is_err());
        assert!(compare("0.1.0", format!("[{}]", release_json("v0.7.0", false, false, "Mugi-v0.7.0-android-universal.apk")).as_bytes()).is_err());
    }

    #[test]
    fn invalid_responses_never_report_up_to_date() {
        for body in [
            r#"{"message":"rate limited"}"#,
            &format!("[{}]", release_json("v1.0.0-rc.1", true, false, "Mugi-v1.0.0-rc.1-windows-x64-Setup.exe")),
            &format!("[{}]", release_json("v1.0.0", false, true, "Mugi-v1.0.0-windows-x64-Setup.exe")),
            &format!("[{}]", release_json("main", false, false, "x")),
        ] {
            assert!(compare("0.1.0", body.as_bytes()).is_err());
        }
    }
}
