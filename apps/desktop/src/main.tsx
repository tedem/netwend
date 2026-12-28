import React from "react";
import ReactDOM from "react-dom/client";
import "./styles.css";
import App from "./App";
import { applyRemembered } from "./appearance";

// The appearance of last time, before anything is drawn.
applyRemembered();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
