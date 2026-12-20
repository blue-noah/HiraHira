// Loads one of the statistics' ES modules for the tests, whatever Node makes of a plain .js file
// outside a package: a copy with the .mjs extension is always a module.
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/// The module at `path`, relative to the web folder.
export async function load(path) {
  const source = await readFile(fileURLToPath(new URL(`../${path}`, import.meta.url)), "utf8");
  const folder = await mkdtemp(join(tmpdir(), "hirahira-stats-"));
  const copy = join(folder, basename(path).replace(/\.js$/, ".mjs"));
  await writeFile(copy, source);
  return import(pathToFileURL(copy).href);
}

/// The event the desktop app writes in the game's own test (crates/hirahira_game/src/stats.rs).
export const DESKTOP = '{"v":1,"platform":"desktop","version":"0.1.0","minutes":13,"seasons":3,"score":"1000-9999","fps":"50-69","gpu_vendor":"apple","gpu_arch":"m2","screen":"1280-1919","browser":"none","browser_major":0,"os":"macos","os_major":15}';
