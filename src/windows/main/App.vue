<script setup lang="ts">
import {
  computed,
  onBeforeUnmount,
  onMounted,
  shallowRef,
  useTemplateRef,
  watch,
} from "vue";
import { invoke } from "@tauri-apps/api/core";
import { usePulseStore } from "../../stores/pulse";
import { useConfigStore } from "../../stores/config";
import { playEffects } from "../../lib/effects";
import {
  SLACK_WEB_ENTRIES,
  openSlackGame,
  openWebEntryInApp,
} from "../../lib/slackEntries";
import type { PulseState, TimerMode } from "../../lib/types";
import ScheduleView from "./ScheduleView.vue";
import PomodoroView from "./PomodoroView.vue";
import StatesView from "./StatesView.vue";
import SettingsView from "./SettingsView.vue";
import Onboarding from "./Onboarding.vue";
import OverlayScroll from "../../components/OverlayScroll.vue";

const pulse = usePulseStore();
const config = useConfigStore();
const tab = shallowRef<"schedule" | "pomodoro" | "states" | "settings">("schedule");
const quickActionError = shallowRef("");

onMounted(async () => {
  await Promise.all([pulse.init(), config.init()]);
  // 启动时如果上次处于番茄钟模式，默认打开番茄钟页
  if (config.settings?.mode === "pomodoro") {
    tab.value = "pomodoro";
  }
});

const tabs = [
  { key: "schedule", label: "时间表" },
  { key: "pomodoro", label: "番茄钟" },
  { key: "states", label: "状态" },
  { key: "settings", label: "设置" },
] as const;

const running = computed(() => pulse.running);
const activeMode = computed<TimerMode>(
  () => config.settings?.mode ?? pulse.mode ?? "schedule",
);
const isPomodoro = computed(() => activeMode.value === "pomodoro");
const pomo = computed(() => pulse.pomodoro);

/** 停止时整体置灰（gruvbox 中性灰） */
const heroColor = computed(() => (running.value ? pulse.color : "#928374"));
const heroEmoji = computed(() => (running.value ? pulse.emoji : "⏸"));
const heroLabel = computed(() => {
  if (!running.value) return "已停止";
  if (isPomodoro.value && pomo.value?.waitingNext) {
    return `待进入「${pulse.label}」`;
  }
  return pulse.label;
});
const inSlackMode = computed(
  () => running.value && !pulse.isIdle && pulse.state?.kind === "slack",
);

/** 当前时间（引擎本地时钟，跟随系统时区；冒号呼吸） */
const clock = computed(() => {
  const n = pulse.engineNow;
  if (!n) return { hm: "--:--", ss: "", on: false };
  const [h, m, s] = n.split(":");
  return { hm: `${h}:${m}`, ss: s, on: true };
});
const dateText = computed(() => {
  void pulse.engineNow;
  const d = new Date();
  const week = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"][d.getDay()];
  return `${d.getMonth() + 1} 月 ${d.getDate()} 日 · ${week}`;
});

function humanRemain(secs: number): string {
  const m = Math.round(secs / 60);
  if (m >= 60) return `${Math.floor(m / 60)} 小时 ${m % 60} 分`;
  return `${Math.max(m, 0)} 分钟`;
}

const hintLine = computed(() => {
  if (isPomodoro.value) {
    if (!running.value) return "番茄钟模式已就绪 · 点击「开始番茄」或前往「番茄钟」页调整时长";
    if (pomo.value?.waitingNext) {
      return "上一阶段已完成 · 点击「开始下一段」继续";
    }
    const status = pomo.value?.paused ? "已暂停" : pulse.snapshot?.nextAt ? `预计 ${pulse.snapshot.nextAt} 结束` : "计时中";
    const next = pulse.snapshot?.nextStateLabel ? ` · 下一段「${pulse.snapshot.nextStateLabel}」` : "";
    return `${status}${next}`;
  }
  if (!running.value) return "开始后按时间表自动切换 · 停止期间不计时、不提醒";
  const s = pulse.snapshot;
  if (!s) return "";
  if (s.isIdle) {
    return s.nextAt
      ? `${s.nextAt} 进入「${s.nextStateLabel ?? "下一站"}」`
      : "今天没有安排了，享受自由";
  }
  const remain = `剩余 ${humanRemain(s.remainingSecs)}`;
  const until = s.nextAt ? `直到 ${s.nextAt}` : "";
  const then = s.nextStateLabel ? ` · 然后「${s.nextStateLabel}」` : "";
  return `${remain} · ${until}${then}`;
});

async function switchMode(mode: TimerMode) {
  if (activeMode.value === mode) return;
  await config.setTimerMode(mode);
  if (mode === "pomodoro" && tab.value === "schedule") {
    tab.value = "pomodoro";
  } else if (mode === "schedule" && tab.value === "pomodoro") {
    tab.value = "schedule";
  }
}

