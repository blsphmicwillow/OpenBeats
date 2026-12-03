import { describe, expect, it } from 'vitest';
import { blankProject } from './defaults';
import {
  collapsedFolderIds,
  createFolder,
  deleteFolder,
  folderOf,
  moveStripToFolder,
  recolorFolder,
  renameFolder,
  restoreCollapsedFolders,
  setFolderCollapsed,
  setFolderMute,
  setFolderSolo,
} from './mixerFolders';

function withFolder() {
  const base = blankProject();
  const { project, id } = createFolder(base, 'Drums', '#f80');
  return { base, id, project: moveStripToFolder(moveStripToFolder(project, 1, id), 2, id) };
}

describe('mixer folders', () => {
  it('create plus move puts the strip in the folder', () => {
    const { base, id, project } = withFolder();
    expect(project.mixerFolders).toEqual([{ id, name: 'Drums', color: '#f80', collapsed: false }]);
    expect(project.strips[1].group).toBe(id);
    expect(folderOf(project, project.strips[2])?.name).toBe('Drums');
    expect(folderOf(project, project.strips[3])).toBeNull();
    expect(base.mixerFolders ?? []).toEqual([]);
    expect(base.strips[1].group).toBe('');
  });

  it('delete moves strips to no folder and removes the folder', () => {
    const { id, project } = withFolder();
    const after = deleteFolder(project, id);
    expect(after.mixerFolders).toEqual([]);
    expect(after.strips.every((s) => s.group === '')).toBe(true);
  });

  it('rename, recolor and collapse change only that folder', () => {
    const { id, project } = withFolder();
    const two = createFolder(project, 'Synths', '#08f');
    let p = renameFolder(two.project, id, 'Kit');
    p = recolorFolder(p, id, '#123');
    p = setFolderCollapsed(p, id, true);
    expect(p.mixerFolders?.[0]).toEqual({ id, name: 'Kit', color: '#123', collapsed: true });
    expect(p.mixerFolders?.[1]).toEqual({ id: two.id, name: 'Synths', color: '#08f', collapsed: false });
  });

  it('folder mute and solo write only member strips', () => {
    const { id, project } = withFolder();
    const muted = setFolderMute(project, id, true);
    expect(muted.strips.filter((s) => s.mute).map((s) => s.id)).toEqual([1, 2]);
    const soloed = setFolderSolo(project, id, true);
    expect(soloed.strips.filter((s) => s.solo).map((s) => s.id)).toEqual([1, 2]);
  });

  it('the master cannot be moved into a folder', () => {
    const { id, project } = withFolder();
    expect(moveStripToFolder(project, 0, id).strips[0].group).toBe('');
  });

  it('moving to an unknown folder is a no-op and "" leaves the folder', () => {
    const { project } = withFolder();
    expect(moveStripToFolder(project, 3, 'nope').strips[3].group).toBe('');
    expect(moveStripToFolder(project, 1, '').strips[1].group).toBe('');
  });

  it('a layout round trip restores collapsed folders', () => {
    const { id, project } = withFolder();
    const saved = collapsedFolderIds(setFolderCollapsed(project, id, true));
    expect(saved).toEqual([id]);
    const restored = restoreCollapsedFolders(project, saved);
    expect(restored.mixerFolders?.[0].collapsed).toBe(true);
    expect(restoreCollapsedFolders(restored, []).mixerFolders?.[0].collapsed).toBe(false);
  });
});
