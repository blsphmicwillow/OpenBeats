import { useT } from '../i18n/useT';
import { useEffect, useMemo, useRef, useState } from 'react';
import { channelNotes, currentPattern, previewChannel, useApp } from '../store';
import { Knob } from '../ui/Knob';
import { IconPiano, IconPlus, IconTrash } from '../ui/icons';

const ROW_H = 15;
const LOW = 24;
const HIGH = 108;

const BLACK = new Set([1, 3, 6, 8, 10]);
import { detectKey } from '../lib/theory';
import { scrollAtEdges, type ScrollEdge } from '../lib/edgeScroll';
import { chordAtStep } from '../lib/chords';
import { CHORD_STAMPS, chordStamp, stampPitches } from '../model/chordStamp';
import { keepPlayheadVisible } from '../lib/playheadFollow';
import * as tools from '../model/noteTools';
import type { Groove, MenuItem, Note } from '../model/types';
import { applyGroove, grooveFromNotes, PRESET_GROOVES } from '../model/groove';

/** Note clipboard, kept across tab switches for the session. */
let noteClipboard: tools.NoteShape[] = [];
let dragSerial = 0;

const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
const SCALES: Record<string, number[]> = {
  Off: [],
  Minor: [0, 2, 3, 5, 7, 8, 10],
  Major: [0, 2, 4, 5, 7, 9, 11],
  Dorian: [0, 2, 3, 5, 7, 9, 10],
  Pentatonic: [0, 3, 5, 7, 10],
  Harmonic: [0, 2, 3, 5, 7, 8, 11],
};

type Drag =
  | { kind: 'move'; key: string; startX: number; startY: number; origin: Map<string, { start: number; pitch: number }> }
  | { kind: 'resize'; key: string; startX: number; origin: Map<string, number> }
  | { kind: 'velocity'; noteId: string; startY: number; origVel: number }
  | { kind: 'box'; startX: number; startY: number; additive: Set<string> };

