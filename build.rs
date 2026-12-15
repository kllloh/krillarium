//! On the web, the audio functions come from docs/audio.js when the page
//! loads, so the linker must let them be missing until then.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo:rustc-link-arg-bins=--allow-undefined");
    }
}
