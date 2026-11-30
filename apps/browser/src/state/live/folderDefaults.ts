import { restoredFolder, SITE_TABS_NAME } from "./siteHost";
import type { LiveFolder, LiveFolderKind, LiveSourceId } from "./types";

export const FOLDER_DEFAULTS: Record<LiveFolderKind, { name: string; sources: LiveSourceId[] }> = {
  pullRequests: { name: "Pull Requests", sources: ["github"] },
  documents: { name: "Documents", sources: ["notion"] },
  siteTabs: { name: SITE_TABS_NAME, sources: [] },
};

export const FOLDER_OPTION_DEFAULTS = { groupStacks: true, showCompleted: true, hiddenRepos: [] as string[], showNewRepos: true, shownRepos: [] as string[] } satisfies Partial<LiveFolder>;

export const restoredFolders = (folders: Record<string, LiveFolder> = {}) =>
  Object.fromEntries(Object.entries(folders).map(([id, f]) => [id, restoredFolder({ ...FOLDER_OPTION_DEFAULTS, ...f })]));
