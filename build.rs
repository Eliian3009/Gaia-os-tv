fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let abi = match arch.as_str() {
        "aarch64" => "arm64-v8a",
        "arm" => "armeabi-v7a",
        other => other,
    };
    let abi_dir = std::path::PathBuf::from(&dir)
        .join("app/src/main/jniLibs")
        .join(abi);
    let so_name = if target_os == "windows" {
        "doom1993.dll"
    } else {
        "libdoom1993.so"
    };
    if abi_dir.join(so_name).exists() {
        println!("cargo:rustc-link-search=native={}", abi_dir.display());
        println!("cargo:rustc-link-lib=dylib=doom1993");
    }
    println!("cargo:rerun-if-changed=build.rs");
}