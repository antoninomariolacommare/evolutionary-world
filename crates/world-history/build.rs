use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, process::Command};
fn tree(path: &Path, hash: &mut Sha256) {
    println!("cargo:rerun-if-changed={}", path.display());
    if path.is_dir() {
        let mut paths: Vec<_> = fs::read_dir(path).unwrap().map(|p| p.unwrap().path()).collect();
        paths.sort();
        for p in paths {
            tree(&p, hash);
        }
    } else {
        hash.update(path.file_name().unwrap().as_encoded_bytes());
        hash.update(fs::read(path).unwrap());
    }
}
fn main() {
    let root = std::path::PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut hash = Sha256::new();
    for p in [
        root.join("../sim-core/src"),
        root.join("../sim-core/Cargo.toml"),
        root.join("src"),
        root.join("../../Cargo.lock"),
    ] {
        tree(&p, &mut hash);
    }
    hash.update(
        Command::new(env::var("RUSTC").unwrap())
            .arg("-vV")
            .output()
            .unwrap()
            .stdout,
    );
    for key in ["TARGET", "PROFILE", "CARGO_ENCODED_RUSTFLAGS"] {
        println!("cargo:rerun-if-env-changed={key}");
        hash.update(env::var(key).unwrap_or_default());
    }
    println!("cargo:rustc-env=HISTORY_ENGINE_ID={:x}", hash.finalize());
}
