import path from "node:path"
import { defineConfig } from "vite"
import react from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"
import { viteSingleFile } from "vite-plugin-singlefile"

// Builds one self-contained dist/index.html that the Rust binary embeds with include_str!.
export default defineConfig({
  plugins: [react(), tailwindcss(), viteSingleFile()],
  resolve: { alias: { "@": path.resolve(import.meta.dirname, "src") } },
  // `pnpm dev` talks to `web-screenshot --serve` for the API.
  server: { proxy: { "/api": "http://127.0.0.1:4417" } },
})
