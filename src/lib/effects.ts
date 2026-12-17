import { createApp } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { PulseState, StateEffectType } from "./types";
import FinaleOverlay from "../components/effects/FinaleOverlay.vue";

/** 播放上下文：播放器依赖这个接口，不直接访问主窗口组件内部 */
export interface EffectContext {
  /** Tauri invoke：震动等窗口物理操作走命令 */
  invoke: typeof invoke;
  /** 触发特效的状态，图标与颜色给特效取材 */
  state: PulseState;
  /** 特效层挂载点（主窗内全窗覆盖的容器，见 App.vue） */
  mount: HTMLElement;
  /** 中断信号：被新的高优先级切换打断或组件卸载时触发 */
  signal?: AbortSignal;
}

export interface EffectDef {
  /** 配置 UI 里的选项文案 */
  label: string;
  /** 完整播放一次特效；结束、被点击跳过或收到中断信号后 resolve */
  play(ctx: EffectContext): Promise<void>;
}

/** 震动固定档：约半秒、6 物理像素 */
const SHAKE_DURATION_MS = 600;
const SHAKE_AMPLITUDE_PX = 6;

/** 窗口震动：Rust 侧 set_position 正弦衰减抖动后复位，命令返回时已复位 */
async function playShake(ctx: EffectContext) {
  if (ctx.signal?.aborted) return;
  await ctx.invoke("shake_main_window", {
    durationMs: SHAKE_DURATION_MS,
    amplitude: SHAKE_AMPLITUDE_PX,
  });
}

/** 结算画面：在独立子节点挂载 FinaleOverlay，结束、点击跳过或中断后清理 */
function playFinale(ctx: EffectContext): Promise<void> {
  if (ctx.signal?.aborted) return Promise.resolve();
  return new Promise((resolve) => {
    const host = document.createElement("div");
    ctx.mount.appendChild(host);
    let cleaned = false;

    const cleanup = () => {
      if (cleaned) return;
      cleaned = true;
      ctx.signal?.removeEventListener("abort", cleanup);
      app.unmount();
      host.remove();
      resolve();
    };

    const app = createApp(FinaleOverlay, {
      state: ctx.state,
      onDone: cleanup,
    });
    ctx.signal?.addEventListener("abort", cleanup, { once: true });
    app.mount(host);
  });
}

/**
 * 特效注册表：新增一种特效只需扩展 StateEffectType 并在此注册播放器，
 * 状态页配置项从这里读取。
 */
export const EFFECT_DEFS: Record<StateEffectType, EffectDef> = {
  shake: { label: "窗口震动", play: playShake },
  finale: { label: "蜘蛛纸牌结算", play: playFinale },
};

/** 配置 UI 渲染选项用：注册表按定义顺序展开 */
export const EFFECT_ENTRIES: { key: StateEffectType; def: EffectDef }[] =
  Object.entries(EFFECT_DEFS).map(([key, def]) => ({
    key: key as StateEffectType,
    def,
  }));

/** 依次播放一串特效；遇到中断立即停止，不存在的特效名跳过 */
export async function playEffects(
  names: readonly string[],
  ctx: EffectContext,
): Promise<void> {
  for (const name of names) {
    if (ctx.signal?.aborted) return;
    const def = EFFECT_DEFS[name as StateEffectType];
    if (def) await def.play(ctx);
  }
}
