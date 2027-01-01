// What `cf build` runs: it copies the site the CI built, as it is, next to its Worker (ADR 0054).
import { cloudflare } from "@cloudflare/vite-plugin";
import { defineConfig } from "vite";

const FOLDERS = { main: "dist", amiga: "dist-amiga", msx: "dist-msx" };

export default defineConfig(({ mode }) => ({ publicDir: FOLDERS[mode], plugins: [cloudflare()] }));
