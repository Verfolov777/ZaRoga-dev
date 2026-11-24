// i18n provider + translation helpers. Dictionaries live in en/ru/cs.ts,
// the active language in store/i18n.ts.

import { useCallback } from "react";
import { useI18nStore } from "../store/i18n";
import type { Lang } from "../store/i18n";
import { en } from "./en";
import { ru } from "./ru";
import { cs } from "./cs";

export type { Lang } from "../store/i18n";

export interface LanguageOption {
  code: Lang;
  label: string;
}

export const LANGUAGES: LanguageOption[] = [
  { code: "en", label: "English" },
  { code: "ru", label: "Русский" },
  { code: "cs", label: "Čeština" },
];

const dictionaries: Record<Lang, Record<string, string>> = { en, ru, cs };

export type TranslateParams = Record<string, string | number>;

/** Translate a key for a specific language (non-reactive). */
export function translate(lang: Lang, key: string, params?: TranslateParams): string {
  const dict = dictionaries[lang] ?? en;
  let str = dict[key] ?? en[key] ?? key;
  if (params) {
    for (const [k, v] of Object.entries(params)) {
      str = str.split(`{${k}}`).join(String(v));
    }
  }
  return str;
}

/** Translate using the currently active language (non-reactive getter). */
export function t(key: string, params?: TranslateParams): string {
  return translate(useI18nStore.getState().lang, key, params);
}

export interface I18nApi {
  lang: Lang;
  setLang: (lang: Lang) => void;
  t: (key: string, params?: TranslateParams) => string;
}

/** Reactive translation hook — re-renders the component when the language changes. */
export function useI18n(): I18nApi {
  const lang = useI18nStore((s) => s.lang);
  const setLang = useI18nStore((s) => s.setLang);
  const tFn = useCallback(
    (key: string, params?: TranslateParams) => translate(lang, key, params),
    [lang],
  );
  return { lang, setLang, t: tFn };
}
