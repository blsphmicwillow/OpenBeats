import { describe, expect, it } from 'vitest';
import { blankProject } from './defaults';
import { normalizeSession, setSlot } from './session';
import { moveTrack, removeTrackAt, reorderTracks } from './tracks';
import {
  createTrackFolder,
  folderState,
  normalizeTrackFolders,
  playlistRows,
  setFolderMembers,
  setTrackFolder,
  ungroupFolder,
  updateTrackFolder,
} from './trackFolders';
import type { Project } from './types';

function project(): Project {
  const p = blankProject();
  while (p.tracks.length < 5) p.tracks.push({ ...p.tracks[0], id: `t${p.tracks.length}`, name: `T${p.tracks.length}` });
  p.tracks = p.tracks.slice(0, 5).map((t, i) => ({ ...t, id: `t${i}`, name: `T${i}` }));
  const pat = p.patterns[0].id;
  p.clips = p.tracks.map((_, i) => ({ id: `c${i}`, pattern: pat, track: i, start: 0, len: 16 }));
  p.audioClips = [];
  let grid = normalizeSession(undefined, 5);
  grid = setSlot(grid, 3, 0, pat);
  p.session = grid;
  return p;
}
const names = (p: Project) => p.tracks.map((t) => t.name).join(',');
const clipTrack = (p: Project, id: string) => p.clips.find((c) => c.id === id)!.track;

describe('track order', () => {
  it('moving a track remaps clips and Session columns', () => {
    const p = project();
    moveTrack(p, 3, 0);
    expect(names(p)).toBe('T3,T0,T1,T2,T4');
    expect(clipTrack(p, 'c3')).toBe(0);
    expect(clipTrack(p, 'c0')).toBe(1);
    expect(p.session.slots[0][0]).toBe(p.patterns[0].id);
    expect(p.session.slots[3][0]).toBeNull();
  });

  it('ignores orders that are not permutations', () => {
    const p = project();
    reorderTracks(p, [0, 0, 1, 2, 3]);
    expect(names(p)).toBe('T0,T1,T2,T3,T4');
  });

  it('removing a track drops its clips and column and shifts the rest', () => {
    const p = project();
    removeTrackAt(p, 1);
    expect(names(p)).toBe('T0,T2,T3,T4');
    expect(p.clips.map((c) => c.id)).toEqual(['c0', 'c2', 'c3', 'c4']);
    expect(clipTrack(p, 'c3')).toBe(2);
    expect(p.session.slots).toHaveLength(4);
    expect(p.session.slots[2][0]).toBe(p.patterns[0].id);
  });
});

describe('track folders', () => {
  it('groups tracks next to the first member and draws a header row', () => {
    const p = project();
    const id = createTrackFolder(p, [3, 1], 'Drums', '#f80')!;
    expect(names(p)).toBe('T0,T1,T3,T2,T4');
    expect(clipTrack(p, 'c3')).toBe(2);
    const rows = playlistRows(p);
    expect(rows.map((r) => (r.kind === 'folder' ? `[${r.folder.name}:${r.members.join('+')}]` : r.index)).join(' ')).toBe(
      '0 [Drums:1+2] 1 2 3 4',
    );
    updateTrackFolder(p, id, { collapsed: true });
    expect(playlistRows(p).map((r) => (r.kind === 'folder' ? 'F' : r.index)).join(' ')).toBe('0 F 3 4');
  });

  it('folder mute/solo write the members', () => {
    const p = project();
    const id = createTrackFolder(p, [0, 1], 'Keys', '#0af')!;
    expect(folderState(p, id)).toEqual({ mute: false, solo: false, count: 2 });
    setFolderMembers(p, id, { mute: true });
    expect(p.tracks.slice(0, 2).every((t) => t.mute)).toBe(true);
    expect(folderState(p, id).mute).toBe(true);
    expect(p.tracks[2].mute).toBe(false);
  });

  it('adding, removing and ungrouping keep members together', () => {
    const p = project();
    const id = createTrackFolder(p, [0], 'F', '#fff')!;
    setTrackFolder(p, 4, id);
    expect(names(p)).toBe('T0,T4,T1,T2,T3');
    setTrackFolder(p, 0, '');
    expect(p.tracks.filter((t) => t.folder === id).map((t) => t.name)).toEqual(['T4']);
    // Emptying a folder removes it.
    setTrackFolder(p, 1, '');
    expect(p.trackFolders).toEqual([]);
    const again = createTrackFolder(p, [2, 3], 'G', '#000')!;
    ungroupFolder(p, again);
    expect(p.tracks.some((t) => t.folder)).toBe(false);
    expect(p.trackFolders).toEqual([]);
  });

  it('normalizes loaded projects: bad folders dropped, members regrouped', () => {
    const p = project();
    p.trackFolders = [{ id: 'f', name: 'F', color: '#123', collapsed: false }, null as never, { id: 'empty', name: 'E', color: '#1', collapsed: true }];
    p.tracks[0].folder = 'f';
    p.tracks[2].folder = 'f';
    p.tracks[4].folder = 'ghost';
    normalizeTrackFolders(p);
    expect(p.trackFolders!.map((f) => f.id)).toEqual(['f']);
    expect(names(p)).toBe('T0,T2,T1,T3,T4');
    expect(p.tracks[4].folder).toBeUndefined();
  });
});
