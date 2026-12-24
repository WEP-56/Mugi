fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=mugi.rc");
    #[cfg(windows)]
    embed_resource::compile("mugi.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("compile Windows application icon resource");
}
