import { createRoot, registerFont } from "@electrust/react-renderer";

import { App } from "./App.tsx";

// Shipped in `public/fonts` (copied next to `dist/app.js`), so the title looks the same
// on every OS. Registered before rendering so the first layout already uses it.
registerFont({ family: "Inter", src: "fonts/Inter-SemiBold.ttf", weight: 600 });

createRoot().render(<App />);
console.info("[app-ui] mounted");
