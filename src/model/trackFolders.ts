/**
 * Playlist track folders. A track is in a folder when `Track.folder` is the
 * folder id; members always sit next to each other, right after the first
 * one. Folder mute and solo write the members' own mute and solo, so a
 * folder adds no audio concept. Functions mutate the project they get.
 */
import { uid } from './defaults';
import { reorderTracks } from './tracks';
import type { Project, Track, TrackFolder } from './types';

export function trackFolders(p: Project): TrackFolder[] {
  return p.trackFolders ?? [];
}

export function folderMembers(p: Project, id: string): number[] {
  const out: number[] = [];
  p.tracks.forEach((track, index) => {
    if (track.folder === id) out.push(index);
  });
  return out;
}

/**
 * Drops unknown folder ids and empty folders, then moves every folder's
 * members next to its first member (stable otherwise).
 */
export function regroupTracks(p: Project): void {
  const folders = trackFolders(p).filter((f) => p.tracks.some((t) => t.folder === f.id));
  const known = new Set(folders.map((f) => f.id));
  p.tracks.forEach((track) => {
    if (track.folder && !known.has(track.folder)) delete track.folder;
  });
  p.trackFolders = folders;
  const order: number[] = [];
  const placed = new Set<string>();
  p.tracks.forEach((track, index) => {
    if (!track.folder) {
      order.push(index);
      return;
    }
    if (placed.has(track.folder)) return;
    placed.add(track.folder);
    order.push(...folderMembers(p, track.folder));
  });
  reorderTracks(p, order);
}

/** Groups tracks into a new folder, placed where the first of them is. Returns its id. */
export function createTrackFolder(p: Project, indices: number[], name: string, color: string): string | null {
  const members = [...new Set(indices)].filter((i) => i >= 0 && i < p.tracks.length).sort((a, b) => a - b);
  if (!members.length) return null;
  const id = uid('tf');
  p.trackFolders = [...trackFolders(p), { id, name, color, collapsed: false }];
  for (const index of members) p.tracks[index].folder = id;
  regroupTracks(p);
  return id;
}

/** Adds a track to a folder ('' takes it out of any folder). */
export function setTrackFolder(p: Project, index: number, id: string): void {
  const track = p.tracks[index];
  if (!track) return;
  if (id && !trackFolders(p).some((f) => f.id === id)) return;
  if (id) track.folder = id;
  else delete track.folder;
  regroupTracks(p);
}

/** Removes the folder; its tracks stay where they are. */
export function ungroupFolder(p: Project, id: string): void {
  p.tracks.forEach((track) => {
    if (track.folder === id) delete track.folder;
  });
  p.trackFolders = trackFolders(p).filter((f) => f.id !== id);
}

export function updateTrackFolder(p: Project, id: string, patch: Partial<Omit<TrackFolder, 'id'>>): void {
  const folder = trackFolders(p).find((f) => f.id === id);
  if (folder) Object.assign(folder, patch);
}

/** Mutes or solos every member. */
export function setFolderMembers(p: Project, id: string, patch: Partial<Pick<Track, 'mute' | 'solo'>>): void {
  p.tracks.forEach((track) => {
    if (track.folder === id) Object.assign(track, patch);
  });
}

/** A folder's mute/solo shows on when every member has it on. */
export function folderState(p: Project, id: string): { mute: boolean; solo: boolean; count: number } {
  const members = p.tracks.filter((t) => t.folder === id);
  return {
    mute: members.length > 0 && members.every((t) => t.mute),
    solo: members.length > 0 && members.every((t) => t.solo),
    count: members.length,
  };
}

export type PlaylistRow =
  | { kind: 'folder'; folder: TrackFolder; members: number[] }
  | { kind: 'track'; index: number; folder?: TrackFolder };

/**
 * What the Playlist draws, top to bottom: a header row before each folder's
 * members, members hidden while it is collapsed.
 */
export function playlistRows(p: Project): PlaylistRow[] {
  const folders = new Map(trackFolders(p).map((f) => [f.id, f]));
  const rows: PlaylistRow[] = [];
  const opened = new Set<string>();
  p.tracks.forEach((track, index) => {
    const folder = track.folder ? folders.get(track.folder) : undefined;
    if (!folder) {
      rows.push({ kind: 'track', index });
      return;
    }
    if (!opened.has(folder.id)) {
      opened.add(folder.id);
      rows.push({ kind: 'folder', folder, members: folderMembers(p, folder.id) });
    }
    if (!folder.collapsed) rows.push({ kind: 'track', index, folder });
  });
  return rows;
}

/** Normalizes loaded folders: valid entries only, members grouped. */
export function normalizeTrackFolders(p: Project): void {
  const raw = Array.isArray(p.trackFolders) ? p.trackFolders : [];
  p.trackFolders = raw
    .filter((f): f is TrackFolder => Boolean(f && typeof f.id === 'string' && f.id))
    .map((f) => ({ id: f.id, name: String(f.name ?? 'Folder'), color: String(f.color ?? '#888'), collapsed: Boolean(f.collapsed) }));
  regroupTracks(p);
}
