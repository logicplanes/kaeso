import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// The app's own window names no provider. Vite would ship every mark's file all the same, because it finds their addresses in the
// library before it drops the code that uses them.
function noBrandMarks(): Plugin {
  return {
    name: "kaeso-no-brand-marks",
    enforce: "pre",
    load: (id) => (/[\\/]kaeso[\\/]brands\.js$/.test(id) ? "export const brandMarks = () => ({ provider: {}, maker: {}, client: {}, source: {} });" : null),
  };
}

export default defineConfig({
  plugins: [noBrandMarks(), react(), tailwindcss()],
  clearScreen: false,
  server: { port: 5183, strictPort: true },
  build: { target: ["chrome111", "safari16.4"], outDir: "dist", emptyOutDir: true },
});
