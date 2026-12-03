import { useT } from '../i18n/useT';
import { useState } from 'react';
import { channelNotes, currentPattern, previewChannel, useApp } from '../store';
import { Knob } from '../ui/Knob';
import { Meter } from '../ui/Meter';
import { StepGraph } from './StepGraph';
import { IconGear, IconPiano, IconPlus } from '../ui/icons';
import { PRESETS } from '../model/defaults';
import { frozenChannelIds } from '../model/freeze';
import type { Channel, MenuItem, Note, PresetId } from '../model/types';
import {
  CHANCE_PRESETS,
  CONDITION_PRESETS,
  noteChance,
  noteCondition,
  noteRatchet,
  stepLogicLabel,
} from '../model/stepLogic';

const RATCHETS = [1, 2, 3, 4, 6, 8];

export function ChannelRack() {
  const t = useT();
  const project = useApp((s) => s.project);
  const transport = useApp((s) => s.transport);
  const ui = useApp((s) => s.ui);
  const [editing, setEditing] = useState<string | null>(null);
  const [draftName, setDraftName] = useState('');
  const [settingsOpen, setSettingsOpen] = useState(true);

  const {
    toggleStep,
    updateChannel,
    removeChannel,
    duplicateChannel,
    selectChannel,
    setUI,
    openMenu,
    addChannel,
    addLinkedChannel,
    relinkChannel,
    clearChannelSteps,
    transposeChannel,
    selectPattern,
    setPatternBars,
    addPattern,
    duplicatePattern,
    removePattern,
    hint,
    pushHistory,
  } = useApp.getState();

  const pattern = currentPattern(project);
  const totalSteps = Math.max(16, (pattern?.bars ?? 1) * 16);
  const playStep = transport.playing ? transport.step % totalSteps : -1;
  const anySolo = project.channels.some((c) => c.solo);
  const frozenChannels = frozenChannelIds(project, transport.songMode);
  const selected = project.channels.find((c) => c.id === project.selectedChannel) ?? project.channels[0];

  const presetMenuItems = (linked: boolean) =>
    PRESETS.filter((p) => p.id !== 'sample').map((preset) => ({
      label: `${preset.name}  ·  ${preset.category}`,
      onClick: () => (linked ? addLinkedChannel(preset.id as PresetId) : addChannel(preset.id as PresetId)),
    }));

  const addMenu = (e: React.MouseEvent) => {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    openMenu(rect.left, rect.bottom + 3, presetMenuItems(false));
  };

  const linkedMenu = (e: React.MouseEvent) => {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    openMenu(rect.left, rect.bottom + 3, presetMenuItems(true));
  };

  /**
   * Right-click on a step: chance, ratchet and trig condition for a lit
   * step; for an empty one, only the channel-wide actions.
   */
  const stepMenu = (e: React.MouseEvent, channel: Channel, step: number, note: Note | undefined) => {
    e.preventDefault();
    e.stopPropagation();
    const { setStepLogic, rerollChance } = useApp.getState();
    const items: MenuItem[] = [];
    if (note) {
      const chance = noteChance(note);
      const ratchet = noteRatchet(note);
      const cond = noteCondition(note);
      items.push(
        {
          label: `${t('Chance')}: ${Math.round(chance * 100)}%`,
          submenu: CHANCE_PRESETS.map((value) => ({
            label: `${Math.round(value * 100)}%`,
            checked: Math.abs(chance - value) < 0.001,
            onClick: () => setStepLogic(channel.id, step, { chance: value }),
          })),
        },
        {
          label: `${t('Ratchet')}: ×${ratchet}`,
          submenu: RATCHETS.map((value) => ({
            label: value === 1 ? t('Off') : `×${value}`,
            checked: ratchet === value,
            onClick: () => setStepLogic(channel.id, step, { ratchet: value }),
          })),
        },
        {
          label: `${t('Condition')}: ${cond ? `${cond.n}:${cond.of}` : t('Always')}`,
          submenu: [
            { label: t('Always'), checked: !cond, onClick: () => setStepLogic(channel.id, step, { cond: undefined }) },
            { separator: true },
            ...CONDITION_PRESETS.map((value) => ({
              label: t('Loop {n} of {of}', { n: value.n, of: value.of }),
              checked: cond?.n === value.n && cond?.of === value.of,
              onClick: () => setStepLogic(channel.id, step, { cond: value }),
            })),
          ],
        },
        {
          label: t('Reset step'),
          disabled: !stepLogicLabel(note),
          onClick: () => setStepLogic(channel.id, step, { chance: 1, ratchet: 1, cond: undefined }),
        },
        { separator: true },
      );
    }
    items.push(
      { label: t('Re-roll chance steps'), onClick: () => rerollChance() },
      { label: t('Clear notes in this pattern'), danger: true, onClick: () => clearChannelSteps(channel.id) },
    );
    openMenu(e.clientX, e.clientY, items);
  };

  const rowMenu = (e: React.MouseEvent, channel: Channel) => {
    e.preventDefault();
    openMenu(e.clientX, e.clientY, [
      {
        label: t('Rename channel'),
        onClick: () => {
          selectChannel(channel.id);
          setEditing(channel.id);
          setDraftName(channel.name);
        },
      },
      {
        label: t('Open in piano roll'),
        shortcut: 'F7',
        onClick: () => {
          selectChannel(channel.id);
          setUI({ tab: 'pianoroll' });
        },
      },
      { label: t('Clone channel'), onClick: () => duplicateChannel(channel.id) },
      { label: t('Relink to new track + mixer strip'), onClick: () => relinkChannel(channel.id) },
      { separator: true },
      { label: t('Clear notes in this pattern'), onClick: () => clearChannelSteps(channel.id) },
      { label: t('Transpose +1 semitone'), onClick: () => transposeChannel(channel.id, 1) },
      { label: t('Transpose −1 semitone'), onClick: () => transposeChannel(channel.id, -1) },
      { separator: true },
      {
        label: channel.unloaded ? 'Load instrument' : 'Unload instrument (save CPU)',
        onClick: () => updateChannel(channel.id, { unloaded: !channel.unloaded }),
      },
      { label: t('Reset levels'), onClick: () => updateChannel(channel.id, { gain: 0.8, pan: 0 }) },
      { separator: true },
      { label: t('Delete channel'), danger: true, onClick: () => removeChannel(channel.id) },
    ]);
  };

  const audition = (channel: Channel) => {
    [0, 4, 7, 12].forEach((offset, i) => {
      window.setTimeout(() => previewChannel({ ...channel, root: channel.root + offset }), i * 140);
    });
    hint(`Auditioning “${channel.name}”.`);
  };

  return (
    <div className="rack" data-tour="rack" style={{ width: `min(${ui.rackWidth}px, 48vw)` }} role="region" aria-label={t('Channel rack')}>
      <div className="rack-head">
        <span className="rack-title">
          <IconGear size={12} /> Rack
        </span>
        <select
          className="mini-select"
          value={project.currentPattern}
          onChange={(e) => selectPattern(e.target.value)}
          title={t('Pattern being edited')}
          aria-label={t('Pattern being edited')}
        >
          {project.patterns.map((p, i) => (
            <option key={p.id} value={p.id}>
              {i + 1}. {p.name}
            </option>
          ))}
        </select>
        <select
          className="mini-select"
          value={pattern?.bars ?? 2}
          onChange={(e) => pattern && setPatternBars(pattern.id, Number(e.target.value))}
          title={t('Pattern length in bars')}
          aria-label={t('Pattern length in bars')}
        >
          {[1, 2, 4, 8].map((b) => (
            <option key={b} value={b}>
              {b} bar{b > 1 ? 's' : ''}
            </option>
          ))}
        </select>
        <div className="spacer" />
        <button className="tbtn small" onClick={addPattern} title={t('New pattern')}>
          <IconPlus size={10} />
        </button>
        <button className="tbtn small rack-clone" onClick={() => duplicatePattern()} title={t('Clone pattern')}>
          Clone
        </button>
        <button
          className="tbtn small"
          onClick={(e) => {
            const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
            openMenu(rect.left, rect.bottom + 3, [
              ...project.patterns.map((p, i) => ({
                label: `${i + 1}. ${p.name}`,
                checked: p.id === project.currentPattern,
                onClick: () => selectPattern(p.id),
              })),
              { separator: true },
              { label: t('Delete current pattern'), danger: true, onClick: () => pattern && removePattern(pattern.id) },
            ]);
          }}
          title={t('All patterns')}
        >
          ▾
        </button>
        <button
          className={`tbtn small ${ui.stepGraph ? 'on' : ''}`}
          onClick={() => setUI({ stepGraph: !ui.stepGraph })}
          aria-pressed={ui.stepGraph}
          title={t('Velocity graph for the selected channel')}
        >
          {t('Graph')}
        </button>
        <button className="tbtn small" onClick={addMenu} title={t('Add channel')}>
          <IconPlus size={10} /> Ch
        </button>
        <button
          className="tbtn small rack-linked"
          onClick={linkedMenu}
          title={t('Add a channel with its own playlist track and mixer strip, routed automatically')}
        >
          Linked
        </button>
      </div>

      <div className="rack-body">
        {project.channels.map((channel, index) => {
          const frozen = frozenChannels.has(channel.id);
          const notes = pattern?.notes[channel.id] ?? [];
          const visible = !channel.mute && (!anySolo || channel.solo);
          return (
            <div
              key={channel.id}
              className={`chan-row ${project.selectedChannel === channel.id ? 'selected' : ''}`}
              role="group"
              aria-label={`${channel.name} channel`}
              onContextMenu={(e) => rowMenu(e, channel)}
              onPointerDown={() => selectChannel(channel.id)}
              style={{ ['--chan-color' as string]: channel.color }}
            >
              <div className="chan-main">
                <span className="chan-index">{index + 1}</span>
                <div className="chan-meta">
                  <span className="chan-dot" style={{ background: channel.color, color: channel.color }} />
                  {editing === channel.id ? (
                    <span className="chan-name">
                      <input
                        autoFocus
                        value={draftName}
                        onChange={(e) => setDraftName(e.target.value)}
                        onBlur={() => {
                          updateChannel(channel.id, { name: draftName.trim() || channel.name });
                          setEditing(null);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') (e.target as HTMLInputElement).blur();
                          if (e.key === 'Escape') setEditing(null);
                          e.stopPropagation();
                        }}
                      />
                    </span>
                  ) : (
                    <span
                      className="chan-name"
                      title={`${channel.name} — click to preview, double-click to rename`}
                      onClick={() => previewChannel(channel)}
                      onDoubleClick={() => {
                        setEditing(channel.id);
                        setDraftName(channel.name);
                      }}
                    >
                      {channel.name}
                      {channel.unloaded ? ' (off)' : ''}
                    </span>
                  )}
                  <div className="chan-btns">
                    <button
                      className={`led ${channel.mute ? 'on mute' : ''}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        updateChannel(channel.id, { mute: !channel.mute });
                      }}
                      title={t('Mute channel')}
                      aria-label={`Mute ${channel.name}`}
                      aria-pressed={channel.mute}
                    >
                      M
                    </button>
                    <button
                      className={`led ${channel.solo ? 'on solo' : ''}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        updateChannel(channel.id, { solo: !channel.solo });
                      }}
                      title={t('Solo channel')}
                      aria-label={`Solo ${channel.name}`}
                      aria-pressed={channel.solo}
                    >
                      S
                    </button>
                  </div>
                  {frozen && (
                    <span className="chan-freeze" title={t('Frozen strip - plays the frozen mix in Song mode')}>
                      ❄
                    </span>
                  )}
                  <Meter stripId={channel.mixer} className="chan-meter" active={!frozen} />
                </div>

                <div className="chan-steps" data-tour="steps" role="group" aria-label={`${channel.name} steps`}>
                  {Array.from({ length: totalSteps }, (_, step) => {
                    const note = notes.find((n) => Math.abs(n.start - step) < 0.01);
                    const on = Boolean(note);
                    const logic = note ? stepLogicLabel(note) : '';
                    const chance = note ? noteChance(note) : 1;
                    return (
                      <button
                        key={step}
                        className={`step ${step % 4 === 0 ? 'beat' : ''} ${on ? 'on' : ''} ${playStep === step ? 'playhead' : ''} ${logic ? 'has-logic' : ''}`}
                        style={{
                          opacity: visible ? 1 : 0.35,
                          ...(logic ? { ['--chance' as string]: String(chance) } : {}),
                        }}
                        data-logic={logic ? (note!.ratchet && note!.ratchet > 1 ? `×${note!.ratchet}` : noteCondition(note!) ? '◐' : '%') : undefined}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (!on) previewChannel(channel);
                          toggleStep(channel.id, step);
                        }}
                        onContextMenu={(e) => stepMenu(e, channel, step, note)}
                        title={
                          logic
                            ? t('Step {step}: {logic}. Right-click for chance, ratchet and condition.', { step: step + 1, logic })
                            : t('Step {step}: click to toggle, right-click for chance, ratchet and condition.', { step: step + 1 })
                        }
                        aria-label={`${channel.name} step ${step + 1}${on ? ', active' : ''}${logic ? `, ${logic}` : ''}`}
                        aria-pressed={on}
                      />
                    );
                  })}
                </div>
              </div>
              {ui.stepGraph && project.selectedChannel === channel.id && (
                <StepGraph channel={channel} notes={notes} totalSteps={totalSteps} />
              )}
            </div>
          );
        })}

        {!project.channels.length && (
          <div className="browser-empty">
            No channels yet.
            <br />
            Use <b>+ Ch</b> to add one.
          </div>
        )}
      </div>

      {selected && settingsOpen && (
        <div className="rack-settings">
          <div className="rs-head">
            <span className="chan-dot" style={{ background: selected.color, color: selected.color }} />
            <b style={{ fontSize: 11.5 }}>{selected.name}</b>
            <span className="tiny-note" style={{ flex: 1, minWidth: 90 }}>
              {PRESETS.find((p) => p.id === selected.preset)?.blurb}
            </span>
            <button
              className="tbtn small"
              onClick={() => {
                selectChannel(selected.id);
                setUI({ tab: 'pianoroll' });
              }}
              title={t('Edit notes in the piano roll')}
            >
              <IconPiano size={11} />
            </button>
            <button className="tbtn small" onClick={() => audition(selected)} title={t('Audition this instrument')}>
              ♪
            </button>
            <button className="tbtn small flat" onClick={() => setSettingsOpen(false)} title={t('Collapse settings')} aria-label={t('Collapse channel settings')}>
              ▾
            </button>
          </div>
          <div className="rs-controls">
            <Knob
              value={selected.gain}
              min={0}
              max={1.3}
              onChange={(v) => updateChannel(selected.id, { gain: v }, `gain:${selected.id}`)}
              midi={{ kind: 'channel', id: selected.id, param: 'gain' }}
              onGestureStart={() => pushHistory(`gain:${selected.id}`)}
              label="Vol"
              size={32}
              format={(v) => `${Math.round(v * 100)}%`}
              defaultValue={0.8}
              color={selected.color}
            />
            <Knob
              value={selected.pan}
              min={-1}
              max={1}
              onChange={(v) => updateChannel(selected.id, { pan: v }, `pan:${selected.id}`)}
              midi={{ kind: 'channel', id: selected.id, param: 'pan' }}
              onGestureStart={() => pushHistory(`pan:${selected.id}`)}
              label="Pan"
              size={32}
              format={(v) => (Math.abs(v) < 0.02 ? 'C' : v < 0 ? `L${Math.round(-v * 100)}` : `R${Math.round(v * 100)}`)}
              defaultValue={0}
              color={selected.color}
            />
            <Knob
              value={selected.tone}
              min={0}
              max={1}
              onChange={(v) => updateChannel(selected.id, { tone: v }, `tone:${selected.id}`)}
              midi={{ kind: 'channel', id: selected.id, param: 'tone' }}
              onGestureStart={() => pushHistory(`tone:${selected.id}`)}
              label="Tone"
              size={32}
              format={(v) => `${Math.round(v * 100)}`}
              defaultValue={0.5}
              color={selected.color}
              hintText="Tone — brightness / filter opening of the instrument."
            />
            <Knob
              value={selected.decay}
              min={0.02}
              max={1}
              onChange={(v) => updateChannel(selected.id, { decay: v }, `decay:${selected.id}`)}
              onGestureStart={() => pushHistory(`decay:${selected.id}`)}
              label="Decay"
              size={32}
              format={(v) => v.toFixed(2)}
              defaultValue={0.4}
              color={selected.color}
            />
            <Knob
              value={selected.attack}
              min={0.001}
              max={1}
              onChange={(v) => updateChannel(selected.id, { attack: v }, `atk:${selected.id}`)}
              onGestureStart={() => pushHistory(`atk:${selected.id}`)}
              label="Attack"
              size={32}
              format={(v) => v.toFixed(2)}
              defaultValue={0.01}
              color={selected.color}
            />
            <Knob
              value={selected.release}
              min={0.02}
              max={1.2}
              onChange={(v) => updateChannel(selected.id, { release: v }, `rel:${selected.id}`)}
              onGestureStart={() => pushHistory(`rel:${selected.id}`)}
              label="Release"
              size={32}
              format={(v) => v.toFixed(2)}
              defaultValue={0.2}
              color={selected.color}
            />
            <Knob
              value={selected.transpose ?? 0}
              min={-24}
              max={24}
              step={1}
              onChange={(v) => updateChannel(selected.id, { transpose: v }, `tr:${selected.id}`)}
              onGestureStart={() => pushHistory(`tr:${selected.id}`)}
              label="Semi"
              size={32}
              format={(v) => `${v > 0 ? '+' : ''}${v}`}
              defaultValue={0}
              color={selected.color}
            />
            <div className="rs-selects">
              <label>
                <span>{t('Instrument')}</span>
                <select
                  className="mini-select"
                  value={selected.preset}
                  onChange={(e) => updateChannel(selected.id, { preset: e.target.value as PresetId })}
                >
                  {PRESETS.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                <span>{t('Mixer route')}</span>
                <select
                  className="mini-select"
                  value={selected.mixer}
                  onChange={(e) => updateChannel(selected.id, { mixer: Number(e.target.value) })}
                >
                  {project.strips.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.id === 0 ? 'Master' : `${s.id}. ${s.name}`}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          </div>
        </div>
      )}

      {selected && !settingsOpen && (
        <button className="rack-settings-collapsed" onClick={() => setSettingsOpen(true)}>
          <IconGear size={11} /> Channel settings · {selected.name} ▴
        </button>
      )}
    </div>
  );
}
