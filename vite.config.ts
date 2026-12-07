import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { viteSingleFile } from "vite-plugin-singlefile";

// `--mode prototype` produit un seul fichier HTML autonome (démo à partager).
export default defineConfig(({ mode }) => ({
  plugins: [react(), ...(mode === "prototype" ? [viteSingleFile()] : [])],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    outDir: mode === "prototype" ? "dist-prototype" : "dist",
    target: "es2022",
    sourcemap: false,
  },
}));
