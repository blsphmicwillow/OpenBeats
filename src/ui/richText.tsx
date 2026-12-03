import type { ReactNode } from 'react';

/**
 * Renders the three inline marks used by notes and the tour:
 * **bold**, `code` and [[Key]] (a keycap). Everything else is plain text,
 * so translators can move the marks around freely.
 */
export function richText(text: string): ReactNode[] {
  return text
    .split(/(\*\*[^*]+\*\*|`[^`]+`|\[\[[^\]]+\]\])/g)
    .filter(Boolean)
    .map((part, i) => {
      if (part.startsWith('**') && part.endsWith('**') && part.length > 4) return <b key={i}>{part.slice(2, -2)}</b>;
      if (part.startsWith('`') && part.endsWith('`') && part.length > 2) return <code key={i} className="code">{part.slice(1, -1)}</code>;
      if (part.startsWith('[[') && part.endsWith(']]') && part.length > 4) return <span key={i} className="kbd">{part.slice(2, -2)}</span>;
      return part;
    });
}
