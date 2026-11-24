// Two ids over the workspace sources, by relative path in sorted order, written to
// $OUT_DIR/build_id.rs:
// - `BUILD_ID`: every crates/**/*.rs, Cargo.lock and rust-toolchain.toml; the engine's provenance.
// - `INGEST_CODE_ID`: the *.rs and Cargo.toml of `STORE_CRATES`, Cargo.lock and rust-toolchain.toml;
//   the code that decides a store's bytes.

use std::path::{Path, PathBuf};

// The crates whose code shapes the store; `overture` joins when it exists.
const STORE_CRATES: [&str; 5] = ["core", "geom", "store", "ingest", "settings"];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("workspace root");
    let locked = [root.join("Cargo.lock"), root.join("rust-toolchain.toml")];

    let mut build = Vec::new();
    collect(&root.join("crates"), &|p| has_ext(p, "rs"), &mut build);
    build.extend(locked.iter().cloned());

    let mut ingest = Vec::new();
    for name in STORE_CRATES {
        let dir = root.join("crates").join(name);
        collect(
            &dir,
            &|p| has_ext(p, "rs") || p.file_name().is_some_and(|n| n == "Cargo.toml"),
            &mut ingest,
        );
    }
    ingest.extend(locked.iter().cloned());

    let code = format!(
        "pub const BUILD_ID: [u8; 32] = {:?};\npub const INGEST_CODE_ID: [u8; 32] = {:?};\n",
        digest(&root, build).as_bytes(),
        digest(&root, ingest).as_bytes(),
    );
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("build_id.rs");
    std::fs::write(&out, code).expect("write build_id.rs");

    println!("cargo::rerun-if-changed={}", root.join("crates").display());
    for file in &locked {
        println!("cargo::rerun-if-changed={}", file.display());
    }
}

fn digest(root: &Path, mut files: Vec<PathBuf>) -> blake3::Hash {
    files.sort();
    let mut hasher = blake3::Hasher::new();
    for file in &files {
        let rel = file
            .strip_prefix(root)
            .expect("file under the workspace root");
        let rel = rel.to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        hasher.update(&(rel.len() as u64).to_le_bytes());
        hasher.update(rel.as_bytes());
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    hasher.finalize()
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e == ext)
}

fn collect(dir: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect(&path, keep, out);
        } else if keep(&path) {
            out.push(path);
        }
    }
}
