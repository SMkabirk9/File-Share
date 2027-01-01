fn main() {
    println!("cargo:rerun-if-changed=../ui/dist");
    assert!(std::path::Path::new("../ui/dist/index.html").exists(), "build the interface first: cd ui && npm ci && npm run build");
}
