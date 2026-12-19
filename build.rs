//! Embeds the Windows manifest. Without it Windows refuses to make a child
//! window layered, which the newer desktop needs.

fn main() {
    println!("cargo:rerun-if-changed=glyphwall.manifest");

    let target = std::env::var("TARGET").unwrap_or_default();
    if target.ends_with("windows-msvc") {
        let root = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{root}\\glyphwall.manifest");
    }
}
