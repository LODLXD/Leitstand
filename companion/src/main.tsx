import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./style.css";

// `npm run dev` with ?demo runs the window in a normal browser with made-up
// data instead of the Rust core. Never part of a production build.
if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
  await import("./demo");
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
