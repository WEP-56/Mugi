use crate::i18n::tr;
use crate::{
    CommandMode, MugiApp,
    workspace::{Engine, Preferences, Workspace},
};
use gpui::Context;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Search(Engine),
    Chat(&'static str, &'static str),
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Provider {
    pub key: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub target: Target,
}

use Target::{All, Chat, Search};
pub const PROVIDERS: &[Provider] = &[
    Provider {
        key: "g",
        name: "Google",
        icon: "icons/google.svg",
        target: Search(Engine::Google),
    },
    Provider {
        key: "b",
        name: "Bing",
        icon: "icons/microsoftbing.svg",
        target: Search(Engine::Bing),
    },
    Provider {
        key: "d",
        name: "DuckDuckGo",
        icon: "icons/duckduckgo.svg",
        target: Search(Engine::DuckDuckGo),
    },
    Provider {
        key: "bd",
        name: "百度",
        icon: "icons/baidu.svg",
        target: Search(Engine::Baidu),
    },
    Provider {
        key: "gpt",
        name: "ChatGPT",
        icon: "icons/openai.svg",
        target: Chat("https://chatgpt.com/", "prompt"),
    },
    Provider {
        key: "cl",
        name: "Claude",
        icon: "icons/claude.svg",
        target: Chat("https://claude.ai/new", "q"),
    },
    Provider {
        key: "grok",
        name: "Grok",
        icon: "icons/grok.svg",
        target: Chat("https://grok.com/", "q"),
    },
    Provider {
        key: "p",
        name: "Perplexity",
        icon: "icons/perplexity.svg",
        target: Chat("https://www.perplexity.ai/search", "q"),
    },
    Provider {
        key: "cop",
        name: "Microsoft Copilot",
        icon: "icons/copilot.svg",
        target: Chat("https://copilot.microsoft.com/", "q"),
    },
    Provider {
        key: "ai",
        name: "Google AI Mode",
        icon: "icons/google.svg",
        target: Chat("https://www.google.com/search?udm=50", "q"),
    },
    Provider {
        key: "ms",
        name: "秘塔 AI",
        icon: "icons/metaso.png",
        target: Chat("https://metaso.cn/", "q"),
    },
    Provider {
        key: "felo",
        name: "Felo AI",
        icon: "icons/felo.jpg",
        target: Chat("https://felo.ai/search", "q"),
    },
    Provider {
        key: "notion",
        name: "Notion AI",
        icon: "icons/notion.svg",
        target: Chat("https://www.notion.so/ai", "q"),
    },
    Provider {
        key: "all",
        name: "三屏提问",
        icon: "icons/ui/columns-2.svg",
        target: All,
    },
];
pub fn trio(p: &Preferences) -> Option<[Provider; 3]> {
    let [a, b, c] = p.ask_targets.as_slice() else {
        return None;
    };
    if a == b || b == c || a == c {
        return None;
    }
    let find = |key: &String| {
        PROVIDERS
            .iter()
            .copied()
            .find(|v| v.key == key && matches!(v.target, Chat(..)))
    };
    Some([find(a)?, find(b)?, find(c)?])
}

pub fn trio_names(p: &Preferences) -> String {
    trio(p)
        .map(|items| items.map(|item| tr(item.name)).join(" · "))
        .unwrap_or_default()
}

impl Provider {
    pub fn logo(self, color: gpui::Hsla) -> gpui::AnyElement {
        use gpui::{prelude::*, px};
        if self.icon.ends_with(".svg") {
            crate::components::ui_icon(self.icon, 16., color).into_any_element()
        } else {
            gpui::img(self.icon)
                .size(px(16.))
                .rounded(px(4.))
                .flex_none()
                .into_any_element()
        }
    }

