// The engine build id: blake3 over every crates/**/*.rs, Cargo.lock and rust-toolchain.toml,
// by relative path in sorted order. Written to $OUT_DIR/build_id.rs as `BUILD_ID`.
// kiln-check includes this same file.

use std::path::{Path, PathBuf};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("workspace root");
    let mut files = Vec::new();
    collect_rs(&root.join("crates"), &mut files);
    files.push(root.join("Cargo.lock"));
    files.push(root.join("rust-toolchain.toml"));
    files.sort();

    let mut hasher = blake3::Hasher::new();
    for file in &files {
        let rel = file
            .strip_prefix(&root)
            .expect("file under the workspace root");
        let rel = rel.to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        hasher.update(&(rel.len() as u64).to_le_bytes());
        hasher.update(rel.as_bytes());
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    let id = hasher.finalize();

    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("build_id.rs");
    let code = format!("pub const BUILD_ID: [u8; 32] = {:?};\n", id.as_bytes());
    std::fs::write(&out, code).expect("write build_id.rs");

    println!("cargo::rerun-if-changed={}", root.join("crates").display());
    println!(
        "cargo::rerun-if-changed={}",
        root.join("Cargo.lock").display()
    );
    println!(
        "cargo::rerun-if-changed={}",
        root.join("rust-toolchain.toml").display()
    );
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}
