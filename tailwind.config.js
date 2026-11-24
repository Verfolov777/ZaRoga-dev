/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        dota: {
          red: "#D32F2F",
          dark: "#0E0F13",
          panel: "#171A21",
          accent: "#66C0F4",
        },
      },
      fontFamily: {
        display: ["Segoe UI", "system-ui", "sans-serif"],
      },
    },
  },
  plugins: [],
};
