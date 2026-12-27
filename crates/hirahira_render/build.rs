//! The backgrounds embedded in the program on macOS (ADR 0022, ADR 0050): every WebP in `assets/build`
//! goes into a table, from the file name to its bytes. So a new arena brings its paintings without
//! touching the renderer: the file is enough, plus the catalogue that names it. In the browser the table
//! is not compiled and the paintings are downloaded separately (ADR 0017).

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/build");
    println!("cargo::rerun-if-changed={}", build.display());
    let mut paintings: Vec<_> = std::fs::read_dir(&build)
        .expect("the assets/build folder is missing")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "webp"))
        .collect();
    paintings.sort();
    let mut table = String::from("&[\n");
    for path in paintings {
        let name = path.file_stem().and_then(|stem| stem.to_str()).expect("a readable file name");
        let path = path.canonicalize().expect("a file that exists");
        writeln!(table, "    ({name:?}, include_bytes!({:?})),", path.display().to_string())
            .expect("in memory");
    }
    table.push(']');
    let out = std::env::var("OUT_DIR").expect("cargo gives the output folder");
    std::fs::write(Path::new(&out).join("paintings.rs"), table).expect("the paintings table is written");
}
