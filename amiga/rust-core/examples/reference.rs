//! The fingerprint of the reference game on the build computer, to compare with the Amiga.

fn main() {
    println!("{:08x}", hirahira_amiga_core::reference_game());
}
