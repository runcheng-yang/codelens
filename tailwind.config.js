/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        // VS Code-ish dark palette
        bg: {
          primary: "#1e1e1e",
          secondary: "#252526",
          tertiary: "#2d2d30",
          elevated: "#3c3c3c",
        },
        border: {
          subtle: "#3e3e42",
        },
        fg: {
          primary: "#cccccc",
          muted: "#969696",
          accent: "#4ec9b0",
        },
        accent: {
          DEFAULT: "#0e639c",
          hover: "#1177bb",
        },
      },
      fontFamily: {
        mono: [
          "ui-monospace",
          "SFMono-Regular",
          "Menlo",
          "Consolas",
          "monospace",
        ],
      },
    },
  },
  plugins: [require("@tailwindcss/typography")],
};
