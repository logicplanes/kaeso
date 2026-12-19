import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { config } from "zod/v4";
import { createApp } from "./app";
import { createStore } from "./store";
import { StatsView } from "./stats";
import "./styles.css";

// zod probes for `new Function` before it compiles a schema; the view's policy forbids eval, so
// the probe would only log a refused script.
config({ jitless: true });

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

const app = createApp();
const store = createStore(app);
createRoot(root).render(
  <StrictMode>
    <StatsView store={store} />
  </StrictMode>,
);
app.connect().then(store.connected, store.failed);
