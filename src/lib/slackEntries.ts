import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

export interface SlackWebEntry {
  id: "weread" | "xhs";
  label: string;
  url: string;
  desc: string;
}

/** 摸鱼网页入口：id 与 Rust 侧 windows::WEB_ENTRIES 白名单一一对应 */
export const SLACK_WEB_ENTRIES: readonly SlackWebEntry[] = [
  {
    id: "weread",
    label: "微信读书",
    url: "https://weread.qq.com/",
    desc: "独立窗口登录一次免登 · ⌘← 后退 · ⌘R 刷新",
  },
  {
    id: "xhs",
    label: "小红书",
    url: "https://www.xiaohongshu.com/",
    desc: "独立窗口登录一次免登 · ⌘← 后退 · ⌘R 刷新",
  },
] as const;

export function openWebEntryInApp(id: SlackWebEntry["id"]): Promise<void> {
  return invoke("open_web_entry", { id });
}

export function openWebEntryInBrowser(url: string): Promise<void> {
  return openUrl(url);
}

export function openSlackGame(mini = true): Promise<void> {
  return invoke("toggle_game", { mini });
}

export function openGameResourceDir(): Promise<void> {
  return invoke("open_game_dir");
}
