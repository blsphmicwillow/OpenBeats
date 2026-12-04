import { useT } from '../i18n/useT';
import { useRef, useState } from 'react';
import { useApp } from '../store';
import { Knob } from '../ui/Knob';
import { MasterMeter } from '../ui/Meter';
import { CpuMeter } from '../ui/CpuMeter';
import { setNativeMasterGain } from '../lib/nativeAudio';
import { openExternal } from '../lib/native';
import { DISCORD_URL } from '../lib/version';
import type { MenuItem } from '../model/types';
import {
  IconCopy,
  IconDownload,
  IconSliders,
  IconFolder,
  IconGear,
  IconHelp,
  IconLogo,
  IconLoop,
  IconMetro,
  IconPlay,
  IconPlus,
  IconRecord,
  IconRedo,
  IconSave,
  IconStop,
  IconUndo,
} from '../ui/icons';

export function TopBar() {
  const t = useT();
  const project = useApp((s) => s.project);
  const transport = useApp((s) => s.transport);
  const ui = useApp((s) => s.ui);
  const layouts = useApp((s) => s.settings.layouts);
  const history = useApp((s) => s.history);
  const {
    patchProject,
    togglePlay,
    rewind,
    toggleRecord,
    toggleRecordAudio,
    toggleSongMode,
    setBpm,
    setSwing,
    openMenu,
    hint,
    setUI,
    undo,
    redo,
    saveProjectFile,
    newProject,
    openProjectFile,
    selectPattern,
    addPattern,
    duplicatePattern,
    removePattern,
    setPatternBars,
    addChannel,
    removeChannel,
    transposeChannel,
    clearChannelSteps,
    resetAll,
    toggleMetronome,
    checkUpdates,
    applyWorkspaceLayout,
  } = useApp.getState();

  const [openName, setOpenName] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const relinkRef = useRef<HTMLInputElement>(null);
  const missingMedia = useApp((s) => s.missingMedia);
  const captureCount = useApp((s) => s.captureCount);
  const bundleItems: MenuItem[] = [
    { label: t('Collect & save with media…'), onClick: () => void useApp.getState().saveProjectBundle() },
    {
      label: missingMedia.length ? t('Relink missing media ({count})…', { count: missingMedia.length }) : t('Relink missing media…'),
      disabled: !missingMedia.length,
      onClick: () => relinkRef.current?.click(),
    },
  ];
  const bpmDrag = useRef<{ y: number; bpm: number } | null>(null);

  const show = (e: React.MouseEvent<HTMLButtonElement>, name: string, items: MenuItem[]) => {
    const rect = e.currentTarget.getBoundingClientRect();
    setOpenName(name);
    openMenu(rect.left, rect.bottom + 3, items);
  };

  const activePattern = project.patterns.find((p) => p.id === project.currentPattern);
  const selectedChannel = project.channels.find((c) => c.id === project.selectedChannel);

  const importPack = (kind: 'folder' | 'zip') => {
    setUI({ browserOpen: true });
    window.dispatchEvent(new CustomEvent('openbeats:import-pack', { detail: { kind } }));
  };

  const fileMenu: MenuItem[] = [
    { label: t('Projects…'), shortcut: 'Ctrl+Shift+O', onClick: () => setUI({ projectHubOpen: true }) },
    { label: t('New project'), shortcut: '', onClick: () => newProject('blank') },
    { label: t('Load demo song'), onClick: () => newProject('demo') },
    { separator: true },
    { label: t('Open project…'), shortcut: 'Ctrl+O', onClick: () => fileRef.current?.click() },
    { label: t('Save project as…'), shortcut: 'Ctrl+S', onClick: saveProjectFile },
    ...bundleItems,
    { label: t('Import / export song…'), onClick: () => setUI({ exchangeOpen: true }) },
    { label: t('Import pack folder…'), onClick: () => importPack('folder') },
    { label: t('Import pack .zip…'), onClick: () => importPack('zip') },
    { label: t('Export audio…'), onClick: () => setUI({ exportOpen: true }) },
    { separator: true },
    { label: t('Reset all settings & project'), danger: true, onClick: resetAll },
  ];

  const editMenu: MenuItem[] = [
    { label: t('Undo'), shortcut: 'Ctrl+Z', disabled: !history.past.length, onClick: undo },
    { label: t('Redo'), shortcut: 'Ctrl+Shift+Z', disabled: !history.future.length, onClick: redo },
    { separator: true },
    { label: t('Duplicate pattern'), shortcut: 'Ctrl+D', onClick: () => duplicatePattern() },
    { label: t('New pattern'), onClick: addPattern },
    ...(selectedChannel
      ? [
          { separator: true } as MenuItem,
          { label: `Transpose ${selectedChannel.name} +1`, onClick: () => transposeChannel(selectedChannel.id, 1) },
          { label: `Transpose ${selectedChannel.name} −1`, onClick: () => transposeChannel(selectedChannel.id, -1) },
          { label: `Clear ${selectedChannel.name} notes`, onClick: () => clearChannelSteps(selectedChannel.id) },
        ]
      : []),
  ];

  const layoutMenu: MenuItem[] = [
    { separator: true },
    { label: t('Workspace layouts'), disabled: true },
    ...(layouts.length
      ? layouts.map((layout) => ({
          label: layout.name,
          checked: ui.activeLayout === layout.id,
          onClick: () => applyWorkspaceLayout(layout.id),
        }))
      : [{ label: t('No saved layouts yet'), disabled: true } as MenuItem]),
    { label: t('Save current layout…'), onClick: () => setUI({ settingsOpen: true }) },
  ];

  const viewMenu: MenuItem[] = [
    { label: t('Playlist'), shortcut: 'F5', checked: ui.tab === 'playlist', onClick: () => setUI({ tab: 'playlist' }) },
    { label: t('Piano roll'), shortcut: 'F7', checked: ui.tab === 'pianoroll', onClick: () => setUI({ tab: 'pianoroll' }) },
    { label: t('Mixer'), shortcut: 'F9', checked: ui.tab === 'mixer', onClick: () => setUI({ tab: 'mixer' }) },
    { separator: true },
    { label: t('Browser panel'), checked: ui.browserOpen, onClick: () => setUI({ browserOpen: !ui.browserOpen }) },
    {
      label: t('Packs…'),
      onClick: () => {
        setUI({ browserOpen: true });
        window.dispatchEvent(new Event('openbeats:show-packs'));
      },
    },
    ...layoutMenu,
    { label: t('Plugin library…'), checked: ui.pluginsOpen, onClick: () => setUI({ pluginsOpen: true }) },
    { label: t('Master analyzer'), checked: ui.analyzerOpen, onClick: () => setUI({ analyzerOpen: !ui.analyzerOpen }) },
    { label: `🌐 ${t('Language…')}`, onClick: () => setUI({ settingsOpen: true }) },
    { label: t('Settings…'), shortcut: 'F11', onClick: () => setUI({ settingsOpen: true }) },
  ];

  // Signed updates when they are set up, otherwise the release checker.
  const checkAnyUpdates = async () => {
    const state = useApp.getState();
    if (!(await state.checkSignedUpdates())) await checkUpdates();
  };

  const helpMenu: MenuItem[] = [
    { label: t('Tutorial'), onClick: () => setUI({ tutorialStep: 0 }) },
    { label: t('Manual & shortcuts'), shortcut: 'F1', onClick: () => setUI({ aboutOpen: true }) },
    {
      label: ui.updateChecking ? t('checking…') : t('Check for updates…'),
      disabled: ui.updateChecking,
      onClick: () => void checkAnyUpdates(),
    },
    { label: t('Discord support'), onClick: () => void openExternal(DISCORD_URL) },
    { separator: true },
    { label: t('Synthra is free software (GPL-3.0)'), disabled: true },
  ];

  const patternMenu: MenuItem[] = [
    ...project.patterns.map((p, i) => ({
      label: `${i + 1}. ${p.name}`,
      checked: p.id === project.currentPattern,
      onClick: () => selectPattern(p.id),
    })),
    { separator: true },
    { label: t('New pattern'), onClick: addPattern },
    { label: t('Clone pattern'), onClick: () => duplicatePattern() },
    {
      label: t('Pattern length'),
      disabled: true,
    },
    ...[1, 2, 4, 8].map((bars) => ({
      label: `${bars} bar${bars > 1 ? 's' : ''}`,
      checked: (activePattern?.bars ?? 1) === bars,
      onClick: () => activePattern && setPatternBars(activePattern.id, bars),
    })),
    { separator: true },
    {
      label: t('Delete pattern'),
      danger: true,
      disabled: project.patterns.length <= 1,
      onClick: () => activePattern && removePattern(activePattern.id),
    },
  ];

  const channelMenu: MenuItem[] = [
    { label: t('Kick'), onClick: () => addChannel('kick') },
    { label: t('Snare'), onClick: () => addChannel('snare') },
    { label: t('Hi-hat'), onClick: () => addChannel('hat') },
    { label: t('Clap'), onClick: () => addChannel('clap') },
    { separator: true },
    { label: t('Bass'), onClick: () => addChannel('bass') },
    { label: t('Lead'), onClick: () => addChannel('lead') },
    { label: t('FM Keys'), onClick: () => addChannel('keys') },
    { label: t('Chord stack'), onClick: () => addChannel('chords') },
    { separator: true },
    { label: t('Pluck'), onClick: () => addChannel('pluck') },
    { label: t('Pad'), onClick: () => addChannel('pad') },
    { label: t('Riser FX'), onClick: () => addChannel('fx') },
  ];

  const stepBpm = (delta: number) => setBpm(project.bpm + delta);

  const compactMenu: MenuItem[] = [
    { label: t('Projects…'), onClick: () => setUI({ projectHubOpen: true }) },
    { label: t('New project'), onClick: () => newProject('blank') },
    { label: t('Load demo song'), onClick: () => newProject('demo') },
    { label: t('Open project…'), onClick: () => fileRef.current?.click() },
    { label: t('Save project as…'), onClick: saveProjectFile },
    ...bundleItems,
    { label: t('Import / export song…'), onClick: () => setUI({ exchangeOpen: true }) },
    { label: t('Import pack folder…'), onClick: () => importPack('folder') },
    { label: t('Import pack .zip…'), onClick: () => importPack('zip') },
    { label: t('Export audio…'), onClick: () => setUI({ exportOpen: true }) },
    { separator: true },
    { label: t('Undo'), disabled: !history.past.length, onClick: undo },
    { label: t('Redo'), disabled: !history.future.length, onClick: redo },
    { separator: true },
    { label: t('Playlist'), checked: ui.tab === 'playlist', onClick: () => setUI({ tab: 'playlist' }) },
    { label: t('Piano roll'), checked: ui.tab === 'pianoroll', onClick: () => setUI({ tab: 'pianoroll' }) },
    { label: t('Mixer'), checked: ui.tab === 'mixer', onClick: () => setUI({ tab: 'mixer' }) },
    { label: t('Browser'), checked: ui.browserOpen, onClick: () => setUI({ browserOpen: !ui.browserOpen }) },
    {
      label: t('Packs…'),
      onClick: () => {
        setUI({ browserOpen: true });
        window.dispatchEvent(new Event('openbeats:show-packs'));
      },
    },
    ...layoutMenu,
    { label: t('Plugin library…'), onClick: () => setUI({ pluginsOpen: true }) },
    { label: t('Master analyzer'), checked: ui.analyzerOpen, onClick: () => setUI({ analyzerOpen: !ui.analyzerOpen }) },
    { separator: true },
    { label: t('Tutorial'), onClick: () => setUI({ tutorialStep: 0 }) },
    { label: t('Manual & shortcuts'), onClick: () => setUI({ aboutOpen: true }) },
    { label: t('Check for updates…'), disabled: ui.updateChecking, onClick: () => void checkAnyUpdates() },
    { label: t('Discord support'), onClick: () => void openExternal(DISCORD_URL) },
    { label: t('Settings…'), onClick: () => setUI({ settingsOpen: true }) },
  ];

  return (
    <div className="topbar" data-tour="transport">
      <div className="logo">
        <span className="logo-mark">
          <IconLogo size={17} />
        </span>
        <span className="logo-text">
          <b>{t('Synthra')}</b>
          <span className="kultura-line">
            Powered by <span className="kultura">KULTURA</span>
          </span>
        </span>
      </div>

      <button className="menu-btn compact-menu" onClick={(e) => show(e, 'all', compactMenu)} title={t('Menu')}>
        ☰
      </button>

      <div className="menubar">
        <button className={`menu-btn ${openName === 'file' ? 'open' : ''}`} onClick={(e) => show(e, 'file', fileMenu)}>
          File
        </button>
        <button className={`menu-btn ${openName === 'edit' ? 'open' : ''}`} onClick={(e) => show(e, 'edit', editMenu)}>
          Edit
        </button>
        <button className={`menu-btn ${openName === 'view' ? 'open' : ''}`} onClick={(e) => show(e, 'view', viewMenu)}>
          View
        </button>
        <button className={`menu-btn ${openName === 'help' ? 'open' : ''}`} onClick={(e) => show(e, 'help', helpMenu)}>
          Help
        </button>
      </div>

      <div className="tb-group">
        <button
          className={`tbtn ${transport.songMode ? 'active' : ''}`}
          onClick={toggleSongMode}
          onMouseEnter={() => hint('Pattern / Song mode (L) — Song plays the playlist arrangement.')}
          title={t('Pattern / Song mode (L)')}
        >
          {transport.songMode ? 'SONG' : 'PAT'}
        </button>
        <button
          className={`tbtn play ${transport.playing ? 'active' : ''}`}
          onClick={togglePlay}
          onMouseEnter={() => hint('Play / pause (Space).')}
          title={t('Play / pause (Space)')}
          aria-label={transport.playing ? 'Pause' : 'Play'}
          aria-pressed={transport.playing}
        >
          <IconPlay />
        </button>
        {transport.countIn !== null && (
          <span className="count-in" role="status" aria-label={t('Count-in')}>
            {transport.countIn}
          </span>
        )}
        <button className="tbtn" onClick={rewind} title={t('Stop and return to the start')} aria-label={t('Stop')} onMouseEnter={() => hint('Stop and return to bar 1.')}>
          <IconStop />
        </button>
        <button
          className={`tbtn rec ${transport.record ? 'active' : ''}`}
          data-tour="record"
          onClick={toggleRecord}
          title={t('Record arm (R)')}
          aria-label={t('Record arm')}
          aria-pressed={transport.record}
          onMouseEnter={() => hint('Arm recording: play the QWERTY keys while rolling to write notes into the current pattern.')}
        >
          <IconRecord />
        </button>
        <button
          className={`tbtn rec-audio ${transport.recordAudio ? 'active' : ''}`}
          onClick={toggleRecordAudio}
          title={t('Record audio input onto the Playlist')}
          aria-label={t('Record audio input')}
          aria-pressed={transport.recordAudio}
          onMouseEnter={() => hint(t('With Record armed, rolling also records the audio input as a Playlist clip.'))}
        >
          <span aria-hidden="true">🎙</span>
        </button>
        <button
          className={`tbtn capture-midi ${captureCount ? 'ready' : ''}`}
          onClick={() => useApp.getState().captureMidi()}
          disabled={!captureCount}
          title={t('Capture: keep the last phrase you played without recording')}
          aria-label={t('Capture the last phrase you played')}
          onMouseEnter={() => hint(t('Played something good without recording? Capture writes your last phrase into the current pattern.'))}
        >
          <span aria-hidden="true">⟲</span>
          {captureCount > 0 && <span className="capture-count">{captureCount > 99 ? '99+' : captureCount}</span>}
        </button>
      </div>

      <div className="tb-group">
        <div
          className="display"
          title={t('Tempo — drag or scroll to change')}
          onPointerDown={(e) => {
            (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
            bpmDrag.current = { y: e.clientY, bpm: project.bpm };
          }}
          onPointerMove={(e) => {
            if (!bpmDrag.current) return;
            const delta = Math.round((bpmDrag.current.y - e.clientY) / 4);
            setBpm(bpmDrag.current.bpm + delta);
            hint(`Tempo ${Math.round(project.bpm + delta)} BPM`);
          }}
          onPointerUp={() => {
            bpmDrag.current = null;
          }}
          onWheel={(e) => stepBpm(e.deltaY < 0 ? 1 : -1)}
          onDoubleClick={() => setBpm(120)}
          role="slider"
          tabIndex={0}
          aria-label={t('Tempo in beats per minute')}
          aria-valuemin={40}
          aria-valuemax={300}
          aria-valuenow={Math.round(project.bpm)}
          onKeyDown={(e) => {
            if (e.key === 'ArrowUp' || e.key === 'ArrowRight') stepBpm(1);
            else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') stepBpm(-1);
            else if (e.key === 'PageUp') stepBpm(10);
            else if (e.key === 'PageDown') stepBpm(-10);
            else if (e.key === 'Home') setBpm(40);
            else if (e.key === 'End') setBpm(300);
            else return;
            e.preventDefault();
          }}
        >
          <span className="display-label">tempo</span>
          <span className="display-value">
            {Math.round(project.bpm)}
            <small>{t('BPM')}</small>
          </span>
        </div>
        <div className="display sig-display" style={{ minWidth: 54, cursor: 'default' }} title={t('Time signature')}>
          <span className="display-label">sig</span>
          <span className="display-value">
            {project.beatsPerBar}
            <small>/4</small>
          </span>
        </div>
        <span className="swing-wrap">
          <Knob
            value={project.swing}
            min={0}
            max={0.9}
            onChange={setSwing}
            label="Swing"
            size={30}
            format={(v) => `${Math.round(v * 100)}%`}
            defaultValue={0}
            hintText="Swing — delays every second 16th for groove. Double-click to reset."
          />
        </span>
        <span className="loop-group">
          <button
            className={`tbtn ${project.loop ? 'active' : ''}`}
            onClick={() => patchProject((p) => (p.loop = !p.loop))}
            title={t('Loop')}
            aria-label={t('Loop')}
            aria-pressed={project.loop}
            onMouseEnter={() => hint('Loop the pattern / song arrangement.')}
          >
            <IconLoop />
          </button>
          <button
            className={`tbtn ${project.metronome ? 'active' : ''}`}
            onClick={toggleMetronome}
            title={t('Metronome (C)')}
            aria-label={t('Metronome')}
            aria-pressed={project.metronome}
            onMouseEnter={() => hint('Metronome click on every beat.')}
          >
            <IconMetro />
          </button>
        </span>
      </div>

      <div className="tb-group">
        <button className="tbtn small pattern-nav" onClick={() => {
          const idx = project.patterns.findIndex((p) => p.id === project.currentPattern);
          selectPattern(project.patterns[(idx - 1 + project.patterns.length) % project.patterns.length].id);
        }} title={t('Previous pattern (PageUp)')} aria-label={t('Previous pattern')}>
          ‹
        </button>
        <select
          className="select"
          value={project.currentPattern}
          onChange={(e) => selectPattern(e.target.value)}
          onMouseEnter={() => hint('Pattern selector — the channel rack and piano roll edit this pattern.')}
          title={t('Current pattern')}
        >
          {project.patterns.map((p, i) => (
            <option key={p.id} value={p.id}>
              {i + 1}. {p.name}
            </option>
          ))}
        </select>
        <button className="tbtn small" onClick={(e) => show(e, 'pattern', patternMenu)} title={t('Pattern menu')}>
          ▾
        </button>
        <button className="tbtn small pattern-nav" onClick={() => {
          const idx = project.patterns.findIndex((p) => p.id === project.currentPattern);
          selectPattern(project.patterns[(idx + 1) % project.patterns.length].id);
        }} title={t('Next pattern (PageDown)')} aria-label={t('Next pattern')}>
          ›
        </button>
        <button className="tbtn small pattern-extra" onClick={addPattern} title={t('New pattern')} aria-label={t('New pattern')}>
          <IconPlus size={11} />
        </button>
        <button className="tbtn small pattern-extra" onClick={() => duplicatePattern()} title={t('Clone pattern (Ctrl+D)')} aria-label={t('Clone pattern')}>
          <IconCopy size={11} />
        </button>
      </div>

      <button className="tbtn add-channel-btn" onClick={(e) => show(e, 'add', channelMenu)} title={t('Add a channel')} onMouseEnter={() => hint('Add a new instrument channel to the rack.')}>
        + Channel
      </button>

      <div className="tb-group master-group">
        <button
          className="meter-button"
          data-tour="analyzer"
          onClick={() => setUI({ analyzerOpen: !ui.analyzerOpen })}
          title={t('Master analyzer')}
          aria-label={t('Master analyzer')}
          aria-pressed={ui.analyzerOpen}
        >
          <MasterMeter />
        </button>
        <CpuMeter />
        <Knob
          value={project.masterGain}
          min={0}
          max={1.4}
          onChange={(v) => {
            patchProject((p) => (p.masterGain = v), { coalesce: 'master' });
            void setNativeMasterGain(v);
          }}
          label="Master"
          size={28}
          format={(v) => `${Math.round(v * 100)}%`}
          defaultValue={0.85}
          hintText="Master volume. Keep the limiter on the master strip to catch peaks."
        />
      </div>

      <div className="spacer" />

      <div className="tb-group history-group" style={{ borderLeft: 0 }}>
        <button className="tbtn flat" onClick={undo} disabled={!history.past.length} title={t('Undo (Ctrl+Z)')} aria-label={t('Undo')}>
          <IconUndo size={13} />
        </button>
        <button className="tbtn flat" onClick={redo} disabled={!history.future.length} title={t('Redo (Ctrl+Shift+Z)')} aria-label={t('Redo')}>
          <IconRedo size={13} />
        </button>
      </div>

      <div className="tb-group actions-group">
        <button className="tbtn" onClick={saveProjectFile} title={t('Save project as… (Ctrl+S)')} aria-label={t('Save project as')} onMouseEnter={() => hint('Save the whole project as a portable .obeats file, anywhere on disk.')}>
          <IconSave size={13} />
        </button>
        <button
          className="tbtn"
          onClick={() => setUI({ exportOpen: true })}
          disabled={!!ui.exporting}
          data-tour="bounce"
          title={t('Export the song to audio')}
          aria-label={t('Export the song to audio')}
          onMouseEnter={() => hint('Render the arrangement offline to WAV, FLAC, MP3, OGG or M4A.')}
        >
          <IconDownload size={13} />
          <span className="tb-label">{ui.exporting ? 'Rendering…' : 'Bounce'}</span>
        </button>
        <button
          className={`tbtn ${ui.browserOpen ? 'active' : ''}`}
          onClick={() => setUI({ browserOpen: !ui.browserOpen })}
          title={t('Browser (F10)')}
          aria-label={t('Toggle sample browser')}
          aria-pressed={ui.browserOpen}
        >
          <IconFolder size={13} />
        </button>
        <button className="tbtn" onClick={() => setUI({ pluginsOpen: true })} data-tour="plugins" title={t('Browse VST3/CLAP plugins')} aria-label={t('Open plugin library')}>
          <IconSliders size={13} />
          <span className="tb-label">Plugins</span>
        </button>
        <button className="tbtn" onClick={() => setUI({ settingsOpen: true })} title={t('Settings (F11)')} aria-label={t('Open settings')} data-tour="settings">
          <IconGear size={13} />
        </button>
        <button className="tbtn" onClick={() => setUI({ aboutOpen: true })} data-tour="help" title={t('Manual, shortcuts and credits (F1)')} aria-label={t('Open manual and shortcuts')}>
          <IconHelp size={13} />
        </button>
      </div>

      <input
        ref={fileRef}
        type="file"
        accept=".obeats,.obeatspack,.json,application/json,application/zip"
        style={{ display: 'none' }}
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) void openProjectFile(file);
          e.target.value = '';
        }}
      />
      <input
        ref={relinkRef}
        type="file"
        multiple
        accept="audio/*,.wav,.mp3,.ogg,.flac,.aif,.aiff,.m4a"
        style={{ display: 'none' }}
        aria-label={t('Relink missing media…')}
        onChange={(e) => {
          const files = Array.from(e.target.files ?? []);
          if (files.length) void useApp.getState().relinkMedia(files);
          e.target.value = '';
        }}
      />
      <span className="chip gpl-chip" title={t('This project is open source — press F1 for the manual')}>
        GPL-3.0
      </span>
    </div>
  );
}
