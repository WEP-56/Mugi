//! Optional page-world runner for simple, explicitly approved scripts. Never
//! grants an extension API or tries to emulate the userScripts permission.
use super::{CATALOG, Manager, read, save};
use crate::i18n::tr;
use crate::webview::WebViewHost;
use anyhow::{Context, Result, ensure};
use ring::digest::{SHA256, digest};
use serde_json::Value;
use url::{Position, Url};

#[derive(Clone, PartialEq)]
pub struct Script {
    pub name: String,
    pub patterns: Vec<String>,
    pub fingerprint: String,
    source: String,
    position: u64,
}

impl Script {
    fn parse(snapshot: &Value, id: &str, meta: &Value) -> Option<Self> {
        let source = snapshot[format!("!extdb.@source#{id}")]["value"].as_str()?;
        let rules = &snapshot[format!("!extdb.@re#{id}")]["value"];
        let options = &meta["options"];
        let patterns: Vec<String> = serde_json::from_value(rules["match"].clone()).ok()?;
        let header = meta["header"].as_str()?;
        let directives = header
            .lines()
            .filter_map(|line| line.trim().strip_prefix("//")?.trim().strip_prefix('@'))
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .collect::<Vec<_>>();
        if !directives.iter().any(|d| d == &["grant", "none"])
            || directives.iter().any(|d| {
                matches!(
                    d.first(),
                    Some(
                        &"exclude-match"
                            | &"exclude"
                            | &"include"
                            | &"require"
                            | &"resource"
                            | &"sandbox"
                            | &"run-in"
                    )
                )
            })
            || meta["enabled"] != true
            || meta["grant"] != serde_json::json!(["none"])
            || ["requires", "resources", "blockers", "excludes", "includes"]
                .iter()
                .any(|k| !meta[k].as_array().is_some_and(Vec::is_empty))
            || !rules["inc"].as_array()?.is_empty()
            || !rules["exc"].as_array()?.is_empty()
            || patterns.is_empty()
            || rules["match"] != meta["matches"]
            || options["override"]["orig_matches"] != meta["matches"]
            || options["override"]["orig_run_at"] != "document-idle"
            || !options["override"]["orig_run_in"].as_array()?.is_empty()
            || !options["run_in"].is_null()
            || !options["sandbox"].is_null()
            || !matches!(options["run_at"].as_str(), None | Some("document-idle"))
            || !source.starts_with(header)
        {
            return None;
        }
        let fingerprint = digest(&SHA256, &serde_json::to_vec(&(id, &patterns, source)).ok()?)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Some(Self {
            name: meta["name"].as_str()?.to_owned(),
            patterns,
            fingerprint,
            source: source.to_owned(),
            position: meta["position"].as_u64()?,
        })
    }
}

pub(super) fn available(snapshot: &Value) -> Vec<Script> {
    let config = &snapshot["!extdb.#config"]["value"];
    if config["enabled"] == false
        || config.as_object().is_some_and(|c| {
            c.keys()
                .any(|k| k.to_ascii_lowercase().contains("blacklist"))
        })
    {
        return vec![];
    }
    let mut scripts: Vec<_> = snapshot
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, entry)| {
            Script::parse(
                snapshot,
                key.strip_prefix("!extdb.@meta#")?,
                &entry["value"],
            )
        })
        .collect();
    scripts.sort_by_key(|s| s.position);
    scripts
}

fn matches(pattern: &str, url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let Some((scheme, rest)) = pattern.split_once("://") else {
        return false;
    };
    let Some((domain, path)) = rest.split_once('/') else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    if scheme != "*" && scheme != url.scheme() {
        return false;
    }
    if domain != "*"
        && domain != host
        && !domain.strip_prefix("*.").is_some_and(|suffix| {
            host == suffix || host.strip_suffix(suffix).is_some_and(|s| s.ends_with('.'))
        })
    {
        return false;
    }
    let actual = &url[Position::BeforePath..Position::AfterQuery];
    let Some(actual) = actual.strip_prefix('/') else {
        return false;
    };
    let Some((prefix, rest)) = path.split_once('*') else {
        return actual == path;
    };
    let Some(mut tail) = actual.strip_prefix(prefix) else {
        return false;
    };
    let mut parts = rest.split('*');
    let suffix = parts.next_back().unwrap_or_default();
    for part in parts {
        let Some((_, after)) = tail.split_once(part) else {
            return false;
        };
        tail = after;
    }
    tail.ends_with(suffix)
}

