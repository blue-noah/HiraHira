//! L'impronta della partita di riferimento sul computer che compila, da confrontare con l'Amiga.

fn main() {
    println!("{:08x}", hirahira_amiga_core::reference_game());
}
