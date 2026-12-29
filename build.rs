fn main() {
    let file = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .join("assets/Nava.res");
    println!("cargo:rerun-if-changed={}", file.display());
    println!("cargo:rustc-link-arg={}", file.display());
}
