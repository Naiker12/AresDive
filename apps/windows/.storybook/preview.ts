import type { Preview } from "@storybook/react-vite";
import { createElement } from "react";
import "../src/theme.css";
import "../src/style.css";

const preview: Preview = {
  parameters: {
    layout: "centered",
    backgrounds: { disable: true },
    controls: { expanded: true },
  },
  decorators: [
    (Story) => createElement("div", {
      style: { minWidth: 680, minHeight: 280, padding: 12, background: "var(--ad-app-canvas)" },
    }, createElement(Story)),
  ],
};

export default preview;
