import { createRoot } from "react-dom/client";

// The exact component tree Electrust runs, so both runtimes render the same UI.
import { App } from "../../../packages/app-ui/src/App.tsx";

const container = document.getElementById("root");
if (!container) throw new Error("missing #root");
createRoot(container).render(<App />);
