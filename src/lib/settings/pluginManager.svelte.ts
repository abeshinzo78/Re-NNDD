import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { confirmDialog } from '$lib/dialogs';
import { pluginInstallFromZip, pluginListInstalled, pluginUninstall } from '$lib/plugins/api';
import { disablePlugin, enablePlugin } from '$lib/plugins/host';
import type { PluginInfo } from '$lib/plugins/types';
import { resetRawSetting, setRawSetting } from '$lib/stores/settings.svelte';
import type { SettingsNotice } from './notice';

async function pickPluginZip(): Promise<string | null> {
  const selected = await openDialog({
    multiple: false,
    directory: false,
    filters: [{ name: 'Plugin ZIP', extensions: ['zip'] }],
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export class PluginManager {
  list = $state<PluginInfo[]>([]);
  loaded = $state(false);
  busyId = $state<string | null>(null);
  message = $state<SettingsNotice | null>(null);

  async #try(failure: string, fn: () => Promise<unknown>) {
    try {
      await fn();
    } catch (e) {
      this.message = { kind: 'error', text: `${failure}: ${e}` };
    }
  }

  async #busy(info: PluginInfo, failure: string, fn: () => Promise<void>) {
    this.busyId = info.pluginId;
    this.message = null;
    await this.#try(failure, fn);
    this.busyId = null;
  }

  refresh() {
    return this.#try('プラグイン一覧の取得失敗', async () => {
      this.list = await pluginListInstalled();
      this.loaded = true;
    });
  }

  toggle(info: PluginInfo, next: boolean) {
    return this.#busy(info, '操作失敗', async () => {
      await (next ? enablePlugin(info) : disablePlugin(info.pluginId));
      await this.refresh();
      this.message = {
        kind: 'ok',
        text: next
          ? `${info.name} を有効化しました (リロードで反映されることがあります)`
          : `${info.name} を無効化しました`,
      };
    });
  }

  async uninstall(info: PluginInfo) {
    if (
      !(await confirmDialog(`プラグイン「${info.name}」をアンインストールします。よろしいですか?`))
    )
      return;
    await this.#busy(info, 'アンインストール失敗', async () => {
      if (info.enabled) {
        try {
          await disablePlugin(info.pluginId);
        } catch (e) {
          this.message = {
            kind: 'error',
            text: `無効化に失敗したためアンインストールを中止しました: ${e}`,
          };
          return;
        }
      }
      await pluginUninstall(info.pluginId);
      await this.refresh();
      this.message = { kind: 'ok', text: `${info.name} をアンインストールしました` };
    });
  }

  async #install(zip: string, overwrite: boolean, ok: (installed: PluginInfo) => string) {
    const installed = await pluginInstallFromZip(zip, overwrite);
    this.message = { kind: 'ok', text: ok(installed) };
    await this.refresh();
  }

  async installFromZip() {
    this.message = null;
    let zip: string | null = null;
    try {
      zip = await pickPluginZip();
      if (zip === null) return;
      await this.#install(
        zip,
        false,
        (p) =>
          `${p.name} (${p.version}) をインストールしました。設定の「有効化」をオンにすると次回ロードされます。`,
      );
    } catch (e) {
      if (zip === null || !String(e).includes('already installed')) {
        this.message = { kind: 'error', text: `インストール失敗: ${e}` };
      } else if (
        await confirmDialog('同じ ID のプラグインが既にインストールされています。上書きしますか?')
      ) {
        const chosen = zip;
        await this.#try('上書き失敗', () =>
          this.#install(chosen, true, (p) => `${p.name} を上書きインストールしました`),
        );
      }
    }
  }

  changeSetting(key: string, value: string) {
    return this.#try('プラグイン設定の保存失敗', () => setRawSetting(key, value));
  }

  resetSetting(key: string) {
    return this.#try('プラグイン設定のリセット失敗', () => resetRawSetting(key));
  }
}