export function PianoRoll() {
  const t = useT();
  const project = useApp((s) => s.project);
  const settings = useApp((s) => s.settings);
  const transport = useApp((s) => s.transport);
  const [zoom, setZoom] = useState(20);
  const [noteLen, setNoteLen] = useState(2);
  const [scale, setScale] = useState<keyof typeof SCALES>('Minor');
  const [root, setRoot] = useState(9); // A
  const [stampId, setStampId] = useState('off');
  const [selected, setSelected] = useState<Set<string>>(() => new Set());
  const [ghosts, setGhosts] = useState(false);
  const [box, setBox] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const keyRef = useRef<HTMLDivElement>(null);
  const scrollStart = useRef({ x: 0, y: 0 });
  const lastPointer = useRef({ x: 0, y: 0 });
  const edgeRef = useRef<ScrollEdge | null>(null);
  const [scrollEdge, setScrollEdge] = useState<ScrollEdge | null>(null);

  const {
    addNote,
    addNotes,
    updateNote,
    removeNote,
    applyNoteTool,
    updateChannel,
    transposeChannel,
    patchProject,
    openMenu,
    hint,
    pushHistory,
    patchSettings,
  } = useApp.getState();

  const channel = project.channels.find((c) => c.id === project.selectedChannel) ?? project.channels[0];
  const channelId = channel?.id ?? null;
  const pattern = currentPattern(project);
  const notes = channel ? channelNotes(project, channel.id) : [];
  const totalSteps = Math.max(16, (pattern?.bars ?? 1) * 16);
  const barSteps = project.beatsPerBar * 4;
  const width = totalSteps * zoom;
  const height = (HIGH - LOW + 1) * ROW_H;
  const snap = settings.snap || 0;
  const snapStep = (v: number) => (snap ? Math.round(v / snap) * snap : Math.round(v));
  const color = channel?.color ?? 'var(--accent)';
  const detectedKey = detectKey(project.patterns.flatMap((p) => Object.values(p.notes).flat()));
  const playheadChord = chordAtStep(notes, transport.step)?.name ?? null;

  // Keep the playhead in view during playback without hijacking manual scroll.
  useEffect(() => {
    if (transport.playing) keepPlayheadVisible(scrollRef.current, '.playhead-line', 56);
  }, [transport.step, transport.playing]);

  const inScale = (pitch: number) => {
    if (!scale || scale === 'Off') return false;
    const rel = ((pitch - root) % 12 + 12) % 12;
    return (SCALES[scale] ?? []).includes(rel);
  };

  // Remembers the scroll offset so edge auto-scroll keeps the note under the
  // pointer instead of letting it drift away with the grid.
  const startNoteDrag = (e: React.PointerEvent, next: Drag) => {
    const el = scrollRef.current;
    lastPointer.current = { x: e.clientX, y: e.clientY };
    scrollStart.current = { x: el?.scrollLeft ?? 0, y: el?.scrollTop ?? 0 };
    drag.current = next;
  };

  useEffect(() => {
    // One project commit per animation frame: the clone and engine sync are
    // heavier than the pointer events themselves.
    let frame = 0;
    let autoFrame = 0;

    const apply = () => {
      frame = 0;
      const d = drag.current;
      if (!d || !channelId) return;
      const state = useApp.getState();
      const el = scrollRef.current;
      // Auto-scrolling moves the grid under the pointer, so add the distance
      // scrolled since the drag started to the pointer position.
      const px = lastPointer.current.x + (el ? el.scrollLeft - scrollStart.current.x : 0);
      const py = lastPointer.current.y + (el ? el.scrollTop - scrollStart.current.y : 0);
      if (d.kind === 'move') {
        const steps = (px - d.startX) / zoom;
        const rows = Math.round((d.startY - py) / ROW_H);
        // Move every selected note by the same snapped offset as the grabbed one.
        const first = d.origin.values().next().value as { start: number; pitch: number };
        const delta = snapStep(first.start + steps) - first.start;
        const minStart = Math.min(...[...d.origin.values()].map((o) => o.start));
        const shift = Math.max(-minStart, delta);
        state.applyNoteTool(
          channelId,
          (list) =>
            list.map((n) => {
              const o = d.origin.get(n.id);
              return o ? { ...n, start: o.start + shift, pitch: Math.max(0, Math.min(127, o.pitch + rows)) } : n;
            }),
          d.key,
        );
      } else if (d.kind === 'resize') {
        const steps = (px - d.startX) / zoom;
        state.applyNoteTool(
          channelId,
          (list) =>
            list.map((n) => {
              const len = d.origin.get(n.id);
              return len === undefined ? n : { ...n, len: Math.max(0.25, snapStep(len + steps)) };
            }),
          d.key,
        );
      } else if (d.kind === 'box') {
        const grid = gridRef.current;
        if (!grid) return;
        const rect = grid.getBoundingClientRect();
        const x0 = d.startX;
        const y0 = d.startY;
        const x1 = lastPointer.current.x - rect.left;
        const y1 = lastPointer.current.y - rect.top;
        setBox({ x: Math.min(x0, x1), y: Math.min(y0, y1), w: Math.abs(x1 - x0), h: Math.abs(y1 - y0) });
        const inside = tools.notesInBox(channelNotes(state.project, channelId), {
          fromStep: x0 / zoom,
          toStep: x1 / zoom,
          lowPitch: HIGH - Math.floor(Math.max(y0, y1) / ROW_H),
          highPitch: HIGH - Math.floor(Math.min(y0, y1) / ROW_H),
        });
        setSelected(new Set([...d.additive, ...inside]));
      } else {
        const dy = d.startY - py;
        state.updateNote(channelId, d.noteId, { vel: Math.max(0.05, Math.min(1, d.origVel + dy / 60)) }, `note-vel:${d.noteId}`);
      }
    };

    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(apply);
    };

    const tick = () => {
      autoFrame = 0;
      const d = drag.current;
      const el = scrollRef.current;
      if (!d || !el || d.kind === 'velocity' || d.kind === 'box') {
        if (edgeRef.current !== null) {
          edgeRef.current = null;
          setScrollEdge(null);
        }
        return;
      }
      const { dx, dy, edge } = scrollAtEdges(el, lastPointer.current.x, lastPointer.current.y, { zone: 56 });
      if (edge !== edgeRef.current) {
        edgeRef.current = edge;
        setScrollEdge(edge);
      }
      if (dx || dy) schedule();
      // Keep looping while the drag lives, even if the pointer stops moving.
      autoFrame = requestAnimationFrame(tick);
    };

    const move = (e: PointerEvent) => {
      if (!drag.current) return;
      lastPointer.current = { x: e.clientX, y: e.clientY };
      schedule();
      if (!autoFrame) autoFrame = requestAnimationFrame(tick);
    };

    const finish = () => {
      if (frame) {
        cancelAnimationFrame(frame);
        apply();
      }
      if (autoFrame) cancelAnimationFrame(autoFrame);
      autoFrame = 0;
      drag.current = null;
      edgeRef.current = null;
      setScrollEdge(null);
      setBox(null);
    };

    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', finish);
    window.addEventListener('pointercancel', finish);
    return () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', finish);
      window.removeEventListener('pointercancel', finish);
      if (frame) cancelAnimationFrame(frame);
      if (autoFrame) cancelAnimationFrame(autoFrame);
    };
  }, [zoom, snap, channelId]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el || !channel) return;
    const row = (HIGH - channel.root) * ROW_H;
    el.scrollTop = Math.max(0, row - el.clientHeight / 2);
  }, [channel?.id]);

  const rows = useMemo(() => Array.from({ length: HIGH - LOW + 1 }, (_, i) => HIGH - i), []);

  // Drop selected ids whose notes no longer exist (undo, channel switch).
  useEffect(() => {
    setSelected((current) => {
      const live = new Set(notes.map((n) => n.id));
      const kept = [...current].filter((id) => live.has(id));
      return kept.length === current.size ? current : new Set(kept);
    });
  }, [notes]);

  useEffect(() => setSelected(new Set()), [channelId, project.currentPattern]);

  /** The notes a tool acts on: the selection, or every note when nothing is selected. */
  const targets = (): Set<string> => {
    const list = channelId ? channelNotes(useApp.getState().project, channelId) : [];
    const live = [...selected].filter((id) => list.some((n) => n.id === id));
    return new Set(live.length ? live : list.map((n) => n.id));
  };

  const run = (transform: (list: Note[], ids: Set<string>) => Note[], label: string) => {
    if (!channelId) return;
    const ids = targets();
    if (!ids.size) return;
    applyNoteTool(channelId, (list) => transform(list, ids));
    hint(label);
  };

  const runAndSelect = (transform: (list: Note[]) => { notes: Note[]; ids: Set<string> }) => {
    if (!channelId) return;
    let ids = new Set<string>();
    applyNoteTool(channelId, (list) => {
      const out = transform(list);
      ids = out.ids;
      return out.notes;
    });
    setSelected(ids);
  };

  const grid = snap || 1;
  const copySelection = () => {
    if (!channelId || !selected.size) return false;
    noteClipboard = tools.copyNotes(channelNotes(useApp.getState().project, channelId), selected);
    hint(t('Notes copied'));
    return true;
  };
  const deleteSelection = () => {
    if (!channelId || !selected.size) return;
    const ids = new Set(selected);
    applyNoteTool(channelId, (list) => list.filter((n) => !ids.has(n.id)));
    setSelected(new Set());
  };
  const paste = () => {
    if (!channelId || !noteClipboard.length) return;
    const state = useApp.getState();
    const list = channelNotes(state.project, channelId);
    const picked = list.filter((n) => selected.has(n.id));
    const at = state.transport.playing || !picked.length
      ? snapStep(state.transport.step)
      : Math.max(...picked.map((n) => n.start + n.len));
    runAndSelect((current) => tools.pasteNotes(current, noteClipboard, at));
  };

  const grooveItems = (): MenuItem[] => {
    const state = useApp.getState();
    const own = state.project.grooves ?? [];
    const label = (g: Groove) => (g.id.startsWith('preset:') ? t(g.name) : g.name);
    const applyItems = (g: Groove): MenuItem[] => [
      { label: t('Apply (100%)'), onClick: () => run((l, ids) => applyGroove(l, ids, g, 1), t('Groove applied')) },
      { label: t('Apply (50%)'), onClick: () => run((l, ids) => applyGroove(l, ids, g, 0.5), t('Groove applied')) },
      { label: t('Apply to the whole pattern'), onClick: () => useApp.getState().applyGrooveToPattern(g, 1) },
      ...(g.id.startsWith('preset:')
        ? []
        : [{ separator: true } as MenuItem, { label: t('Remove groove'), danger: true, onClick: () => useApp.getState().removeGroove(g.id) }]),
    ];
    const picked = notes.filter((n) => selected.has(n.id));
    return [
      ...PRESET_GROOVES.map((g) => ({ label: label(g), submenu: applyItems(g) })),
      ...(own.length ? [{ separator: true } as MenuItem] : []),
      ...own.map((g) => ({ label: label(g), submenu: applyItems(g) })),
      { separator: true },
      {
        label: t('Extract groove from selected notes'),
        disabled: picked.length < 2,
        onClick: () => {
          const g = grooveFromNotes(picked, t('Groove {n}', { n: own.length + 1 }));
          if (g) useApp.getState().saveGroove(g);
        },
      },
    ];
  };

  const toolItems = (): MenuItem[] => {
    const intervals = SCALES[scale] ?? [];
    return [
      {
        label: t('Quantize'),
        submenu: [
          { label: t('Quantize starts (100%)'), onClick: () => run((l, ids) => tools.quantize(l, ids, grid, 1), t('Notes quantized')) },
          { label: t('Quantize starts (50%)'), onClick: () => run((l, ids) => tools.quantize(l, ids, grid, 0.5), t('Notes quantized')) },
        ],
      },
      {
        label: t('Humanize'),
        onClick: () => run((l, ids) => tools.humanize(l, ids, { timing: 0.15, velocity: 0.1 }), t('Notes humanized')),
      },
      { label: t('Groove'), submenu: grooveItems() },
      { label: t('Legato'), onClick: () => run(tools.legato, t('Legato applied')) },
      { label: t('Chop'), onClick: () => run((l, ids) => tools.chopNotes(l, ids, grid), t('Notes chopped')) },
      { label: t('Glue'), onClick: () => run(tools.glueNotes, t('Notes glued')) },
      { separator: true },
      { label: t('Strum'), onClick: () => run((l, ids) => tools.strum(l, ids, 0.25), t('Chords strummed')) },
      {
        label: t('Arpeggiate'),
        submenu: [
          { label: t('Up'), onClick: () => run((l, ids) => tools.arpeggiate(l, ids, 'up', 1), t('Chords arpeggiated')) },
          { label: t('Down'), onClick: () => run((l, ids) => tools.arpeggiate(l, ids, 'down', 1), t('Chords arpeggiated')) },
          { label: t('Up and down'), onClick: () => run((l, ids) => tools.arpeggiate(l, ids, 'updown', 1), t('Chords arpeggiated')) },
        ],
      },
      { separator: true },
      { label: t('Flip horizontally'), onClick: () => run(tools.flipTime, t('Notes flipped')) },
      { label: t('Flip vertically'), onClick: () => run(tools.flipPitch, t('Notes flipped')) },
      {
        label: t('Velocity ramp'),
        submenu: [
          { label: t('Soft to loud'), onClick: () => run((l, ids) => tools.velocityRamp(l, ids, 0.3, 1), t('Velocity ramp applied')) },
          { label: t('Loud to soft'), onClick: () => run((l, ids) => tools.velocityRamp(l, ids, 1, 0.3), t('Velocity ramp applied')) },
        ],
      },
      {
        label: t('Snap to scale'),
        disabled: !intervals.length,
        onClick: () => run((l, ids) => tools.snapToScale(l, ids, root, intervals), t('Notes moved into the scale')),
      },
      { separator: true },
      { label: t('Select all'), shortcut: 'Ctrl+A', onClick: () => setSelected(new Set(notes.map((n) => n.id))) },
      { label: t('Duplicate'), shortcut: 'Ctrl+D', disabled: !selected.size, onClick: () => runAndSelect((l) => tools.duplicateNotes(l, selected)) },
      { label: t('Copy'), shortcut: 'Ctrl+C', disabled: !selected.size, onClick: () => copySelection() },
      { label: t('Paste'), shortcut: 'Ctrl+V', disabled: !noteClipboard.length, onClick: paste },
      { label: t('Delete selected notes'), danger: true, disabled: !selected.size, onClick: deleteSelection },
    ];
  };

  // Piano roll shortcuts. Capture phase, so Ctrl+D duplicates notes (not the
  // pattern) while notes are selected; everything else falls through.
  const keyActions = useRef<(e: KeyboardEvent) => boolean>(() => false);
  keyActions.current = (e: KeyboardEvent) => {
    if (!channelId) return false;
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (mod && key === 'a') {
      setSelected(new Set(notes.map((n) => n.id)));
      return true;
    }
    if (mod && key === 'v' && noteClipboard.length) {
      paste();
      return true;
    }
    if (!selected.size) return false;
    if (key === 'escape') {
      setSelected(new Set());
      return true;
    }
    if (key === 'delete' || key === 'backspace') {
      deleteSelection();
      return true;
    }
    if (mod && key === 'c') return copySelection();
    if (mod && key === 'x') {
      copySelection();
      deleteSelection();
      return true;
    }
    if (mod && key === 'd') {
      runAndSelect((l) => tools.duplicateNotes(l, selected));
      return true;
    }
    if (!mod && !e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      const semis = (e.key === 'ArrowUp' ? 1 : -1) * (e.shiftKey ? 12 : 1);
      applyNoteTool(channelId, (l) => tools.transposeNotes(l, selected, semis), 'pr-key-transpose');
      return true;
    }
    if (!mod && !e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      applyNoteTool(channelId, (l) => tools.nudgeNotes(l, selected, (e.key === 'ArrowLeft' ? -1 : 1) * grid), 'pr-key-nudge');
      return true;
    }
    return false;
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT' || target.isContentEditable)) return;
      const ui = useApp.getState().ui;
      if (ui.settingsOpen || ui.aboutOpen || ui.learnOpen || ui.tutorialStep !== null || ui.paletteOpen) return;
      if (keyActions.current(e)) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, []);

  const noteMenu = (e: React.MouseEvent, noteId: string) => {
    e.preventDefault();
    e.stopPropagation();
    if (!channel) return;
    if (!selected.has(noteId)) setSelected(new Set([noteId]));
    openMenu(e.clientX, e.clientY, [
      { label: t('Delete note'), danger: true, onClick: () => (selected.has(noteId) ? deleteSelection() : removeNote(channel.id, noteId)) },
      { separator: true },
      ...toolItems(),
      { separator: true },
      { label: t('Transpose channel +1'), onClick: () => transposeChannel(channel.id, 1) },
      { label: t('Transpose channel −1'), onClick: () => transposeChannel(channel.id, -1) },
    ]);
  };

  const ghostNotes = useMemo(() => {
    if (!ghosts || !pattern) return [];
    return project.channels
      .filter((c) => c.id !== channelId)
      .flatMap((c) => (pattern.notes[c.id] ?? []).map((n) => ({ ...n, color: c.color, key: `${c.id}:${n.id}` })));
  }, [ghosts, pattern, project.channels, channelId]);

  if (!channel) {
    return <div className="empty-state">{t('Add a channel to start writing notes.')}</div>;
  }

  return (
    <div className="pianoroll" data-tour="pianoroll">
      <div className="toolbar">
        <span className="tb-group">
          <span className="lbl">channel</span>
          <select
            className="mini-select"
            value={channel.id}
            onChange={(e) => patchProject((p) => { p.selectedChannel = e.target.value; }, { history: false })}
          >
            {project.channels.map((c, i) => (
              <option key={c.id} value={c.id}>
                {i + 1}. {c.name}
              </option>
            ))}
          </select>
        </span>
        <span className="tb-group">
          <span className="lbl">length</span>
          <select className="mini-select" value={noteLen} onChange={(e) => setNoteLen(Number(e.target.value))}>
            <option value={0.5}>1/32</option>
            <option value={1}>1/16</option>
            <option value={2}>1/8</option>
            <option value={4}>1/4</option>
            <option value={8}>1/2</option>
            <option value={16}>1 bar</option>
          </select>
        </span>
        <span className="tb-group">
          <span className="lbl">snap</span>
          <select className="mini-select" value={String(settings.snap)} onChange={(e) => patchSettings({ snap: Number(e.target.value) })}>
            <option value="1">1/16</option>
            <option value="0.5">1/32</option>
            <option value="0.25">1/64</option>
            <option value="0">{t('Off')}</option>
          </select>
        </span>
        <div className="sep" />
        <span className="tb-group">
          <span className="lbl">key</span>
          <select className="mini-select" value={root} onChange={(e) => setRoot(Number(e.target.value))}>
            {NOTE_NAMES.map((n, i) => (
              <option key={n} value={i}>
                {n}
              </option>
            ))}
          </select>
        </span>
        <select className="mini-select" value={scale} onChange={(e) => setScale(e.target.value as keyof typeof SCALES)}>
          {Object.keys(SCALES).map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
        <span className="tb-group" title={t('Each click places this chord on the clicked note. "In key" stamps follow the key and scale.')}>
          <span className="lbl">{t('stamp')}</span>
          <select
            className="mini-select"
            aria-label={t('Chord stamp')}
            value={stampId}
            onChange={(e) => {
              setStampId(e.target.value);
              if (e.target.value !== 'off') hint(t('Click the grid to stamp a {chord} chord.', { chord: t(chordStamp(e.target.value).name) }));
            }}
          >
            {CHORD_STAMPS.map((stamp) => (
              <option key={stamp.id} value={stamp.id}>
                {t(stamp.name)}
              </option>
            ))}
          </select>
        </span>
        <span className="chip" title="Estimated key across every pattern and channel">
          {detectedKey ?? 'no notes'}
        </span>
        <span className="chip" title="Chord sounding at the playhead">
          {playheadChord ?? '—'}
        </span>
        <div className="sep" />
        <button
          className="tbtn small"
          title={t('Snap notes to the grid (the selection, or every note)')}
          onClick={() => run((l, ids) => tools.quantize(l, ids, grid, 1), t('Notes quantized'))}
        >
          {t('Quantize')}
        </button>
        <button
          className="tbtn small"
          aria-haspopup="menu"
          title={t('Note tools for the selection, or every note')}
          onClick={(e) => {
            const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
            openMenu(r.left, r.bottom + 2, toolItems());
          }}
        >
          {t('Tools')} ▾
        </button>
        <button
          className={`tbtn small ${ghosts ? 'active' : ''}`}
          aria-pressed={ghosts}
          title={t("Show other channels' notes in this pattern")}
          onClick={() => setGhosts((v) => !v)}
        >
          {t('Ghosts')}
        </button>
        <button className="tbtn small" onClick={() => transposeChannel(channel.id, 1)} title="Transpose +1 semitone">
          +1
        </button>
        <button className="tbtn small" onClick={() => transposeChannel(channel.id, -1)} title="Transpose −1 semitone">
          −1
        </button>
        <button
          className="tbtn small"
          onClick={() => {
            pushHistory();
            patchProject((p) => {
              const pat = currentPattern(p);
              if (pat) pat.notes[channel.id] = [];
            });
          }}
          title="Clear this channel's notes"
        >
          <IconTrash size={10} />
        </button>
        <div className="spacer" />
        <Knob
          value={channel.gain}
          min={0}
          max={1.3}
          onChange={(v) => updateChannel(channel.id, { gain: v }, `pr-gain:${channel.id}`)}
          onGestureStart={() => pushHistory(`pr-gain:${channel.id}`)}
          label="Level"
          size={26}
          format={(v) => `${Math.round(v * 100)}%`}
          color={channel.color}
        />
        <span className="tiny-note">
          {notes.length} notes{selected.size ? ` · ${selected.size} ${t('selected')}` : ''}
        </span>
      </div>

      <div className={`pr-scroll ${scrollEdge ? `auto-${scrollEdge}` : ''}`} ref={scrollRef}>
        <div className="pr-inner" style={{ display: 'flex', width: 70 + width, height }}>
          <div className="pr-keys" ref={keyRef} style={{ height }}>
            {rows.map((pitch) => {
              const black = BLACK.has(pitch % 12);
              const active = notes.some((n) => n.pitch === pitch);
              return (
                <div
                  key={pitch}
                  className={`pr-key ${black ? 'black' : ''} ${active ? 'active' : ''}`}
                  style={{ height: ROW_H }}
                  onPointerDown={() => previewChannel({ ...channel, root: pitch })}
                  title={`${NOTE_NAMES[pitch % 12]}${Math.floor(pitch / 12) - 1}`}
                >
                  {pitch % 12 === 0 ? `C${Math.floor(pitch / 12) - 1}` : ''}
                </div>
              );
            })}
          </div>

          <div
            className="pr-grid"
            ref={gridRef}
            style={{ width, height, background: 'color-mix(in srgb, var(--bg) 55%, var(--panel))' }}
            onPointerDown={(e) => {
              if (e.button !== 0) return;
              if (e.target !== e.currentTarget && !(e.target as HTMLElement).classList.contains('pr-row')) return;
              const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
              if (e.shiftKey) {
                // Shift+drag on empty grid draws a selection box.
                lastPointer.current = { x: e.clientX, y: e.clientY };
                drag.current = {
                  kind: 'box',
                  startX: e.clientX - rect.left,
                  startY: e.clientY - rect.top,
                  additive: e.ctrlKey || e.metaKey ? new Set(selected) : new Set(),
                };
                setBox({ x: e.clientX - rect.left, y: e.clientY - rect.top, w: 0, h: 0 });
                return;
              }
              if (selected.size) {
                // First click on empty grid only clears the selection.
                setSelected(new Set());
                return;
              }
              const step = Math.max(0, snapStep((e.clientX - rect.left) / zoom));
              const pitch = HIGH - Math.floor((e.clientY - rect.top) / ROW_H);
              const stamp = chordStamp(stampId);
              if (stamp.id === 'off') {
                addNote(channel.id, { pitch, start: step, len: noteLen, vel: 0.85 });
                previewChannel({ ...channel, root: pitch });
              } else {
                const pitches = stampPitches(stamp, pitch, root, SCALES[scale] ?? []);
                addNotes(channel.id, pitches.map((p) => ({ pitch: p, start: step, len: noteLen, vel: 0.85 })));
                pitches.forEach((p) => previewChannel({ ...channel, root: p }));
              }
            }}
            onContextMenu={(e) => e.preventDefault()}
          >
            {rows.map((pitch) => (
              <div
                key={pitch}
                className={`pr-row ${BLACK.has(pitch % 12) ? 'black' : ''} ${inScale(pitch) ? 'in-scale' : ''}`}
                style={{ top: (HIGH - pitch) * ROW_H, height: ROW_H }}
              />
            ))}
            {Array.from({ length: Math.floor(totalSteps / 4) + 1 }, (_, i) => (
              <div
                key={`l${i}`}
                className={`pr-vline ${i * 4 % barSteps === 0 ? 'bar' : i % 4 === 0 ? 'beat' : ''}`}
                style={{ left: i * 4 * zoom }}
              />
            ))}
            {ghostNotes.map((note) => (
              <div
                key={note.key}
                className="pr-note ghost"
                aria-hidden="true"
                style={{
                  left: note.start * zoom,
                  top: (HIGH - note.pitch) * ROW_H + 1,
                  width: Math.max(5, note.len * zoom),
                  height: ROW_H - 2,
                  ['--note-color' as string]: note.color,
                }}
              />
            ))}
            {notes.map((note) => (
              <div
                key={note.id}
                className={`pr-note ${selected.has(note.id) ? 'selected' : ''}`}
                style={{
                  left: note.start * zoom,
                  top: (HIGH - note.pitch) * ROW_H + 1,
                  width: Math.max(5, note.len * zoom),
                  height: ROW_H - 2,
                  ['--note-color' as string]: color,
                  opacity: 0.45 + note.vel * 0.55,
                }}
                title={`${NOTE_NAMES[note.pitch % 12]}${Math.floor(note.pitch / 12) - 1} · vel ${Math.round(note.vel * 100)}%`}
                onPointerDown={(e) => {
                  if (e.button !== 0) return;
                  e.stopPropagation();
                  if (e.shiftKey) {
                    // Shift+click toggles the note in the selection.
                    setSelected((current) => {
                      const next = new Set(current);
                      if (next.has(note.id)) next.delete(note.id);
                      else next.add(note.id);
                      return next;
                    });
                    return;
                  }
                  const group = selected.has(note.id) ? selected : new Set([note.id]);
                  if (!selected.has(note.id)) setSelected(group);
                  const origin = new Map<string, { start: number; pitch: number }>([[note.id, { start: note.start, pitch: note.pitch }]]);
                  for (const n of notes) if (group.has(n.id)) origin.set(n.id, { start: n.start, pitch: n.pitch });
                  startNoteDrag(e, { kind: 'move', key: `note-move:${(dragSerial += 1)}`, startX: e.clientX, startY: e.clientY, origin });
                }}
                onDoubleClick={(e) => {
                  e.stopPropagation();
                  removeNote(channel.id, note.id);
                }}
                onContextMenu={(e) => noteMenu(e, note.id)}
              >
                <span>{note.len >= 2 ? NOTE_NAMES[note.pitch % 12] : ''}</span>
                <div
                  className="note-resize"
                  onPointerDown={(e) => {
                    e.stopPropagation();
                    const group = selected.has(note.id) ? selected : new Set([note.id]);
                    const origin = new Map(notes.filter((n) => group.has(n.id)).map((n) => [n.id, n.len]));
                    startNoteDrag(e, { kind: 'resize', key: `note-len:${(dragSerial += 1)}`, startX: e.clientX, origin });
                  }}
                />
              </div>
            ))}
            {box && (
              <div className="pr-box" style={{ left: box.x, top: box.y, width: box.w, height: box.h }} aria-hidden="true" />
            )}
            <div
              className="playhead-line"
              style={{ left: (transport.step % totalSteps) * zoom, zIndex: 3 }}
            />
          </div>
        </div>
      </div>

      <div className="vel-lane">
        <div className="vel-label">
          Velocity
          <div className="tiny-note" style={{ marginTop: 4 }}>
            drag bars
          </div>
        </div>
        <div className="vel-grid">
          {notes.map((note) => (
            <div
              key={note.id}
              className="vel-bar"
              style={{ left: note.start * zoom, height: `${Math.max(4, note.vel * 60)}px` }}
              title={`Velocity ${Math.round(note.vel * 100)}%`}
              onPointerDown={(e) => {
                e.stopPropagation();
                pushHistory();
                startNoteDrag(e, { kind: 'velocity', noteId: note.id, startY: e.clientY, origVel: note.vel });
              }}
            />
          ))}
        </div>
      </div>

      <div className="tiny-note" style={{ padding: '3px 8px', borderTop: '1px solid var(--border)', display: 'flex', gap: 12 }}>
        <span><IconPiano size={10} /> click empty grid to draw · double-click a note to delete</span>
        <span><IconPlus size={10} /> drag note body to move, right edge to resize</span>
        <span>{t('Shift+drag to select · Shift+click to add · Ctrl+C/V/D · arrows move')}</span>
        <span style={{ marginLeft: 'auto' }}>snap {snap || 'off'} · {pattern?.name}</span>
      </div>
    </div>
  );
}
