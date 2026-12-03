import type React from 'react';
import { useT } from '../i18n/useT';
import { linkFor, linkLabel, sameTarget, type MidiTarget } from '../model/midiLearn';
import { useApp } from '../store';

/**
 * Right-click MIDI learn for a knob or fader. Returns props to spread on the
 * control's root, or nothing when the control has no MIDI target.
 */
export function useMidiLearn(target: MidiTarget | undefined): {
  className: string;
  title: string;
  onContextMenu?: (e: React.MouseEvent) => void;
} {
  const t = useT();
  const learning = useApp((s) => s.ui.midiLearn);
  const link = useApp((s) => (target ? linkFor(s.project.midiLinks, target) : undefined));
  if (!target) return { className: '', title: '' };
  const waiting = Boolean(learning && sameTarget(learning, target));
  return {
    className: waiting ? 'midi-learning' : link ? 'midi-linked' : '',
    title: waiting ? ` · ${t('waiting for a MIDI controller')}` : link ? ` · ${linkLabel(link)}` : '',
    onContextMenu: (e) => {
      e.preventDefault();
      e.stopPropagation();
      const { openMenu, learnMidi, unlinkMidi } = useApp.getState();
      openMenu(e.clientX, e.clientY, [
        waiting
          ? { label: t('Cancel MIDI learn'), onClick: () => learnMidi(null) }
          : { label: t('Link to MIDI controller'), onClick: () => learnMidi(target) },
        ...(link
          ? [{ label: t('Remove MIDI link ({link})', { link: linkLabel(link) }), danger: true, onClick: () => unlinkMidi(target) }]
          : []),
      ]);
    },
  };
}
