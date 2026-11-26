fn main() {
    let dir  = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let abi  = match arch.as_str() {
        "aarch64" => "arm64-v8a",
        "arm"     => "armeabi-v7a",
        other     => other,
    };
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-search=native={}/app/src/main/jniLibs/{}", dir, abi);
        println!("cargo:rustc-link-lib=dylib=doom1993");
    }
    println!("cargo:rerun-if-changed=build.rs");
}