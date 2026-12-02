import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

// The webview's native menu exposes browser commands that do not belong in a
// desktop app. Inputs still support keyboard paste/copy shortcuts.
window.addEventListener("contextmenu", (event) => event.preventDefault());

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