async function toggleRun() {
  await pulse.setRunning(!running.value);
}

async function runQuickAction(task: () => Promise<void>) {
  quickActionError.value = "";
  try {
    await task();
  } catch (e) {
    quickActionError.value = String(e);
  }
}

/** 特效层挂载点：特效播放器（结算画面等）往里挂 DOM，空着时不拦截任何交互 */
const effectLayer = useTemplateRef<HTMLDivElement>("effectLayer");
type EffectSource = "preview" | "transition";
let currentAbort: AbortController | null = null;
let currentSource: EffectSource | null = null;

function waitMs(ms: number, signal: AbortSignal): Promise<void> {
  if (signal.aborted) return Promise.resolve();
  return new Promise((resolve) => {
    const timer = window.setTimeout(() => {
      signal.removeEventListener("abort", onAbort);
      resolve();
    }, ms);
    const onAbort = () => {
      window.clearTimeout(timer);
      resolve();
    };
    signal.addEventListener("abort", onAbort, { once: true });
  });
}

async function playStateEffects(s: PulseState, source: EffectSource) {
  const names = s.effects ?? [];
  if (names.length === 0 || !effectLayer.value) return;

  if (currentAbort) {
    if (source === "preview" && currentSource === "transition") return;
    currentAbort.abort();
  }

  const controller = new AbortController();
  currentAbort = controller;
  currentSource = source;

  try {
    await invoke("show_main_window");
    await waitMs(60, controller.signal);
    if (controller.signal.aborted || !effectLayer.value) return;
    await playEffects(names, {
      invoke,
      state: s,
      mount: effectLayer.value,
      signal: controller.signal,
    });
  } finally {
    if (currentAbort === controller) {
      currentAbort = null;
      currentSource = null;
    }
  }
}

function handlePreview(s: PulseState) {
  void playStateEffects(s, "preview");
}

onBeforeUnmount(() => {
  currentAbort?.abort();
  currentAbort = null;
  currentSource = null;
});

watch(
  () => pulse.lastTransition,
  (t) => {
    if (!t) return;
    if (t.from === null && t.timeDriven !== true) return;
    if (t.to.isIdle) return;
    const s = t.to.state;
    if (!s || s.kind !== "custom" || s.effectsEnabled === false) return;
    void playStateEffects(s, "transition");
  },
);
</script>

