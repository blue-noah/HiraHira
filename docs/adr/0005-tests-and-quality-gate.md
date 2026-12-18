# 5. Test e quality gate

## Stato

Accettata

## Contesto

L'obiettivo è l'eccellenza a 360 gradi, verificata e non dichiarata.

## Decisione

Ogni PR passa dalla CI, e una PR che non la supera non si unisce:

- `rustfmt` e `clippy` con le regole `pedantic`, zero avvisi.
- `unsafe` vietato in tutto il workspace.
- Copertura del 100% di righe, regioni e funzioni (`cargo llvm-cov`).
- Mutation testing del core (`cargo mutants`): nessun mutante sopravvissuto né in timeout.
- `cargo deny`: licenze, avvisi di sicurezza, provenienza delle dipendenze.
- Lint, test e build di release del binario su macOS.

I test sono scritti in stile BDD: il nome dice la regola, il corpo la situazione, l'azione e l'esito.

## Conseguenze

- Le soglie di fps, latenza e dimensione del binario si aggiungono dopo averle misurate sul primo prototipo; il dispositivo di riferimento è un Raspberry Pi.
- Il codice che parla con GPU e finestra (`hirahira_render/src/gpu.rs`, crate `hirahira`) è escluso dalla copertura: resta sottile, e il disegno si controlla con l'esempio `snapshot`, che gioca una partita automatica e salva i frame in PNG senza aprire finestre:
  `cargo run --release -p hirahira_render --example snapshot -- <cartella>`.
- La CI fa girare solo i controlli che riguardano i file cambiati: il mutation testing se cambia il core, lint, test e macOS se cambia il codice Rust, la versione per il browser e quella per l'Amiga se cambiano loro. Se cambiano la CI, il toolchain, `Cargo.toml`, `Cargo.lock` o le regole di lint e deny, gira tutto, e gira tutto anche una volta alla settimana. Su `main` l'unico controllo obbligatorio è il job `ci-ok`: passa se ogni job è passato o non serviva, e fallisce se qualcosa si è rotto, anche la scelta stessa dei job.
- Il mutation testing del core si divide in quattro parti che girano insieme.
- Un ciclo che un mutante potrebbe rendere infinito ha un limite esplicito, così il mutante viene catturato invece di andare in timeout.
