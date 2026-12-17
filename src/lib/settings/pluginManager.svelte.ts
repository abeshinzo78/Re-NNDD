import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { confirmDialog } from '$lib/dialogs';
import { pluginInstallFromZip, pluginListInstalled, pluginUninstall } from '$lib/plugins/api';
import { disablePlugin, enablePlugin } from '$lib/plugins/host';
import type { PluginInfo } from '$lib/plugins/types';
import { resetRawSetting, setRawSetting } from '$lib/stores/settings.svelte';
import type { SettingsNotice } from './notice';

/** プラグインの ZIP を選ばせる。キャンセルされたら null */
async function pickPluginZip(): Promise<string | null> {
  const selected = await openDialog({
    multiple: false,
    directory: false,
    filters: [{ name: 'Plugin ZIP', extensions: ['zip'] }],
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

/** 設定ページの「プラグイン」セクションの状態と操作 */
export class PluginManager {
  list = $state<PluginInfo[]>([]);
  loaded = $state(false);
  busyId = $state<string | null>(null);
  message = $state<SettingsNotice | null>(null);

  async refresh() {
    try {
      this.list = await pluginListInstalled();
      this.loaded = true;
    } catch (e) {
      this.message = { kind: 'error', text: `プラグイン一覧の取得失敗: ${e}` };
    }
  }

  async toggle(info: PluginInfo, next: boolean) {
    this.busyId = info.pluginId;
    this.message = null;
    try {
      if (next) {
        await enablePlugin(info);
      } else {
        await disablePlugin(info.pluginId);
      }
      await this.refresh();
      this.message = {
        kind: 'ok',
        text: next
          ? `${info.name} を有効化しました (リロードで反映されることがあります)`
          : `${info.name} を無効化しました`,
      };
    } catch (e) {
      this.message = { kind: 'error', text: `操作失敗: ${e}` };
    } finally {
      this.busyId = null;
    }
  }

  async uninstall(info: PluginInfo) {
    if (
      !(await confirmDialog(`プラグイン「${info.name}」をアンインストールします。よろしいですか?`))
    )
      return;
    this.busyId = info.pluginId;
    this.message = null;
    try {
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
    } catch (e) {
      this.message = { kind: 'error', text: `アンインストール失敗: ${e}` };
    } finally {
      this.busyId = null;
    }
  }

  async installFromZip() {
    this.message = null;
    try {
      const selected = await pickPluginZip();
      if (selected === null) return;
      const installed = await pluginInstallFromZip(selected, false);
      this.message = {
        kind: 'ok',
        text: `${installed.name} (${installed.version}) をインストールしました。設定の「有効化」をオンにすると次回ロードされます。`,
      };
      await this.refresh();
    } catch (e) {
      const msg = String(e);
      if (msg.includes('already installed')) {
        if (
          await confirmDialog('同じ ID のプラグインが既にインストールされています。上書きしますか?')
        ) {
          try {
            const selected = await pickPluginZip();
            if (selected === null) return;
            const installed = await pluginInstallFromZip(selected, true);
            this.message = {
              kind: 'ok',
              text: `${installed.name} を上書きインストールしました`,
            };
            await this.refresh();
          } catch (e2) {
            this.message = { kind: 'error', text: `上書き失敗: ${e2}` };
          }
        }
      } else {
        this.message = { kind: 'error', text: `インストール失敗: ${e}` };
      }
    }
  }

  async changeSetting(key: string, value: string) {
    try {
      await setRawSetting(key, value);
    } catch (e) {
      this.message = { kind: 'error', text: `プラグイン設定の保存失敗: ${e}` };
    }
  }

  async resetSetting(key: string) {
    try {
      await resetRawSetting(key);
    } catch (e) {
      this.message = { kind: 'error', text: `プラグイン設定のリセット失敗: ${e}` };
    }
  }
}
