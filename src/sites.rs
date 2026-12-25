use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Site {
    Forma,
    Gmail,
    Notion,
    Github,
    Figma,
    Openai,
    Linear,
    Awwwards,
    Arena,
    Unsplash,
    Pinterest,
    Wikipedia,
    Medium,
    Framer,
    Dribbble,
    Google,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SiteIcon {
    Site(Site),
    Web,
}

pub const CATALOG: &[Site] = &[
    Site::Forma,
    Site::Gmail,
    Site::Notion,
    Site::Github,
    Site::Figma,
    Site::Openai,
    Site::Linear,
    Site::Awwwards,
    Site::Arena,
    Site::Unsplash,
    Site::Pinterest,
    Site::Wikipedia,
    Site::Medium,
    Site::Framer,
    Site::Dribbble,
    Site::Google,
];

impl Site {
    pub fn title(self) -> &'static str {
        match self {
            Site::Forma => "Forma® Studio",
            Site::Gmail => "Gmail",
            Site::Notion => "Notion",
            Site::Github => "GitHub",
            Site::Figma => "Figma",
            Site::Openai => "ChatGPT",
            Site::Linear => "Linear",
            Site::Awwwards => "Awwwards",
            Site::Arena => "Are.na",
            Site::Unsplash => "Unsplash",
            Site::Pinterest => "Pinterest",
            Site::Wikipedia => "安藤忠雄 - 维基百科",
            Site::Medium => "Architecture & Light",
            Site::Framer => "Framer",
            Site::Dribbble => "Dribbble",
            Site::Google => "Google",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Site::Forma => "https://forma.studio/",
            Site::Gmail => "https://mail.google.com/",
            Site::Notion => "https://www.notion.so/",
            Site::Github => "https://github.com/",
            Site::Figma => "https://www.figma.com/",
            Site::Openai => "https://chatgpt.com/",
            Site::Linear => "https://linear.app/",
            Site::Awwwards => "https://www.awwwards.com/",
            Site::Arena => "https://www.are.na/",
            Site::Unsplash => "https://unsplash.com/",
            Site::Pinterest => "https://www.pinterest.com/",
            Site::Wikipedia => "https://zh.wikipedia.org/wiki/安藤忠雄",
            Site::Medium => "https://medium.com/",
            Site::Framer => "https://www.framer.com/",
            Site::Dribbble => "https://dribbble.com/",
            Site::Google => "https://www.google.com/",
        }
    }

    pub fn icon_path(self) -> &'static str {
        match self {
            Site::Forma => "icons/forma.svg",
            Site::Gmail => "icons/gmail.svg",
            Site::Notion => "icons/notion.svg",
            Site::Github => "icons/github.svg",
            Site::Figma => "icons/figma.svg",
            Site::Openai => "icons/openai.svg",
            Site::Linear => "icons/linear.svg",
            Site::Awwwards => "icons/awwwards.svg",
            Site::Arena => "icons/arena.svg",
            Site::Unsplash => "icons/unsplash.svg",
            Site::Pinterest => "icons/pinterest.svg",
            Site::Wikipedia => "icons/wikipedia.svg",
            Site::Medium => "icons/medium.svg",
            Site::Framer => "icons/framer.svg",
            Site::Dribbble => "icons/dribbble.svg",
            Site::Google => "icons/google.svg",
        }
    }
}

