import type { LanguageCode } from '../languages';
import { de } from './de';
import { es } from './es';
import { fr } from './fr';
import { it } from './it';
import { ja } from './ja';
import { nl } from './nl';
import { pl } from './pl';
import { ptBR } from './pt-BR';
import { zhCN } from './zh-CN';

/** Keys are the English source strings, so a missing translation falls back to English. */
export const DICTIONARIES: Record<LanguageCode, Record<string, string>> = {
  en: {},
  es,
  fr,
  de,
  it,
  'pt-BR': ptBR,
  nl,
  pl,
  ja,
  'zh-CN': zhCN,
};
