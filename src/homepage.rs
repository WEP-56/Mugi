use crate::i18n::tr;
use base64::{Engine as _, engine::general_purpose::STANDARD};

struct Photo {
    title: &'static str,
    path: &'static [u8],
}

const PHOTOS: &[Photo] = &[
    Photo { title: "Above the clouds", path: include_bytes!("../assets/photos/mountain.webp") },
    Photo { title: "Lake pavilion", path: include_bytes!("../assets/photos/lake.webp") },
    Photo { title: "A quiet shore", path: include_bytes!("../assets/photos/shore.webp") },
    Photo { title: "Warm light", path: include_bytes!("../assets/photos/lamp.webp") },
    Photo { title: "Soft geometry", path: include_bytes!("../assets/photos/vault.webp") },
    Photo { title: "Casa Oliva", path: include_bytes!("../assets/photos/court.webp") },
    Photo { title: "Printed matter", path: include_bytes!("../assets/photos/books.webp") },
    Photo { title: "Sora House", path: include_bytes!("../assets/photos/sora.webp") },
];

pub fn render(theme: &str) -> String {
    let photos = PHOTOS.iter().map(|photo| {
        let data = STANDARD.encode(photo.path);
        format!(
            "<figure><img src=\"data:image/webp;base64,{data}\" alt=\"{}\"><figcaption>{}</figcaption></figure>",
            photo.title, photo.title
        )
    }).collect::<String>();

    let placeholder = tr("搜索或输入网址");
    format!(r#"<!doctype html>
<html lang="zh-CN" data-theme="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Mugi · New tab</title>
<style>
*{{box-sizing:border-box}}:root{{font-family:Inter,"Segoe UI","Mugi Hans","Microsoft YaHei UI",sans-serif;font-synthesis:none;color-scheme:light;color:#181818;background:#fff;--muted:#767676}}
:root[data-theme="dark"]{{color-scheme:dark;color:#f2f2f2;background:#373739;--muted:#b1b1b5}}
body{{margin:0;padding:34px clamp(22px,3.2vw,48px) 44px;min-height:100vh}}
header{{display:flex;align-items:center;justify-content:space-between;min-height:34px}}
.brand{{display:flex;align-items:center;gap:10px;font-size:18px;font-weight:680;letter-spacing:-.04em}}
.mark{{width:25px;height:25px;border-radius:7px;object-fit:cover}}
.hint{{font-size:13px;color:var(--muted)}}
.heading{{display:flex;align-items:end;justify-content:space-between;gap:24px;margin:62px 0 28px}}
h1{{font-size:clamp(36px,4vw,50px);line-height:1;margin:0;font-weight:660;letter-spacing:-.065em}}
form{{display:flex;align-items:center;gap:9px;background:color-mix(in srgb,currentColor 7%,transparent);border-radius:9px;height:44px;padding:0 15px;width:min(350px,45vw)}}
form span{{font-size:20px;color:var(--muted)}}form input{{background:none;border:0;outline:0;color:inherit;min-width:0;width:100%;font:inherit;font-size:14px}}
form input::placeholder{{color:var(--muted)}}.gallery{{columns:3 220px;column-gap:16px}}figure{{break-inside:avoid;margin:0 0 16px;position:relative;overflow:hidden;background:#aaa;border-radius:2px}}figure img{{display:block;width:100%;height:auto;max-height:440px;object-fit:cover;transition:transform .5s cubic-bezier(.2,.76,.22,1)}}figure:hover img{{transform:scale(1.025)}}figcaption{{position:absolute;inset:auto 0 0;padding:34px 14px 12px;color:white;background:linear-gradient(transparent,#0008);font-size:12px;opacity:0;transition:opacity .2s}}figure:hover figcaption{{opacity:1}}
@media(max-width:640px){{body{{padding:24px 18px}}.heading{{align-items:stretch;flex-direction:column;margin-top:42px}}form{{width:100%}}.gallery{{columns:2 145px;column-gap:10px}}figure{{margin-bottom:10px}}}}
</style></head><body>
<header><div class="brand"><img class="mark" src="file:///__mugi_icon__" alt=""><span>Mugi</span></div><span class="hint">A quieter place to begin.</span></header>
<main><div class="heading"><h1>Editorial</h1><form id="search"><span aria-hidden="true">⌕</span><input id="q" aria-label="Search or enter a website" placeholder="{placeholder}" autocomplete="off"></form></div><div class="gallery">{photos}</div></main>
<script>document.getElementById('search').addEventListener('submit',e=>{{e.preventDefault();const q=document.getElementById('q').value.trim();if(q)location.href='https://www.google.com/search?q='+encodeURIComponent(q)}});const mark=document.querySelector('.mark');mark.src='data:image/png;base64,{icon}';</script>
</body></html>"#, icon = STANDARD.encode(include_bytes!("../icon.png")))
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn new_tab_contains_all_bundled_projects_and_theme() {
        let html = render("dark");
        assert!(html.contains("data-theme=\"dark\""));
        assert!(html.contains("lake pavilion"));
        assert!(html.contains("data:image/webp;base64,"));
        assert!(html.contains("data:image/png;base64,"));
    }
}
