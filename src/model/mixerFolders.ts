/**
 * Mixer folders: organisation only. A strip belongs to a folder when its
 * `group` equals the folder id. Folder mute/solo write the members' own
 * mute/solo, so folders never add an audio concept. Every function returns a
 * new project and leaves its input untouched.
 */
import { uid } from './defaults';
import type { MixerFolder, Project, Strip } from './types';

function edit(project: Project, change: (p: Project & { mixerFolders: MixerFolder[] }) => void): Project {
  const copy = structuredClone(project) as Project & { mixerFolders: MixerFolder[] };
  copy.mixerFolders ??= [];
  change(copy);
  return copy;
}

function editFolder(project: Project, id: string, patch: Partial<MixerFolder>): Project {
  return edit(project, (p) => {
    const folder = p.mixerFolders.find((f) => f.id === id);
    if (folder) Object.assign(folder, patch, { id });
  });
}

export function createFolder(project: Project, name: string, color: string): { project: Project; id: string } {
  const id = uid('fold');
  return { id, project: edit(project, (p) => p.mixerFolders.push({ id, name, color, collapsed: false })) };
}

export const renameFolder = (project: Project, id: string, name: string) => editFolder(project, id, { name });
export const recolorFolder = (project: Project, id: string, color: string) => editFolder(project, id, { color });
export const setFolderCollapsed = (project: Project, id: string, collapsed: boolean) =>
  editFolder(project, id, { collapsed });

export function deleteFolder(project: Project, id: string): Project {
  return edit(project, (p) => {
    p.mixerFolders = p.mixerFolders.filter((f) => f.id !== id);
    p.strips.forEach((s) => {
      if (s.group === id) s.group = '';
    });
  });
}

/** `folderId` '' means "No folder". The master never joins a folder. */
export function moveStripToFolder(project: Project, stripId: number, folderId: string): Project {
  if (stripId === 0) return project;
  if (folderId && !(project.mixerFolders ?? []).some((f) => f.id === folderId)) return project;
  return edit(project, (p) => {
    const strip = p.strips.find((s) => s.id === stripId);
    if (strip) strip.group = folderId;
  });
}

function setMembers(project: Project, id: string, patch: Partial<Strip>): Project {
  return edit(project, (p) => {
    p.strips.forEach((s) => {
      if (s.id !== 0 && s.group === id) Object.assign(s, patch);
    });
  });
}

export const setFolderMute = (project: Project, id: string, mute: boolean) => setMembers(project, id, { mute });
export const setFolderSolo = (project: Project, id: string, solo: boolean) => setMembers(project, id, { solo });

/** The folder a strip sits in; legacy `group` labels with no folder object return null. */
export function folderOf(project: Project, strip: Strip): MixerFolder | null {
  if (!strip.group) return null;
  return (project.mixerFolders ?? []).find((f) => f.id === strip.group) ?? null;
}

export function folderMembers(project: Project, id: string): Strip[] {
  return project.strips.filter((s) => s.id !== 0 && s.group === id);
}

/** What a saved workspace layout stores for folders. */
export function collapsedFolderIds(project: Project): string[] {
  return (project.mixerFolders ?? []).filter((f) => f.collapsed).map((f) => f.id);
}

/** Applies a layout's collapsed list to folders; strips with legacy labels are left alone. */
export function restoreCollapsedFolders(project: Project, collapsed: string[]): Project {
  const set = new Set(collapsed);
  return edit(project, (p) => {
    p.mixerFolders.forEach((f) => {
      f.collapsed = set.has(f.id);
    });
  });
}
