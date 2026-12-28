#!/usr/bin/env node
// Plays the reference game of the rules (amiga/rust-core) compiled to WebAssembly, at the level of
// optimisation of the browser's game: its fingerprint must be that of the Mac, the Amiga and the MSX.
// The fourth plate of the website says so (ADR 0051).
import { execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const target = `${root}target/reference`;
execFileSync("cargo", ["rustc", "--quiet", "--release", "--locked", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown",
  "--manifest-path", `${root}amiga/rust-core/Cargo.toml`, "--target-dir", target, "--config", 'profile.release.opt-level="z"'], { cwd: root, stdio: "inherit" });

const wasm = await readFile(`${target}/wasm32-unknown-unknown/release/hirahira_amiga_core.wasm`);
const { instance } = await WebAssembly.instantiate(wasm);
const fingerprint = (instance.exports.hirahira_reference_game() >>> 0).toString(16).padStart(8, "0");
const expected = (await readFile(`${root}amiga/rust-core/src/lib.rs`, "utf8")).match(/REFERENCE_FINGERPRINT: u32 = 0x(\w+);/)[1].replace("_", "").toLowerCase();
console.log(`WebAssembly: ${fingerprint}, expected ${expected}`);
process.exit(fingerprint === expected ? 0 : 1);
