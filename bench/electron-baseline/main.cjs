// Electron main process: one window shaped like Electrust's (800x600 logical, same
// background), loading the demo built by Vite. Nothing else, to keep the baseline fair.
const path = require("node:path");
const { app, BrowserWindow } = require("electron");

app.whenReady().then(() => {
  const win = new BrowserWindow({
    width: 800,
    height: 600,
    minWidth: 240,
    minHeight: 160,
    title: "Electrust baseline (Electron)",
    backgroundColor: "#f4f5f7",
  });
  win.loadFile(path.join(__dirname, "dist", "index.html"));
});

app.on("window-all-closed", () => app.quit());
