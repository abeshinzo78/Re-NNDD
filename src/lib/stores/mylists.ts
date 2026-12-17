import { writeJsonSafe } from './localStorageJson';
import { createPersistedCollection, rand36 } from './persistedStore';

export type MylistVideo = {
  videoId: string;
  title: string;
  thumbnailUrl?: string;
  lengthSeconds?: number;
  viewCounter?: number;
  uploaderName?: string;
  addedAt: number;
};

export type Mylist = {
  id: string;
  name: string;
  builtin?: boolean;
  createdAt: number;
  updatedAt: number;
  items: MylistVideo[];
};

const KEY = 'nndd:mylists';
const SAVED_ID = 'saved';

function defaultMylists(): Mylist[] {
  const now = Date.now();
  return [
    { id: SAVED_ID, name: 'マイリスト', builtin: true, createdAt: now, updatedAt: now, items: [] },
  ];
}

function reviveMylists(parsed: unknown): Mylist[] {
  if (!Array.isArray(parsed) || parsed.length === 0) return defaultMylists();
  const list = parsed as Mylist[];
  if (!list.some((m) => m.id === SAVED_ID)) list.unshift(defaultMylists()[0]);
  const renamed = list.filter((m) => m.id === SAVED_ID && m.builtin && m.name === '保存済み');
  for (const m of renamed) m.name = 'マイリスト';
  if (renamed.length > 0) writeJsonSafe(KEY, list);
  return list;
}

const {
  read: listMylists,
  write,
  subscribe: subscribeMylists,
  getById: getMylist,
  edit,
} = createPersistedCollection<Mylist>({
  key: KEY,
  fallback: defaultMylists,
  validate: reviveMylists,
});
export { subscribeMylists, getMylist, listMylists };

export function createMylist(name: string): Mylist {
  const list = listMylists();
  const now = Date.now();
  const m: Mylist = {
    id: `ml_${now}_${rand36()}`,
    name: name.trim() || '無題のマイリスト',
    createdAt: now,
    updatedAt: now,
    items: [],
  };
  list.push(m);
  write(list);
  return m;
}

export const renameMylist = (id: string, name: string): void =>
  void edit(id, (m) => {
    m.name = name.trim() || m.name;
  });

export const deleteMylist = (id: string): void =>
  write(listMylists().filter((m) => !(m.id === id && !m.builtin)));

export const addToMylist = (id: string, video: Omit<MylistVideo, 'addedAt'>): boolean =>
  !!edit(id, (m) => {
    if (m.items.some((v) => v.videoId === video.videoId)) return false;
    m.items.unshift({ ...video, addedAt: Date.now() });
  });

export const removeFromMylist = (id: string, videoId: string): void =>
  void edit(id, (m) => {
    const before = m.items.length;
    m.items = m.items.filter((v) => v.videoId !== videoId);
    return m.items.length !== before;
  });

export const isInMylist = (id: string, videoId: string): boolean =>
  getMylist(id)?.items.some((v) => v.videoId === videoId) ?? false;

export const mylistsContaining = (videoId: string): string[] =>
  listMylists()
    .filter((m) => m.items.some((v) => v.videoId === videoId))
    .map((m) => m.id);

export const SAVED_MYLIST_ID = SAVED_ID;
