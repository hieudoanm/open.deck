import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { initLandscapeLock } from "./lib/orientation";
import "./index.css";

initLandscapeLock();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
