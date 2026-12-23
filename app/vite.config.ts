import { defineConfig } from "vitest/config";

export default defineConfig({
  root: "ui",
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "chrome120",
    rolldownOptions: { input: { main: "ui/main.html", overlay: "ui/overlay.html", kills: "ui/kills.html", panel: "ui/panel.html" } },
  },
  test: { environment: "happy-dom" },
});
