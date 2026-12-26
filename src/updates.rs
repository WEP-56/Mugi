use anyhow::{Context, Result, ensure};
use gpui::{App, Global};
use semver::Version;
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};

pub const REPO: &str = "https://github.com/WEP-56/Mugi";
pub const RELEASES: &str = "https://github.com/WEP-56/Mugi/releases/latest";
const API: &str = "https://api.github.com/repos/WEP-56/Mugi/releases/latest";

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
    struct Release {
        tag_name: String,
        prerelease: bool,
        draft: bool,
    }
    let release: Release = serde_json::from_slice(body)?;
    let tag = release.tag_name.trim();
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag))?;
    ensure!(
        !release.draft && !release.prerelease && version.pre.is_empty(),
        "expected a stable release"
    );
    Ok(if version.cmp_precedence(&Version::parse(local)?).is_gt() {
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
            API,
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
    #[test]
    fn compare_stable_tags_by_semantic_version() {
        let release = br#"{"tag_name":"v0.10.0","draft":false,"prerelease":false}"#;
        for local in ["0.9.9", "0.10.0-rc.1"] {
            assert_eq!(
                compare(local, release).unwrap(),
                State::Available(Version::new(0, 10, 0))
            );
        }
        for local in ["0.10.0", "0.11.0", "1.0.0"] {
            assert_eq!(compare(local, release).unwrap(), State::Current);
        }
        assert_eq!(
            compare(
                "1.0.0",
                br#"{"tag_name":"1.0.1","draft":false,"prerelease":false}"#
            )
            .unwrap(),
            State::Available(Version::new(1, 0, 1))
        );
    }
    #[test]
    fn invalid_responses_never_report_up_to_date() {
        for body in [
            r#"{"message":"rate limited"}"#,
            r#"{"tag_name":"v1.0.0-rc.1","draft":false,"prerelease":true}"#,
            r#"{"tag_name":"v1.0.0","draft":true,"prerelease":false}"#,
            r#"{"tag_name":"main","draft":false,"prerelease":false}"#,
        ] {
            assert!(compare("0.1.0", body.as_bytes()).is_err());
        }
    }
}
