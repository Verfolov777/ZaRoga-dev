import { create } from "zustand";

export type Lang = "en" | "ru" | "cs";

const STORAGE_KEY = "zaroga.lang";

function readStoredLang(): Lang {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw === "en" || raw === "ru" || raw === "cs") return raw;
  } catch {
    /* localStorage unavailable — fall back to default */
  }
  return "en";
}

interface I18nState {
  lang: Lang;
  setLang: (lang: Lang) => void;
}

export const useI18nStore = create<I18nState>((set) => ({
  lang: readStoredLang(),
  setLang: (lang) => {
    set({ lang });
    try {
      localStorage.setItem(STORAGE_KEY, lang);
    } catch {
      /* ignore */
    }
  },
}));
