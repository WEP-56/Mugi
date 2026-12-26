fn main() {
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