    pub fn enabled(self, p: &Preferences) -> bool {
        match self.target {
            Search(_) => true,
            Chat(..) => !p.disable_ai,
            All => !p.disable_ai && p.ask_all && trio(p).is_some(),
        }
    }
    fn url(self, text: &str) -> String {
        match self.target {
            Search(engine) => engine.search(text),
            Chat(base, param) => {
                let mut u = url::Url::parse(base).unwrap();
                u.query_pairs_mut().append_pair(param, text);
                u.into()
            }

            All => unreachable!(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Custom {
    pub name: String,
    pub key: String,
    pub template: String,
}

impl Custom {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty() || self.name.chars().count() > 40 {
            return Err(tr("请输入不超过 40 字的网站名称"));
        }
        if self.key.is_empty()
            || self.key.len() > 24
            || !self
                .key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        {
            return Err(tr("指令请用 1–24 位英文字母、数字、短横线或下划线"));
        }
        if PROVIDERS.iter().any(|v| v.key == self.key) {
            return Err(tr("该指令已由内置引擎使用"));
        }
        if self.template.matches("%s").count() != 1 {
            return Err(tr("网址中需要一个 %s 作为搜索词占位符"));
        }
        let invalid = tr("请填写完整的 HTTP 或 HTTPS 网址，%s 应位于路径或参数中");
        let url = url::Url::parse(&self.template).map_err(|_| invalid)?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || self.template.chars().any(char::is_whitespace)
            || !url[url::Position::BeforePath..].contains("%s")
            || self.template.contains('\\')
        {
            return Err(invalid);
        }
        Ok(())
    }

    fn url(&self, text: &str) -> String {
        let encoded = url::form_urlencoded::byte_serialize(text.trim().as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        self.template.replace("%s", &encoded)
    }
}

impl Preferences {
    pub fn default_site(&self) -> Option<&Custom> {
        self.custom_sites
            .iter()
            .find(|s| s.key == self.custom_default && s.validate().is_ok())
    }
    pub fn search(&self, text: &str) -> String {
        self.default_site()
            .map_or_else(|| self.engine.search(text), |site| site.url(text))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Builtin(Provider),
    Site(Custom),
}
impl Choice {
    pub fn key(&self) -> &str {
        match self {
            Self::Builtin(v) => v.key,
            Self::Site(v) => &v.key,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            Self::Builtin(v) => tr(v.name),
            Self::Site(v) => &v.name,
        }
    }
    pub fn all(&self) -> bool {
        matches!(self, Self::Builtin(Provider { target: All, .. }))
    }
    pub fn ai(&self) -> bool {
        matches!(
            self,
            Self::Builtin(Provider {
                target: Chat(..) | All,
                ..
            })
        )
    }
    fn enabled(&self, p: &Preferences) -> bool {
        match self {
            Self::Builtin(v) => v.enabled(p),
            Self::Site(v) => p.custom_sites.contains(v) && v.validate().is_ok(),
        }
    }
}

pub enum Input<'a> {
    Pick(Vec<Choice>),
    Ready(Choice, &'a str),
    Unavailable,
}

pub fn parse<'a>(raw: &'a str, selected: Option<&Choice>, p: &Preferences) -> Option<Input<'a>> {
    if let Some(item) = selected {
        return Some(if item.enabled(p) {
            Input::Ready(item.clone(), raw.trim())
        } else {
            Input::Unavailable
        });
    }
    let raw = raw.trim_start();
    let tail = raw.strip_prefix('@').or_else(|| raw.strip_prefix('＠'))?;
    let (key, text) = tail.split_once(char::is_whitespace).unwrap_or((tail, ""));
    let key = key.to_ascii_lowercase();
    let mut options = PROVIDERS
        .iter()
        .filter(|v| v.enabled(p))
        .copied()
        .map(Choice::Builtin)
        .chain(
            p.custom_sites
                .iter()
                .filter(|s| s.validate().is_ok())
                .cloned()
                .map(Choice::Site),
        );
    if !text.trim().is_empty() {
        return Some(
            options
                .find(|v| v.key() == key)
                .map_or(Input::Unavailable, |v| Input::Ready(v, text.trim())),
        );
    }
    let mut choices: Vec<_> = options
        .filter(|v| v.key().starts_with(&key) || v.name().to_ascii_lowercase().starts_with(&key))
        .collect();
    choices.sort_by_key(|v| v.key() != key);
    Some(if choices.is_empty() {
        Input::Unavailable
    } else {
        Input::Pick(choices)
    })
}

fn group(w: &mut Workspace, ids: &[String; 3]) {
    use crate::split::Edge;
    let layout = w.layout_mut();
    layout.join(&ids[0], &ids[1], Edge::Right);
    layout.join(&ids[1], &ids[2], Edge::Right);
    layout.current_mut().unwrap().tree.set_ratio(1, 1. / 3.);
    w.activate(&ids[0], false);
}

impl MugiApp {
    pub fn submit_provider(
        &mut self,
        provider: &Choice,
        text: &str,
        mode: CommandMode,
        folder: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if text.is_empty() || !provider.enabled(&self.workspace.preferences) {
            return;
        }
        if provider.all() {
            let Some(items) = trio(&self.workspace.preferences) else {
                return;
            };
            let ids = items.map(|item| {
                self.go(&item.url(text), CommandMode::New, folder, None, cx);
                self.workspace.layout().active.clone()
            });
            group(&mut self.workspace, &ids);
        } else {
            let url = match provider {
                Choice::Builtin(p) => p.url(text),
                Choice::Site(s) => s.url(text),
            };
            self.go(&url, mode, folder, None, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn select_and_route() {
        let mut prefs = Preferences::default();
        assert!(parse("user@example.org", None, &prefs).is_none());
        assert!(parse("普通输入", None, &prefs).is_none());
        assert!(matches!(parse("@",None,&prefs),Some(Input::Pick(items)) if items.len()==13));
        assert!(matches!(parse("@g",None,&prefs),Some(Input::Pick(items)) if items[0].key()=="g"));
        assert!(
            matches!(parse("＠GPT　中文",None,&prefs),Some(Input::Ready(item,"中文")) if item.key()=="gpt")
        );
        assert!(matches!(
            parse("@all sensitive", None, &prefs),
            Some(Input::Unavailable)
        ));
        prefs.ask_all = true;
        assert!(trio(&prefs).is_none());
        prefs.ask_targets = ["p", "cl", "grok"].map(String::from).to_vec();
        assert_eq!(trio_names(&prefs), "Perplexity · Claude · Grok");
        for &v in PROVIDERS {
            assert!(
                matches!(parse(&format!("@{} text",v.key),None,&prefs),Some(Input::Ready(item,"text")) if item==Choice::Builtin(v))
            );
            assert!(
                matches!(parse("@all text",Some(&Choice::Builtin(v)),&prefs),Some(Input::Ready(item,"@all text")) if item==Choice::Builtin(v))
            );
        }
        prefs.disable_ai = true;
        assert!(matches!(parse("@",None,&prefs),Some(Input::Pick(items)) if items.len()==4));
        assert!(matches!(
            parse("@all question", None, &prefs),
            Some(Input::Unavailable)
        ));
        assert!(matches!(
            parse("@ds question", None, &prefs),
            Some(Input::Unavailable)
        ));
        let target = url::Url::parse(&Engine::Baidu.search("中文 & #")).unwrap();
        assert_eq!(
            target.query_pairs().next().unwrap(),
            ("wd".into(), "中文 & #".into())
        );
    }

    #[test]
    fn compare_keeps_previous_split_and_orders_three_columns() {
        let mut w = Workspace::initial();
        let first = w.open_tab("https://example.org/".into(), "today", false, None);
        w.open_tab("https://example.net/".into(), "today", true, None);
        let ids = ["gpt", "p", "cl"].map(|k| {
            w.open_tab(
                PROVIDERS.iter().find(|v| v.key == k).unwrap().url("secret"),
                "today",
                false,
                None,
            )
        });
        group(&mut w, &ids);
        assert_eq!(w.layout().group(&first).unwrap().tree.ids().len(), 2);
        let tree = &w.layout().current_group().unwrap().tree;
        let plan = tree.plan(crate::split::Rect::size(1200., 700.), 6.);
        assert_eq!(plan.pages.len(), 3);
        for (i, (id, rect)) in plan.pages.iter().enumerate() {
            assert_eq!(*id, ids[i]);
            assert!((rect.w - 396.).abs() <= 2.1);
            assert_eq!(rect.h, 700.);
            assert!(w.tabs[*id].url().contains("secret"));
        }
    }

    #[test]
    fn direct_urls_encode_once() {
        let text = "中文 & #+% /?";
        for item in PROVIDERS {
            if let Chat(base, param) = item.target {
                let target = url::Url::parse(&item.url(text)).unwrap();
                assert_eq!(target.origin(), url::Url::parse(base).unwrap().origin());
                assert_eq!(
                    target
                        .query_pairs()
                        .find(|(key, _)| key == param)
                        .unwrap()
                        .1,
                    text
                );
                if item.key == "ai" {
                    assert!(target.query().unwrap().starts_with("udm=50&q="));
                }
                if item.key == "gpt" {
                    assert_eq!(param, "prompt");
                }
            }
        }
    }
    #[test]
    fn invalid_groups_never_send() {
        let mut p = Preferences {
            ask_all: true,
            ..Default::default()
        };
        for keys in [
            ["p", "p", "cl"],
            ["g", "p", "cl"],
            ["all", "p", "cl"],
            ["unknown", "cl", "gpt"],
        ] {
            p.ask_targets = keys.map(String::from).to_vec();
            assert!(matches!(
                parse("@all question", None, &p),
                Some(Input::Unavailable)
            ));
        }
    }
}

impl Preferences {
    pub fn save_site(&mut self, old: Option<&Custom>, site: Custom) -> Result<(), &'static str> {
        site.validate()?;
        if self
            .custom_sites
            .iter()
            .any(|s| s.key == site.key && Some(s) != old)
        {
            return Err(tr("该指令已被其他网站使用"));
        }
        if let Some(old) = old {
            let slot = self
                .custom_sites
                .iter_mut()
                .find(|s| *s == old)
                .ok_or(tr("该网站已变更，请重新编辑"))?;
            if old.key == self.custom_default {
                self.custom_default = site.key.clone();
            }
            *slot = site;
        } else {
            self.custom_sites.push(site);
        }
        Ok(())
    }
}

#[test]
fn custom_search_templates_and_storage() {
    let mut p = Preferences::default();
    let site = Custom {
        name: "测试".into(),
        key: "test".into(),
        template: "https://example.org/wiki/%s?lang=zh".into(),
    };
    for bad in [
        "javascript:alert('%s')",
        "https://%s.example.org/",
        "https://example.org/",
        "https://example.org/?q=%s&x=%s",
        "https://u:p@example.org/%s",
    ] {
        assert!(
            Custom {
                template: bad.into(),
                ..site.clone()
            }
            .validate()
            .is_err()
        );
    }
    assert!(
        Custom {
            key: "gpt".into(),
            ..site.clone()
        }
        .validate()
        .is_err()
    );
    p.save_site(None, site.clone()).unwrap();
    assert!(p.save_site(None, site.clone()).is_err());
    p.custom_default = site.key.clone();
    assert_eq!(
        p.search("a /?#&%+"),
        "https://example.org/wiki/a%20%2F%3F%23%26%25%2B?lang=zh"
    );
    p.save_site(
        Some(&site),
        Custom {
            key: "wiki".into(),
            ..site.clone()
        },
    )
    .unwrap();
    let p: Preferences = toml::from_str(&toml::to_string(&p).unwrap()).unwrap();
    assert_eq!(p.custom_default, "wiki");
    assert!(matches!(
        parse("@wiki 中文", None, &p),
        Some(Input::Ready(Choice::Site(_), "中文"))
    ));
}
