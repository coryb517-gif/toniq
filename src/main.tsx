import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Popup from "./Popup";
import SettingsPage from "./Settings";
import "./styles.css";

// One web bundle serves both windows. The window label picks the screen.
const label = getCurrentWindow().label;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{label === "settings" ? <SettingsPage /> : <Popup />}</React.StrictMode>
);
