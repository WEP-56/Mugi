fn main() {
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