impl Manager {
    pub fn approve_script(&mut self, fingerprint: &str, allow: bool) -> Result<()> {
        ensure!(
            self.busy.is_none()
                && self
                    .scripts
                    .iter()
                    .flatten()
                    .any(|s| s.fingerprint == fingerprint),
            tr("脚本已改变，请重试")
        );
        let mut state = read()?;
        let item = state
            .iter_mut()
            .find(|s| s.key == CATALOG[2].id && s.enabled)
            .context(tr("油猴未启用"))?;
        item.approved_scripts.retain(|key| key != fingerprint);
        if allow {
            item.approved_scripts.push(fingerprint.to_owned());
        }
        save(&state)?;
        self.state = state;
        Ok(())
    }
    pub fn run_scripts(&self, host: &WebViewHost, address: &str) {
        let Some(scripts) = &self.scripts else { return };
        let Some(item) = self
            .state
            .iter()
            .find(|s| s.key == CATALOG[2].id && s.enabled)
        else {
            return;
        };
        if item.approved_scripts.is_empty() || self.busy.is_some() {
            return;
        }
        let Ok(url) = Url::parse(address) else { return };
        for script in scripts {
            if !item.approved_scripts.contains(&script.fingerprint)
                || !script.patterns.iter().any(|p| matches(p, &url))
            {
                continue;
            }
            // Recheck location in the target document in case a navigation raced
            // NavigationCompleted. Use a normal script element so page CSP applies.
            let address = serde_json::json!(address);
            let code = serde_json::json!(format!("(function(){{\n{}\n}})();", script.source));
            let _ = host.execute_script(&format!(
                r#"(() => {{
                if (window !== top || location.href !== {address}) return;
                const element = document.createElement('script');
                element.textContent = {code};
                document.documentElement.appendChild(element);
                element.remove();
            }})()"#
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_grant_none_and_current_code_may_run() {
        let header = "// ==UserScript==\n// @grant none\n// @match https://example.org/*\n// ==/UserScript==";
        let patterns = ["https://example.org/*"];
        let mut snapshot = serde_json::json!({
            "!extdb.@meta#qa": {"value": {
                "name": "Test", "position": 1, "enabled": true, "grant":["none"],
                "matches": patterns, "header":header, "requires":[],"resources":[],
                "blockers":[],"excludes":[],"includes":[],
                "options":{"override":{"orig_matches":patterns,"orig_run_at":"document-idle","orig_run_in":[]}}
            }},
            "!extdb.@source#qa":{"value": header},
            "!extdb.@re#qa":{"value":{"match":patterns,"inc":[],"exc":[]}}
        });
        let key = available(&snapshot).pop().unwrap().fingerprint;
        snapshot["!extdb.@source#qa"]["value"] = format!("{header}\nconsole.log(1)").into();
        assert_ne!(available(&snapshot)[0].fingerprint, key);
        for (field, val) in [
            ("enabled", serde_json::json!(false)),
            ("grant", serde_json::json!(["GM_getValue"])),
            ("requires", serde_json::json!(["other.js"])),
        ] {
            let mut altered = snapshot.clone();
            altered["!extdb.@meta#qa"]["value"][field] = val;
            assert!(available(&altered).is_empty());
        }
        snapshot["!extdb.#config"] = serde_json::json!({"value":{"enabled":false}});
        assert!(available(&snapshot).is_empty());
    }

    #[test]
    fn restrict_matches_to_web_origins_and_path() {
        let url = Url::parse("https://sub.example.org:8080/hello/a?q=test#frag").unwrap();
        assert!(matches("*://*.example.org/hello/*?q=*", &url));
        assert!(matches("https://sub.example.org/hello/a?q=test", &url));
        assert!(!matches("http://*/*", &url));
        assert!(!matches("https://*.ample.org/*", &url));
        assert!(!matches("*://example.org/*", &url));
        assert!(!matches(
            "*://*/*",
            &Url::parse("chrome-extension://abc/options.html").unwrap()
        ));
        assert!(!matches(
            "*://*/*",
            &Url::parse("file:///d:/private").unwrap()
        ));
    }
}
