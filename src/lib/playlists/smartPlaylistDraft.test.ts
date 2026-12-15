import { describe, expect, test } from 'vitest';
import type { SmartPlaylist } from '$lib/stores/smartPlaylists';
import { draftFromPlaylist, filterFromDraft, parseCsv } from './smartPlaylistDraft';

const playlist: SmartPlaylist = {
  id: 'sp1',
  name: '長めのボカロ',
  description: 'メモ',
  createdAt: 0,
  updatedAt: 0,
  filter: {
    q: 'VOCALOID',
    tags: ['ボカロ', '名作'],
    tagsAny: ['替え歌'],
    uploaderId: '123',
    uploaderType: 'channel',
    minDuration: 180,
    sortBy: 'view_count',
    sortOrder: 'asc',
    limit: 20,
  },
};

describe('draftFromPlaylist', () => {
  test('new playlist starts empty', () => {
    expect(draftFromPlaylist(null)).toEqual({
      name: '',
      description: '',
      q: '',
      tagsAnd: '',
      tagsOr: '',
      uploaderId: '',
      uploaderType: 'user',
      minDuration: null,
      maxDuration: null,
      sortBy: 'posted_at',
      sortOrder: 'desc',
      limit: null,
    });
  });

  test('existing playlist fills the form', () => {
    expect(draftFromPlaylist(playlist)).toEqual({
      name: '長めのボカロ',
      description: 'メモ',
      q: 'VOCALOID',
      tagsAnd: 'ボカロ, 名作',
      tagsOr: '替え歌',
      uploaderId: '123',
      uploaderType: 'channel',
      minDuration: 180,
      maxDuration: null,
      sortBy: 'view_count',
      sortOrder: 'asc',
      limit: 20,
    });
  });

  test('library-only sort keys fall back to posted_at', () => {
    const draft = draftFromPlaylist({ ...playlist, filter: { sortBy: 'downloaded_at' } });
    expect(draft.sortBy).toBe('posted_at');
  });
});

describe('filterFromDraft', () => {
  test('round-trips the form values', () => {
    expect(filterFromDraft(draftFromPlaylist(playlist))).toEqual({
      q: 'VOCALOID',
      tags: ['ボカロ', '名作'],
      tagsAny: ['替え歌'],
      uploaderId: '123',
      uploaderType: 'channel',
      minDuration: 180,
      maxDuration: undefined,
      sortBy: 'view_count',
      sortOrder: 'asc',
      limit: 20,
    });
  });
});

describe('parseCsv', () => {
  test('trims and drops empty entries', () => {
    expect(parseCsv(' a, b ,,c, ')).toEqual(['a', 'b', 'c']);
    expect(parseCsv('')).toEqual([]);
  });
});
