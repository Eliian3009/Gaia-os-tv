// build.rs — Liaison conditionnelle selon la cible
// - Android (ARMv7) : libdoom1993.so dynamique depuis jniLibs/armeabi-v7a
// - Windows PC      : libdoom1993_win.lib statique + libs système (gdi32/user32/winmm)
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    if target_os == "android" {
        println!(
            "cargo:rustc-link-search=native={}/app/src/main/jniLibs/armeabi-v7a",
            manifest
        );
        println!("cargo:rustc-link-lib=dylib=doom1993");
        println!("cargo:rerun-if-changed=app/src/main/jniLibs/armeabi-v7a/libdoom1993.so");
    } else {
        println!("cargo:rustc-link-search=native={}/libs", manifest);
        println!("cargo:rustc-link-lib=static=doom1993_win");
        println!("cargo:rustc-link-lib=gdi32");
        println!("cargo:rustc-link-lib=user32");
        println!("cargo:rustc-link-lib=winmm");
    }
}