<template>
  <div
    class="flex h-full flex-col bg-base text-primary transition-colors duration-300"
  >
    <!-- 顶部：当前节奏与平级模式切换 -->
    <header
      class="mx-5 mt-5 flex items-center justify-between gap-4 rounded-2xl border border-line bg-surface px-6 py-4 transition-colors duration-300"
    >
      <div class="flex min-w-0 items-center gap-4">
        <div
          class="flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl text-3xl transition-colors duration-300"
          :style="{ backgroundColor: heroColor + '22' }"
        >
          {{ heroEmoji }}
        </div>
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-2">
            <span
              class="text-xl font-semibold transition-colors duration-300"
              :style="{ color: heroColor }"
            >
              {{ heroLabel }}
            </span>
            <span
              v-if="running && pulse.snapshot?.scheduleName"
              class="rounded-full bg-raised/60 px-2.5 py-0.5 text-xs text-secondary"
            >
              {{ pulse.snapshot.scheduleName }}
            </span>
            <span
              v-if="running && pulse.blockNote"
              class="rounded-full border border-line bg-base px-2.5 py-0.5 text-xs text-secondary"
              title="当前备注"
            >
              {{ pulse.blockNote }}
            </span>
          </div>
          <div class="mt-1 text-sm text-secondary">
            {{ hintLine }}
          </div>
          <!-- 摸鱼状态激活时，顶栏直接露出快捷入口 -->
          <div v-if="inSlackMode" class="mt-2 flex flex-wrap items-center gap-1.5">
            <button
              v-for="entry in SLACK_WEB_ENTRIES"
              :key="entry.id"
              class="rounded-lg border border-line bg-base-deep/50 px-2.5 py-1 text-xs text-secondary transition hover:border-accent hover:text-primary"
              @click="runQuickAction(() => openWebEntryInApp(entry.id))"
            >
              {{ entry.label }}
            </button>
            <button
              class="rounded-lg bg-accent px-2.5 py-1 text-xs font-medium text-on-accent transition hover:opacity-90"
              @click="runQuickAction(openSlackGame)"
            >
              摸鱼小游戏
            </button>
            <span v-if="quickActionError" class="text-xs text-danger">
              {{ quickActionError }}
            </span>
          </div>
        </div>
      </div>

      <div class="flex shrink-0 items-center gap-4">
        <!-- 主时钟 / 番茄倒计时显示 -->
        <div class="text-right">
          <template v-if="isPomodoro">
            <div class="tnum text-4xl font-light leading-none tracking-tight">
              {{ pulse.countdownText }}
            </div>
            <div class="tnum mt-1.5 text-xs text-tertiary">
              今日完成 {{ pomo?.completedToday ?? 0 }} 颗 · {{ clock.hm }}
            </div>
          </template>
          <template v-else>
            <div class="tnum text-5xl font-light leading-none tracking-tight">
              <span>{{ clock.hm.split(":")[0] }}</span
              ><span class="colon-blink" :class="{ 'opacity-100': clock.on }">:</span
              ><span>{{ clock.hm.split(":")[1] }}</span>
            </div>
            <div class="tnum mt-1.5 text-xs text-tertiary">
              {{ clock.on ? dateText : "时钟待引擎就绪" }}
            </div>
          </template>
        </div>

        <!-- 模式切换与运行操作 -->
        <div class="flex flex-col items-end gap-2">
          <!-- 平级双模式切换器 -->
          <div class="inline-flex rounded-lg border border-line bg-base-deep/50 p-0.5 text-[11px]">
            <button
              class="rounded-md px-2.5 py-1 transition"
              :class="
                activeMode === 'schedule'
                  ? 'bg-raised font-medium text-primary'
                  : 'text-tertiary hover:text-secondary'
              "
              @click="switchMode('schedule')"
            >
              时间表
            </button>
            <button
              class="rounded-md px-2.5 py-1 transition"
              :class="
                activeMode === 'pomodoro'
                  ? 'bg-raised font-medium text-primary'
                  : 'text-tertiary hover:text-secondary'
              "
              @click="switchMode('pomodoro')"
            >
              番茄钟
            </button>
          </div>

          <div class="flex items-center gap-1.5">
            <!-- 番茄钟专属快捷按钮 -->
            <template v-if="isPomodoro && running">
              <button
                v-if="pomo?.waitingNext"
                class="rounded-xl bg-success px-3.5 py-1.5 text-xs font-semibold text-base-deep transition hover:opacity-90"
                @click="pulse.pomodoroAction('next')"
              >
                开始下一段
              </button>
              <button
                v-else-if="pomo?.paused"
                class="rounded-xl bg-success px-3.5 py-1.5 text-xs font-semibold text-base-deep transition hover:opacity-90"
                @click="pulse.pomodoroAction('resume')"
              >
                继续
              </button>
              <button
                v-else
                class="rounded-xl border border-line bg-raised/40 px-3 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
                @click="pulse.pomodoroAction('pause')"
              >
                暂停
              </button>
              <button
                class="rounded-xl border border-line bg-raised/40 px-3 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
                title="跳过当前番茄阶段"
                @click="pulse.pomodoroAction('skip')"
              >
                跳过
              </button>
            </template>

            <button
              v-else-if="!isPomodoro && running && !pulse.isIdle"
              class="rounded-xl border border-line bg-raised/40 px-3 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
              title="本块剩余时间静默，下一块照常"
              @click="pulse.skipCurrentBlock()"
            >
              跳过此段
            </button>

            <button
              v-if="running"
              class="rounded-xl border border-line bg-raised/40 px-3.5 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
              @click="toggleRun"
            >
              停止
            </button>
            <button
              v-else
              class="rounded-xl bg-success px-4 py-1.5 text-xs font-semibold text-base-deep transition hover:opacity-90"
              @click="toggleRun"
            >
              {{ isPomodoro ? "开始番茄" : "开始节奏" }}
            </button>
          </div>
        </div>
      </div>
    </header>

    <!-- 四平级 Tabs -->
    <nav class="mx-5 mt-4 flex gap-1 rounded-xl bg-surface/60 p-1 text-sm">
      <button
        v-for="t in tabs"
        :key="t.key"
        class="flex-1 rounded-lg px-4 py-2 transition"
        :class="
          tab === t.key
            ? 'bg-raised font-medium text-primary'
            : 'text-secondary hover:text-primary'
        "
        @click="tab = t.key"
      >
        {{ t.label }}
      </button>
    </nav>

    <!-- 内容区：悬浮滚动条 -->
    <main class="min-h-0 flex-1 px-5 py-4">
      <OverlayScroll>
        <ScheduleView v-if="tab === 'schedule'" />
        <PomodoroView v-else-if="tab === 'pomodoro'" />
        <StatesView v-else-if="tab === 'states'" @preview="handlePreview" />
        <SettingsView v-else />
      </OverlayScroll>
    </main>

    <!-- 首次启动引导 -->
    <Onboarding v-if="config.settings && !config.settings.onboarded" />

    <!-- 特效层：特效播放器的挂载容器（结算画面等），平时不拦截任何交互 -->
    <div ref="effectLayer" class="pointer-events-none fixed inset-0 z-50"></div>
  </div>
</template>
