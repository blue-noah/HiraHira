//! Gli sfondi inclusi nel programma su macOS (ADR 0007, ADR 0022): ogni QOI in `assets/build`
//! entra in una tabella, dal nome del file ai suoi byte. Così un'arena nuova porta i suoi dipinti
//! senza toccare il renderer: basta il file, e il catalogo che lo nomina. Nel browser la tabella
//! non si compila e i dipinti si scaricano a parte (ADR 0017).

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/build");
    println!("cargo::rerun-if-changed={}", build.display());
    let mut paintings: Vec<_> = std::fs::read_dir(&build)
        .expect("manca la cartella assets/build")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "qoi"))
        .collect();
    paintings.sort();
    let mut table = String::from("&[\n");
    for path in paintings {
        let name = path.file_stem().and_then(|stem| stem.to_str()).expect("un nome di file leggibile");
        let path = path.canonicalize().expect("un file che c'è");
        writeln!(table, "    ({name:?}, include_bytes!({:?})),", path.display().to_string())
            .expect("in memoria");
    }
    table.push(']');
    let out = std::env::var("OUT_DIR").expect("cargo dà la cartella di uscita");
    std::fs::write(Path::new(&out).join("paintings.rs"), table).expect("la tabella dei dipinti si scrive");
}
