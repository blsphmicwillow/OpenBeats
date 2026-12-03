import { useEffect, useLayoutEffect, useMemo, useState } from 'react';
import { useApp } from '../store';
import { APP_VERSION } from '../lib/version';
import type { WorkspaceTab } from '../model/types';
import { useT } from '../i18n/useT';
import { richText } from '../ui/richText';

interface Step {
  title: string;
  /** Paragraphs; **bold**, `code` and [[Key]] marks are rendered. */
  body: string[];
  bullets?: string[];
  target?: string;
  tab?: WorkspaceTab;
  needsBrowser?: boolean;
}

type T = (key: string, vars?: Record<string, string | number>) => string;

/** The tour, in order. Every string is a literal t() call so the translation coverage test sees it. */
export function tutorialSteps(t: T): Step[] {
  return [
    {
      title: t('Welcome to OpenBeats {version}', { version: APP_VERSION }),
      body: [
        t('OpenBeats is an open-source studio built around patterns: channels play in the rack, patterns hold the notes, the Playlist arranges them into a song and the Session view launches them live.'),
        t('A demo song is loaded. Press [[Space]] to hear it, then follow this tour. Help ▸ Tutorial replays it any time, and [[←]] / [[→]] move between steps.'),
      ],
      bullets: [
        t('Everything autosaves, and History keeps snapshots you can compare and restore.'),
        t('The desktop app plays through its own Rust audio engine and updates itself in the background.'),
      ],
    },
    {
      title: t('Transport, tempo and groove'),
      body: [
        t('**PAT / SONG** switches between looping the current pattern and playing the whole arrangement. Drag or scroll the tempo to change BPM, and turn **Swing** for a shuffled feel.'),
        t('**Loop** follows the loop bar in the Playlist, the metronome adds a click, and the master knob sets the final level.'),
      ],
      target: '[data-tour="transport"]',
    },
    {
      title: t('Recording'),
      body: [
        t('**Record** (or [[R]]) arms note recording from a MIDI keyboard or your computer keys; the 🎙 button next to it records audio from your input onto the Playlist.'),
        t('Press Play with either armed to start a take. Settings ▸ Audio adds a one or two bar **count-in** with a countdown beside Play. Every take is one undo step.'),
      ],
      target: '[data-tour="record"]',
    },
    {
      title: t('Browser and sample packs'),
      body: [
        t('The browser holds your imported packs above the built-in instruments. Click to audition without stopping the song, double-click to load a sample or add an instrument.'),
        t('**Import pack** takes a folder or a `.zip`, scans it and tags each sample (kick, snare, 808, vocal…). **Projects** opens your saved songs.'),
      ],
      target: '[data-tour="browser"]',
      needsBrowser: true,
    },
    {
      title: t('The Channel Rack'),
      body: [
        t('Each row is an instrument: almost thirty original synths and drum engines, or any sample. Click a name to hear it, **M** / **S** mute and solo, and the panel below edits the sound and its mixer route.'),
        t('Right-click a row to clone, transpose, relink or delete it. **+ Ch** adds a channel, and **Linked** adds one with its own Playlist track and mixer strip.'),
      ],
      target: '[data-tour="rack"]',
    },
    {
      title: t('Steps and velocity'),
      body: [
        t('Click a step to place a note and right-click to clear it. Steps and the piano roll are the same notes, so edits show up in both.'),
        t('**Graph** opens a velocity lane under the selected channel: drag across it to draw accents, Alt+click to reset a step.'),
      ],
      target: '[data-tour="steps"]',
    },
    {
      title: t('The Piano Roll'),
      body: [
        t('Click to draw, drag to move, drag an edge to resize. Shift+drag selects a box of notes; [[Ctrl]]+[[C]] / [[V]] / [[D]] copy, paste and duplicate, and arrows nudge or transpose.'),
        t('Pick a key and scale to shade its notes. **Tools** quantizes, humanizes, strums and arpeggiates; **stamp** turns each click into a chord, in key if you like; **Ghosts** shows the other channels.'),
      ],
      target: '[data-tour="pianoroll"]',
      tab: 'pianoroll',
    },
    {
      title: t('The Playlist'),
      body: [
        t('Double-click a lane to paint the selected pattern as a clip, then drag clips to arrange the song. Drop audio files here too.'),
        t('Right-click an audio clip to **Slice…** it at its transients, stretch or pitch it, clean it up, open the spectral editor or separate it into drums, bass, vocals and other.'),
      ],
      target: '[data-tour="playlist"]',
      tab: 'playlist',
    },
    {
      title: t('Session view'),
      body: [
        t('Session is a clip launcher: columns are Playlist tracks, rows are scenes. Put a pattern in a slot, click it, and it starts on the next bar, beat or 1/16.'),
        t('**▶** on a row launches a whole scene, ■ stops a track, and **Stop all clips** ends everything on the boundary. Use it to jam ideas before you arrange them.'),
      ],
      target: '[data-tour="session"]',
      tab: 'session',
    },
    {
      title: t('The Mixer'),
      body: [
        t('Every channel feeds an insert strip with fader, pan, mute, solo and an effect chain. Sends share one reverb across many strips, and routing refuses anything that would feed back.'),
        t('Set **duck from** to pump a strip from another one (kick → bass), group strips in folders, and freeze heavy strips to audio to save CPU.'),
      ],
      target: '[data-tour="mixer"]',
      tab: 'mixer',
    },
    {
      title: t('MIDI keyboards and controllers'),
      body: [
        t('Plug in a MIDI keyboard and it plays the selected channel with velocity and sustain. Settings ▸ Audio ▸ MIDI keyboard picks the device.'),
        t('Right-click a fader or knob and choose **Link to MIDI controller**, then move a hardware knob: that control follows it from then on.'),
      ],
      target: '[data-tour="mixer"]',
      tab: 'mixer',
    },
    {
      title: t('Master analyzer and reference'),
      body: [
        t('Click the master meter for a floating analyzer: spectrum, stereo field, LUFS loudness, peaks and phase correlation.'),
        t('Load a finished song as a **Reference**, match its loudness and flip **A / B** while the song plays to compare your mix honestly.'),
      ],
      target: '[data-tour="analyzer"]',
    },
    {
      title: t('Export, stems and interchange'),
      body: [
        t('**Bounce** renders WAV and FLAC in the app, or MP3, OGG and M4A with optional mastering. **Export stems** saves one WAV per mixer strip in a `.zip`.'),
        t('File ▸ Import / export moves songs through MIDI and imports Ableton Live and REAPER projects. **Save** writes a readable `.obeats` project.'),
      ],
      target: '[data-tour="bounce"]',
    },
    {
      title: t('Settings and updates'),
      body: [
        t('Settings holds audio devices, input, MIDI, appearance, themes, language, accessibility and every keyboard shortcut.'),
        t('Updates install themselves and never restart mid-session. The **Changelog** tab lists what arrived in this build.'),
      ],
      target: '[data-tour="settings"]',
    },
    {
      title: t('Plugins and help'),
      body: [
        t('**Plugins** opens the VST3 / CLAP library. [[F1]] opens the manual with every shortcut, and Help links to Discord and the bug tracker.'),
      ],
      target: '[data-tour="help"]',
    },
    {
      title: t('You are ready'),
      body: [
        t('Start from the demo or File ▸ New project. [[Ctrl]]+[[K]] opens the command palette, which finds any action by name.'),
        t('OpenBeats is GPL-3.0: read it, change it, share it. Now make something loud.'),
      ],
    },
  ];
}

