import { App } from "@modelcontextprotocol/ext-apps";

// The view's own version, not Kaeso's: the bundle is committed, and a release must not change it.
// The view offers no tools, so it doesn't pass on tools the page registers with WebMCP either.
export function createApp({ autoResize = true } = {}): App {
  return new App(
    { name: "Kaeso usage stats", version: "1.0.0" },
    { availableDisplayModes: ["inline", "fullscreen"] },
    { autoResize, webMcpBridge: false },
  );
}
