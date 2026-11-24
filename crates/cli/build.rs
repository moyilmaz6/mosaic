// Two ids over the workspace sources, by relative path in sorted order, written to
// $OUT_DIR/build_id.rs:
// - `BUILD_ID`: every crates/**/*.rs, Cargo.lock and rust-toolchain.toml; the engine's provenance.
// - `INGEST_CODE_ID`: the *.rs and Cargo.toml of `STORE_CRATES`, the Cargo.lock entries of their
//   dependency closure and rust-toolchain.toml; the code that decides a store's bytes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// The crates whose code shapes the store, by directory; each is the package `kiln_<dir>`.
const STORE_CRATES: [&str; 8] = [
    "core", "geom", "store", "ingest", "settings", "overture", "expr", "math",
];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("workspace root");
    let (lock, toolchain) = (root.join("Cargo.lock"), root.join("rust-toolchain.toml"));

    let mut build = Vec::new();
    collect(&root.join("crates"), &|p| has_ext(p, "rs"), &mut build);
    build.extend([lock.clone(), toolchain.clone()]);
    let build = digest(&root, build, &[]);

    let mut ingest = Vec::new();
    for name in STORE_CRATES {
        let dir = root.join("crates").join(name);
        collect(
            &dir,
            &|p| has_ext(p, "rs") || p.file_name().is_some_and(|n| n == "Cargo.toml"),
            &mut ingest,
        );
    }
    ingest.push(toolchain.clone());
    let text = std::fs::read_to_string(&lock).unwrap_or_else(|e| panic!("{}: {e}", lock.display()));
    let roots = STORE_CRATES.map(|c| format!("kiln_{c}"));
    let ingest = digest(&root, ingest, &closure(&text, &roots));

    let code = format!(
        "pub const BUILD_ID: [u8; 32] = {:?};\npub const INGEST_CODE_ID: [u8; 32] = {:?};\n",
        build.as_bytes(),
        ingest.as_bytes(),
    );
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("build_id.rs");
    std::fs::write(&out, code).expect("write build_id.rs");

    println!("cargo::rerun-if-changed={}", root.join("crates").display());
    for file in [&lock, &toolchain] {
        println!("cargo::rerun-if-changed={}", file.display());
    }
}

// One `[[package]]` entry of Cargo.lock: its text, and its dependencies as written there.
struct Package<'a> {
    name: &'a str,
    version: &'a str,
    text: &'a str,
    deps: Vec<&'a str>,
}

fn packages(lock: &str) -> Vec<Package<'_>> {
    let mut out = Vec::new();
    for text in lock.split("[[package]]").skip(1) {
        let text = text.trim();
        let field = |key: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix(" = \""))
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or("")
        };
        let deps = text
            .split_once("dependencies = [")
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(list, _)| {
                list.lines()
                    .filter_map(|l| l.trim().strip_prefix('"')?.strip_suffix("\","))
                    .collect()
            })
            .unwrap_or_default();
        out.push(Package {
            name: field("name"),
            version: field("version"),
            text,
            deps,
        });
    }
    out
}

// The lock entries reachable from the `roots` packages, in lock order; a dependency is written
// "name", "name version" or "name version (source)".
fn closure(lock: &str, roots: &[String]) -> Vec<String> {
    let all = packages(lock);
    let find = |dep: &str| {
        let mut words = dep.split(' ');
        let (name, version) = (words.next().unwrap_or(""), words.next());
        all.iter()
            .position(|p| p.name == name && version.is_none_or(|v| p.version == v))
    };
    let mut seen = BTreeSet::new();
    let mut todo: Vec<usize> = roots.iter().filter_map(|r| find(r)).collect();
    while let Some(i) = todo.pop() {
        if seen.insert(i) {
            todo.extend(all[i].deps.iter().filter_map(|d| find(d)));
        }
    }
    seen.into_iter().map(|i| all[i].text.to_owned()).collect()
}

fn digest(root: &Path, mut files: Vec<PathBuf>, extra: &[String]) -> blake3::Hash {
    files.sort();
    let mut hasher = blake3::Hasher::new();
    let mut part = |bytes: &[u8]| {
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    };
    for file in &files {
        let rel = file
            .strip_prefix(root)
            .expect("file under the workspace root");
        let rel = rel.to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        part(rel.as_bytes());
        part(&bytes);
    }
    for text in extra {
        part(text.as_bytes());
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
