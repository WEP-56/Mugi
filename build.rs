fn main() {
    locales();
    wordmarks();
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=mugi.rc");
    #[cfg(windows)]
    embed_resource::compile(
        "mugi.rc",
        [
            concat!("MUGI_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
            concat!("MUGI_MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
            concat!("MUGI_PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
        ],
    )
    .manifest_required()
    .expect("compile Windows application resources");
}

// Generate the ordered, tinted GPUI layers at build time. The full light/dark
// composites and design previews do not need to ship in the executable.
fn wordmarks() {
    use std::{env, fmt::Write, fs, path::PathBuf};
    println!("cargo:rerun-if-changed=assets/wordmarks");
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string("assets/wordmarks/manifest.json").unwrap())
            .unwrap();
    let mut code =
        String::from("fn layers(id: &str) -> &'static [(&'static [u8], u32)] { match id {");
    for design in manifest["variants"].as_array().unwrap() {
        write!(code, "{:?} => &[", design["id"].as_str().unwrap()).unwrap();
        for layer in design["layers"].as_array().unwrap() {
            let file = layer["asset"].as_str().unwrap();
            let tint = u32::from_str_radix(
                layer["tint"].as_str().unwrap().strip_prefix('#').unwrap(),
                16,
            )
            .unwrap();
            write!(code, r#"(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wordmarks/", {file:?})), {tint}),"#).unwrap();
        }
        code.push_str("],");
    }
    code.push_str("_ => &[] } }");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("wordmarks.rs"),
        code,
    )
    .unwrap();
}

// Embed the catalogs. Generate literal format! calls so rustc checks every
// translation against the actual arguments, including named arguments.
fn locales() {
    use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};
    println!("cargo:rerun-if-changed=locales");
    let mut files: Vec<_> = fs::read_dir("locales")
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|s| s == "json"))
        .collect();
    files.sort();
    let mut languages = vec![("zh-CN".to_owned(), "简体中文".to_owned())];
    let mut messages = BTreeMap::<String, Vec<(usize, String)>>::new();
    for path in files {
        let code = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let data: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let index = languages.len();
        languages.push((code, data["name"].as_str().unwrap().to_owned()));
        for (key, value) in data["messages"].as_object().unwrap() {
            messages
                .entry(key.clone())
                .or_default()
                .push((index, value.as_str().unwrap().to_owned()));
        }
    }
    let mut code = format!("pub const LANGUAGES: &[(&str,&str)] = &{languages:?};\n");
    code.push_str(
        "pub fn lookup(index: usize, key: &str) -> Option<&'static str> {match (index,key) {\n",
    );
    let mut formats = String::from("macro_rules! trf {\n");
    for (key, translations) in messages {
        if key.contains('{') {
            write!(
                formats,
                "({key:?}, $($args:tt)*) => {{match crate::i18n::current() {{"
            )
            .unwrap();
            for (index, text) in translations {
                writeln!(formats, "{index} => format!({text:?}, $($args)*),").unwrap();
            }
            writeln!(formats, "_ => format!({key:?}, $($args)*),}} }};").unwrap();
        } else {
            for (index, text) in translations {
                writeln!(code, "({index},{key:?}) => Some({text:?}),").unwrap();
            }
        }
    }
    code.push_str("_ => None, } }\n");
    code.push_str(&formats);
    code.push_str("}\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("locales.rs"),
        code,
    )
    .unwrap();
}
