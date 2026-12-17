import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { PulseSnapshot, TransitionPayload } from "../lib/types";
import { onTick, onTransition } from "../lib/events";
import { formatCountdown, normalizeEngineClock } from "../lib/format";

/**
 * 节奏快照 store：数据源是 Rust 引擎，窗口只订阅不持有。
 * init() 由各窗口入口调用一次。
 */
export const usePulseStore = defineStore("pulse", () => {
  const snapshot = ref<PulseSnapshot | null>(null);
  /** 最近一次切换，用于窗口做闪烁动画 */
  const lastTransition = ref<TransitionPayload | null>(null);
  const inited = ref(false);

  /** 引擎 now 字段未补零（如 "15:7:3"），入库前统一为 "HH:MM:SS" */
  function normalize(s: PulseSnapshot): PulseSnapshot {
    return { ...s, now: normalizeEngineClock(s.now) };
  }

  async function init() {
    if (inited.value) return;
    inited.value = true;
    snapshot.value = normalize(await invoke<PulseSnapshot>("get_snapshot"));
    await onTick((s) => {
      snapshot.value = normalize(s);
    });
    await onTransition((t) => {
      lastTransition.value = t;
      snapshot.value = normalize(t.to);
    });
  }

  async function skipCurrentBlock() {
    await invoke("skip_current_block");
  }

  async function setRunning(running: boolean) {
    await invoke("set_running", { running });
  }

  async function pomodoroAction(
    action: "start" | "pause" | "resume" | "next" | "skip" | "reset" | "reset_all",
  ) {
    await invoke("pomodoro_action", { action });
  }

  async function setPomodoroNote(note: string | null) {
    await invoke("set_pomodoro_note", { note });
  }

  const running = computed(() => snapshot.value?.running ?? false);
  const mode = computed(() => snapshot.value?.mode ?? "schedule");
  const pomodoro = computed(() => snapshot.value?.pomodoro ?? null);
  const state = computed(() => snapshot.value?.state ?? null);
  /** 空闲/停止时用 gruvbox 中性灰 */
  const color = computed(() => state.value?.color ?? "#928374");
  const countdownText = computed(() =>
    snapshot.value ? formatCountdown(snapshot.value.remainingSecs) : "--:--",
  );
  const isIdle = computed(() => snapshot.value?.isIdle ?? true);
  const label = computed(() => state.value?.label ?? "自由时间");
  const emoji = computed(() => state.value?.emoji ?? "🌙");
  /** 当前块备注（时间表里配置的，非空才显示） */
  const blockNote = computed(() => {
    const n = snapshot.value?.blockNote?.trim();
    return n ? n : null;
  });
  /** 引擎本地时钟 "HH:MM:SS"，跟随系统时区 */
  const engineNow = computed(() => snapshot.value?.now ?? null);

  return {
    snapshot,
    lastTransition,
    init,
    skipCurrentBlock,
    setRunning,
    pomodoroAction,
    setPomodoroNote,
    running,
    mode,
    pomodoro,
    state,
    color,
    countdownText,
    isIdle,
    label,
    emoji,
    blockNote,
    engineNow,
  };
});
