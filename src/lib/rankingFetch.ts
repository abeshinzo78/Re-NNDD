import { invoke } from '@tauri-apps/api/core';
import { extractAndParse, parseServerResponseJson, type ServerResponse } from '$lib/nicoran';

export interface RankingFetchDeps {
  fetchText: (url: string) => Promise<string>;
  sleep: (ms: number) => Promise<void>;
  maxAttempts?: number;
  retryDelayMs?: number;
}

const defaultDeps: RankingFetchDeps = {
  fetchText: (url) => invoke<string>('fetch_ranking_html', { url }),
  sleep: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
};

type RouteResult =
  | { ok: true; parsed: ServerResponse }
  | { ok: false; stage: 'fetch' | 'parse'; error: unknown };

async function tryRoute(
  fetchText: RankingFetchDeps['fetchText'],
  url: string,
  parse: (text: string) => ServerResponse,
): Promise<RouteResult> {
  let text: string;
  try {
    text = await fetchText(url);
  } catch (error) {
    return { ok: false, stage: 'fetch', error };
  }
  try {
    return { ok: true, parsed: parse(text) };
  } catch (error) {
    return { ok: false, stage: 'parse', error };
  }
}

export async function fetchRankingPage(
  genreKey: string,
  term: string,
  page: number,
  deps: RankingFetchDeps = defaultDeps,
): Promise<ServerResponse> {
  const maxAttempts = deps.maxAttempts ?? 3;
  const retryDelayMs = deps.retryDelayMs ?? 800;
  const base = `https://www.nicovideo.jp/ranking/genre/${genreKey}`;
  const htmlUrl = `${base}?${new URLSearchParams({ term, page: String(page) })}`;
  const jsonUrl = `${base}?${new URLSearchParams({ term, page: String(page), responseType: 'json' })}`;

  let lastError: unknown;
  for (let attempt = 1; attempt <= maxAttempts; attempt++) {
    const htmlResult = await tryRoute(deps.fetchText, htmlUrl, (t) => extractAndParse(t).parsed);
    if (htmlResult.ok) return htmlResult.parsed;
    const jsonResult = await tryRoute(deps.fetchText, jsonUrl, parseServerResponseJson);
    if (jsonResult.ok) return jsonResult.parsed;
    if (htmlResult.stage === 'parse' && jsonResult.stage === 'parse') {
      throw htmlResult.error;
    }
    lastError = htmlResult.stage === 'fetch' ? htmlResult.error : jsonResult.error;
    if (attempt < maxAttempts) {
      await deps.sleep(retryDelayMs * attempt);
    }
  }
  throw lastError;
}