impl SiteIcon {
    pub fn icon_path(self) -> &'static str {
        match self {
            SiteIcon::Site(site) => site.icon_path(),
            SiteIcon::Web => "icons/ui/globe-2.svg",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Project {
    pub id: &'static str,
    pub title: &'static str,
    pub location: &'static str,
    pub year: &'static str,
    #[allow(dead_code)]
    pub kind: &'static str,
}

pub const PROJECTS: &[Project] = &[
    Project {
        id: "sora",
        title: "Sora House",
        location: "Kamakura, Japan",
        year: "2025",
        kind: "Residence",
    },
    Project {
        id: "court",
        title: "Casa Oliva",
        location: "Mallorca, Spain",
        year: "2024",
        kind: "Residence",
    },
    Project {
        id: "lake",
        title: "Lake Pavilion",
        location: "Nikko, Japan",
        year: "2023",
        kind: "Pavilion",
    },
    Project {
        id: "vault",
        title: "Luce Gallery",
        location: "Como, Italy",
        year: "2023",
        kind: "Gallery",
    },
];

#[derive(Debug, Clone, Copy)]
pub struct Photograph {
    pub id: &'static str,
    pub title: &'static str,
    pub tags: &'static str,
}

pub const PHOTOGRAPHS: &[Photograph] = &[
    Photograph {
        id: "sora",
        title: "Sora House",
        tags: "建筑 architecture design",
    },
    Photograph {
        id: "court",
        title: "Casa Oliva",
        tags: "建筑 architecture design",
    },
    Photograph {
        id: "lake",
        title: "Lake Pavilion",
        tags: "建筑 architecture design",
    },
    Photograph {
        id: "vault",
        title: "Luce Gallery",
        tags: "建筑 architecture design",
    },
    Photograph {
        id: "mountain",
        title: "The Dolomites",
        tags: "山 自然 风景 landscape mountain",
    },
    Photograph {
        id: "lamp",
        title: "Table lamp",
        tags: "灯 室内 interior objects light",
    },
    Photograph {
        id: "shore",
        title: "On the coast",
        tags: "建筑 海 architecture house",
    },
    Photograph {
        id: "books",
        title: "Collected editions",
        tags: "书籍 排版 typography design books",
    },
];

pub fn photo_path(id: &str) -> String {
    format!("photos/{id}.webp")
}

pub fn domain(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        if let Some(host) = parsed.host_str() {
            let clean = host.strip_prefix("www.").unwrap_or(host);
            if let Some(port) = parsed.port() {
                return format!("{clean}:{port}");
            }
            return clean.to_string();
        }
    }
    raw_url.to_string()
}

pub fn icon_for(raw_url: &str) -> SiteIcon {
    let host = domain(raw_url);
    for &site in CATALOG {
        if domain(site.url()) == host {
            return SiteIcon::Site(site);
        }
    }
    SiteIcon::Web
}

pub fn title_for(raw_url: &str) -> String {
    match icon_for(raw_url) {
        SiteIcon::Web => domain(raw_url),
        SiteIcon::Site(Site::Google) => {
            if let Ok(parsed) = Url::parse(raw_url) {
                if let Some((_, query)) = parsed.query_pairs().find(|(k, _)| k == "q") {
                    if !query.is_empty() {
                        return format!("{query} - 搜索");
                    }
                }
            }
            Site::Google.title().to_string()
        }
        SiteIcon::Site(site) => site.title().to_string(),
    }
}

pub fn parse_address(text: &str) -> Option<String> {
    let input = text.trim();
    if input.is_empty() || input.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = input.to_ascii_lowercase();
    let has_protocol = lower.starts_with("http://") || lower.starts_with("https://");
    if !has_protocol {
        let head = input.split(['/', ':', '?', '#']).next().unwrap_or("");
        let is_localhost = head.eq_ignore_ascii_case("localhost");
        let has_dot = head.contains('.') && !head.starts_with('.') && !head.ends_with('.');
        if !is_localhost && !has_dot {
            return None;
        }
    }
    let candidate = if has_protocol {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let parsed = Url::parse(&candidate).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    if parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    Some(parsed.into())
}

pub fn search_url(value: &str) -> String {
    let mut url = Url::parse("https://www.google.com/search").expect("static google search url");
    url.query_pairs_mut().append_pair("q", value.trim());
    url.into()
}

pub fn matching_sites(value: &str) -> Vec<Site> {
    let query = value.trim().to_lowercase();
    CATALOG
        .iter()
        .copied()
        .filter(|&site| {
            if query.is_empty() {
                return true;
            }
            let haystack = format!("{} {}", site.title(), domain(site.url())).to_lowercase();
            haystack.contains(&query)
        })
        .collect()
}