export function Tutorial() {
  const t = useT();
  const stepIndex = useApp((s) => s.ui.tutorialStep);
  const browserOpen = useApp((s) => s.ui.browserOpen);
  const [rect, setRect] = useState<DOMRect | null>(null);

  // The browser panel is hidden on narrow screens, so drop its tour stops there.
  const steps = useMemo(() => tutorialSteps(t).filter((s) => !s.needsBrowser || window.innerWidth > 1020), [t]);
  const step = stepIndex === null ? null : steps[Math.min(stepIndex, steps.length - 1)];

  useEffect(() => {
    if (stepIndex === null || !step) return;
    const state = useApp.getState();
    if (step.needsBrowser && !state.ui.browserOpen) state.setUI({ browserOpen: true });
    if (step.tab) state.setUI({ tab: step.tab });
  }, [stepIndex, step]);

  useLayoutEffect(() => {
    if (!step) return;
    let frame = 0;
    const measure = () => {
      if (!step.target) {
        setRect(null);
        return;
      }
      const el = document.querySelector(step.target);
      setRect(el ? el.getBoundingClientRect() : null);
    };
    const timer = window.setTimeout(measure, 90);
    frame = requestAnimationFrame(measure);
    window.addEventListener('resize', measure);
    return () => {
      window.clearTimeout(timer);
      cancelAnimationFrame(frame);
      window.removeEventListener('resize', measure);
    };
  }, [step, browserOpen, stepIndex]);

  const finish = () => {
    useApp.getState().patchSettings({ tutorialDone: true });
    useApp.getState().setUI({ tutorialStep: null, tab: 'playlist' });
    useApp.getState().hint(t('Tour finished — Help ▸ Tutorial replays it any time.'));
  };

  const go = (delta: number) => {
    if (stepIndex === null) return;
    const next = stepIndex + delta;
    if (next < 0) return;
    if (next >= steps.length) finish();
    else useApp.getState().setUI({ tutorialStep: next });
  };

  useEffect(() => {
    if (stepIndex === null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        finish();
      } else if (e.key === 'ArrowRight' || e.key === 'Enter') {
        e.preventDefault();
        go(1);
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        go(-1);
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  if (!step || stepIndex === null) return null;

  const pad = 5;
  const tipWidth = Math.min(380, window.innerWidth - 24);
  const tipMax = Math.max(220, window.innerHeight - 24);
  let tipStyle: React.CSSProperties;
  if (rect) {
    const below = rect.bottom + 16;
    const above = rect.top - 16 - Math.min(320, tipMax);
    const top = below + 220 < window.innerHeight ? below : Math.max(12, above);
    const left = Math.min(Math.max(12, rect.left + rect.width / 2 - tipWidth / 2), window.innerWidth - tipWidth - 12);
    tipStyle = { top, left, width: tipWidth, maxHeight: tipMax };
  } else {
    tipStyle = {
      top: '50%',
      left: '50%',
      transform: 'translate(-50%, -50%)',
      width: tipWidth,
      maxHeight: tipMax,
    };
  }

  return (
    <>
      <div className="tour-backdrop" />
      {rect && (
        <div
          className="tour-spot"
          style={{
            left: rect.left - pad,
            top: rect.top - pad,
            width: rect.width + pad * 2,
            height: rect.height + pad * 2,
          }}
        />
      )}
      <div className="tour-tip" style={tipStyle} role="dialog" aria-live="polite">
        <h3>
          {step.title}
          <span className="step-count">
            {stepIndex + 1}/{steps.length}
          </span>
        </h3>
        {step.body.map((text) => (
          <p key={text}>{richText(text)}</p>
        ))}
        {step.bullets && (
          <ul>
            {step.bullets.map((text) => (
              <li key={text}>{richText(text)}</li>
            ))}
          </ul>
        )}
        <div className="tour-actions">
          <div className="tour-dots">
            {steps.map((_, i) => (
              <i key={i} className={i === stepIndex ? 'on' : ''} />
            ))}
          </div>
          {stepIndex > 0 && (
            <button className="btn ghost" onClick={() => go(-1)} title={t('Previous (←)')}>
              {t('Back')}
            </button>
          )}
          <button className="btn ghost" onClick={finish} title={t('Skip (Esc)')}>
            {t('Skip')}
          </button>
          <button className="btn primary" onClick={() => go(1)} title={t('Next (→ or Enter)')}>
            {stepIndex === steps.length - 1 ? t('Start making beats') : t('Next')}
          </button>
        </div>
      </div>
    </>
  );
}
