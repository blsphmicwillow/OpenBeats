import { DEFAULT_LANGUAGE, type LanguageCode } from './languages';
import { DICTIONARIES } from './locales';

export function translate(
  language: LanguageCode,
  key: string,
  vars?: Record<string, string | number>,
): string {
  const text = DICTIONARIES[language]?.[key] ?? DICTIONARIES[DEFAULT_LANGUAGE][key] ?? key;
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in vars ? String(vars[name]) : match,
  );
}
