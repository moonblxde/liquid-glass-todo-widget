fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.res");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let res_path = std::path::Path::new(&manifest_dir).join("assets").join("icon.res");
    if res_path.exists() {
        println!("cargo:rustc-link-arg={}", res_path.display());
    }
}
