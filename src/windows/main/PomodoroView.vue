<script setup lang="ts">
import { computed, ref, shallowRef, watch } from "vue";
import { useConfigStore } from "../../stores/config";
import { usePulseStore } from "../../stores/pulse";
import type { PomodoroPhase, PomodoroSettings } from "../../lib/types";
import { formatCountdown } from "../../lib/format";

const config = useConfigStore();
const pulse = usePulseStore();

interface PomodoroPreset {
  key: string;
  name: string;
  desc: string;
  focusMins: number;
  shortBreakMins: number;
  longBreakMins: number;
  longBreakInterval: number;
}

const PRESETS: readonly PomodoroPreset[] = [
  {
    key: "classic",
    name: "经典番茄",
    desc: "25 分专注 · 5 分短休 · 每 4 轮 15 分长休",
    focusMins: 25,
    shortBreakMins: 5,
    longBreakMins: 15,
    longBreakInterval: 4,
  },
  {
    key: "deep",
    name: "深度专注",
    desc: "50 分专注 · 10 分短休 · 每 2 轮 20 分长休",
    focusMins: 50,
    shortBreakMins: 10,
    longBreakMins: 20,
    longBreakInterval: 2,
  },
  {
    key: "sprint",
    name: "轻量冲刺",
    desc: "15 分专注 · 3 分短休 · 每 4 轮 10 分长休",
    focusMins: 15,
    shortBreakMins: 3,
    longBreakMins: 10,
    longBreakInterval: 4,
  },
];

const PHASE_LABELS: Record<PomodoroPhase, string> = {
  focus: "专注阶段",
  shortBreak: "短休息",
  longBreak: "长休息",
};

const DEFAULT_POMODORO: PomodoroSettings = {
  focusMins: 25,
  shortBreakMins: 5,
  longBreakMins: 15,
  longBreakInterval: 4,
  focusStateId: null,
  shortBreakStateId: null,
  longBreakStateId: null,
  autoAdvance: true,
};

const working = ref<PomodoroSettings>({ ...DEFAULT_POMODORO });
const noteDraft = shallowRef("");
const saveError = shallowRef("");
const savedHint = shallowRef(false);

const serverPomodoro = computed<PomodoroSettings>(
  () => config.settings?.pomodoro ?? DEFAULT_POMODORO,
);

const dirty = computed(
  () => JSON.stringify(working.value) !== JSON.stringify(serverPomodoro.value),
);

function resetFromConfig() {
  if (dirty.value) return;
  working.value = JSON.parse(JSON.stringify(serverPomodoro.value));
}

watch(serverPomodoro, resetFromConfig, { immediate: true, deep: true });

watch(
  () => pulse.pomodoro?.note,
  (n) => {
    noteDraft.value = n ?? "";
  },
  { immediate: true },
);

const isPomodoroMode = computed(() => config.settings?.mode === "pomodoro");
const pomo = computed(() => pulse.pomodoro);
const phaseLabel = computed(() =>
  pomo.value ? PHASE_LABELS[pomo.value.phase] : "专注阶段",
);
const displayCountdown = computed(() => {
  if (isPomodoroMode.value && pulse.snapshot) {
    return formatCountdown(pulse.snapshot.remainingSecs);
  }
  return formatCountdown(working.value.focusMins * 60);
});

const totalRounds = computed(() =>
  isPomodoroMode.value && pomo.value
    ? pomo.value.totalRounds
    : working.value.longBreakInterval,
);

const currentRound = computed(() =>
  isPomodoroMode.value && pomo.value ? pomo.value.round : 1,
);

function applyPreset(p: PomodoroPreset) {
  working.value = {
    ...working.value,
    focusMins: p.focusMins,
    shortBreakMins: p.shortBreakMins,
    longBreakMins: p.longBreakMins,
    longBreakInterval: p.longBreakInterval,
  };
}

async function activateAndStart() {
  saveError.value = "";
  try {
    if (dirty.value) {
      await save();
      if (saveError.value) return;
    }
    if (!isPomodoroMode.value) {
      await config.setTimerMode("pomodoro");
    }
    await pulse.pomodoroAction("start");
  } catch (e) {
    saveError.value = String(e);
  }
}

async function runAction(
  action: "start" | "pause" | "resume" | "next" | "skip" | "reset" | "reset_all",
) {
  saveError.value = "";
  try {
    await pulse.pomodoroAction(action);
  } catch (e) {
    saveError.value = String(e);
  }
}

async function commitNote() {
  await pulse.setPomodoroNote(noteDraft.value.trim() || null);
}

async function save() {
  saveError.value = "";
  savedHint.value = false;
  const w = working.value;
  if (!Number.isInteger(w.focusMins) || w.focusMins < 1 || w.focusMins > 180) {
    saveError.value = "专注时长需在 1 ~ 180 分钟之间";
    return;
  }
  if (!Number.isInteger(w.shortBreakMins) || w.shortBreakMins < 1 || w.shortBreakMins > 60) {
    saveError.value = "短休息时长需在 1 ~ 60 分钟之间";
    return;
  }
  if (!Number.isInteger(w.longBreakMins) || w.longBreakMins < 1 || w.longBreakMins > 120) {
    saveError.value = "长休息时长需在 1 ~ 120 分钟之间";
    return;
  }
  if (
    !Number.isInteger(w.longBreakInterval) ||
    w.longBreakInterval < 1 ||
    w.longBreakInterval > 12
  ) {
    saveError.value = "长休息间隔需在 1 ~ 12 轮之间";
    return;
  }
  try {
    await config.savePomodoroSettings(JSON.parse(JSON.stringify(w)));
    savedHint.value = true;
    window.setTimeout(() => {
      savedHint.value = false;
    }, 1800);
  } catch (e) {
    saveError.value = String(e);
  }
}
</script>

<template>
  <div class="space-y-4 pb-4">
    <!-- 实时控制面板 -->
    <section class="rounded-2xl border border-line bg-surface p-5">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div class="flex items-center gap-2">
            <h3 class="text-sm font-medium text-secondary">番茄钟控制台</h3>
            <span
              class="rounded-full px-2.5 py-0.5 text-xs font-medium"
              :class="
                isPomodoroMode
                  ? 'bg-accent/20 text-accent'
                  : 'bg-raised/60 text-tertiary'
              "
            >
              {{ isPomodoroMode ? "当前生效模式" : "未启用（当前为时间表模式）" }}
            </span>
          </div>
          <p class="mt-1 text-xs text-tertiary">
            与「时间表」完全平级：共享状态体系、迷你悬浮窗、休息屏、系统通知与自定义加强特效
          </p>
        </div>

        <div class="text-right">
          <div class="text-xs text-tertiary">今日已完成</div>
          <div class="tnum text-xl font-semibold text-primary">
            {{ pomo?.completedToday ?? 0 }} <span class="text-xs font-normal text-tertiary">颗番茄</span>
          </div>
        </div>
      </div>

      <div class="mt-4 flex flex-wrap items-center justify-between gap-5 rounded-xl border border-line bg-base-deep/40 px-5 py-4">
        <div>
          <div class="flex items-center gap-2 text-xs text-secondary">
            <span class="font-medium text-primary">{{ phaseLabel }}</span>
            <span>·</span>
            <span>第 {{ currentRound }} / {{ totalRounds }} 轮</span>
            <span
              v-if="isPomodoroMode && pomo?.waitingNext"
              class="rounded bg-warning/20 px-1.5 py-0.5 text-warning"
            >
              等待手动进入下一段
            </span>
            <span
              v-else-if="isPomodoroMode && pulse.running && pomo?.paused"
              class="rounded bg-raised px-1.5 py-0.5 text-secondary"
            >
              已暂停
            </span>
          </div>

          <div class="tnum mt-1 text-5xl font-light leading-none tracking-tight text-primary">
            {{ displayCountdown }}
          </div>

          <!-- 轮次进度点 -->
          <div class="mt-3 flex items-center gap-1.5">
            <span
              v-for="i in totalRounds"
              :key="i"
              class="h-2 rounded-full transition-all"
              :class="
                i < currentRound
                  ? 'w-5 bg-success'
                  : i === currentRound
                    ? 'w-7 bg-accent'
                    : 'w-2 bg-raised'
              "
            />
          </div>
        </div>

        <!-- 控制按钮组 -->
        <div class="flex flex-wrap items-center gap-2">
          <button
            v-if="!isPomodoroMode || !pulse.running"
            class="rounded-xl bg-accent px-5 py-2.5 text-sm font-semibold text-on-accent transition hover:opacity-90"
            @click="activateAndStart"
          >
            {{ isPomodoroMode ? "开始番茄钟" : "切换到番茄钟并开始" }}
          </button>

          <template v-else>
            <button
              v-if="pomo?.waitingNext"
              class="rounded-xl bg-success px-5 py-2.5 text-sm font-semibold text-base-deep transition hover:opacity-90"
              @click="runAction('next')"
            >
              开始下一段
            </button>
            <button
              v-else-if="pomo?.paused"
              class="rounded-xl bg-success px-5 py-2.5 text-sm font-semibold text-base-deep transition hover:opacity-90"
              @click="runAction('resume')"
            >
              继续倒计时
            </button>
            <button
              v-else
              class="rounded-xl border border-line bg-raised/60 px-4 py-2 text-xs font-medium text-primary transition hover:bg-raised"
              @click="runAction('pause')"
            >
              暂停
            </button>

            <button
              class="rounded-xl border border-line bg-base-deep/50 px-3.5 py-2 text-xs text-secondary transition hover:bg-raised hover:text-primary"
              @click="runAction('skip')"
            >
              跳过本段
            </button>
            <button
              class="rounded-xl border border-line bg-base-deep/50 px-3.5 py-2 text-xs text-secondary transition hover:bg-raised hover:text-primary"
              @click="runAction('reset')"
            >
              重置本段
            </button>
            <button
              class="rounded-xl border border-line bg-base-deep/50 px-3.5 py-2 text-xs text-tertiary transition hover:border-danger hover:text-danger"
              title="回到第 1 轮专注重新开始"
              @click="runAction('reset_all')"
            >
              重置轮次
            </button>
          </template>
        </div>
      </div>

      <!-- 当前任务备注 -->
      <div class="mt-3 flex items-center gap-2.5">
        <label class="shrink-0 text-xs text-secondary">当前专注事项</label>
        <input
          v-model="noteDraft"
          type="text"
          maxlength="40"
          placeholder="可选，例如：写接口文档 / 改游戏渲染（同步显示在顶栏、迷你窗和休息屏）"
          class="h-8 flex-1 rounded-lg border border-line bg-base-deep/50 px-3 text-xs text-primary outline-none placeholder:text-tertiary/70 focus:border-accent"
          @blur="commitNote"
          @keydown.enter="commitNote"
        />
        <button
          class="rounded-lg border border-line bg-base-deep/40 px-3 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
          @click="commitNote"
        >
          更新备注
        </button>
      </div>
    </section>

    <!-- 快捷预设 -->
    <section class="rounded-2xl border border-line bg-surface p-5">
      <h3 class="text-sm font-medium text-secondary">快捷预设</h3>
      <p class="mt-0.5 text-xs text-tertiary">
        点击一键填入下方参数，可继续按个人习惯微调后保存
      </p>
      <div class="mt-3 grid grid-cols-1 gap-2.5 sm:grid-cols-3">
        <button
          v-for="p in PRESETS"
          :key="p.key"
          class="rounded-xl border border-line bg-base-deep/30 p-3 text-left transition hover:border-accent hover:bg-raised/40"
          @click="applyPreset(p)"
        >
          <div class="text-sm font-medium text-primary">{{ p.name }}</div>
          <div class="mt-1 text-xs text-tertiary">{{ p.desc }}</div>
        </button>
      </div>
    </section>

    <!-- 全参数自定义配置 -->
    <section class="rounded-2xl border border-line bg-surface p-5">
      <h3 class="text-sm font-medium text-secondary">番茄钟参数与状态绑定</h3>
      <p class="mt-0.5 text-xs text-tertiary">
        每个阶段可自由设定时长和绑定的状态（绑「休息」弹休息屏，绑「摸鱼」露出摸鱼工具，绑「自定义」触发加强特效）
      </p>

      <div class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
        <!-- 专注阶段 -->
        <div class="rounded-xl border border-line bg-base-deep/30 p-3.5">
          <div class="text-xs font-medium text-primary">专注阶段</div>
          <div class="mt-2.5 flex items-center gap-3">
            <label class="flex items-center gap-1.5 text-xs text-secondary">
              时长
              <input
                v-model.number="working.focusMins"
                type="number"
                min="1"
                max="180"
                class="tnum h-8 w-16 rounded-lg border border-line bg-base-deep/60 px-2 text-center text-sm text-primary outline-none focus:border-accent"
              />
              分钟
            </label>
            <label class="flex flex-1 items-center gap-1.5 text-xs text-secondary">
              状态
              <select
                v-model="working.focusStateId"
                class="h-8 min-w-0 flex-1 rounded-lg border border-line bg-surface px-2 text-xs text-primary outline-none"
              >
                <option :value="null">自动匹配（首个认真状态）</option>
                <option v-for="s in config.states" :key="s.id" :value="s.id">
                  {{ s.emoji ? `${s.emoji} ` : "" }}{{ s.label }}
                </option>
              </select>
            </label>
          </div>
        </div>

        <!-- 短休息阶段 -->
        <div class="rounded-xl border border-line bg-base-deep/30 p-3.5">
          <div class="text-xs font-medium text-primary">短休息阶段</div>
          <div class="mt-2.5 flex items-center gap-3">
            <label class="flex items-center gap-1.5 text-xs text-secondary">
              时长
              <input
                v-model.number="working.shortBreakMins"
                type="number"
                min="1"
                max="60"
                class="tnum h-8 w-16 rounded-lg border border-line bg-base-deep/60 px-2 text-center text-sm text-primary outline-none focus:border-accent"
              />
              分钟
            </label>
            <label class="flex flex-1 items-center gap-1.5 text-xs text-secondary">
              状态
              <select
                v-model="working.shortBreakStateId"
                class="h-8 min-w-0 flex-1 rounded-lg border border-line bg-surface px-2 text-xs text-primary outline-none"
              >
                <option :value="null">自动匹配（首个休息状态）</option>
                <option v-for="s in config.states" :key="s.id" :value="s.id">
                  {{ s.emoji ? `${s.emoji} ` : "" }}{{ s.label }}
                </option>
              </select>
            </label>
          </div>
        </div>

        <!-- 长休息阶段 -->
        <div class="rounded-xl border border-line bg-base-deep/30 p-3.5">
          <div class="text-xs font-medium text-primary">长休息阶段</div>
          <div class="mt-2.5 flex items-center gap-3">
            <label class="flex items-center gap-1.5 text-xs text-secondary">
              时长
              <input
                v-model.number="working.longBreakMins"
                type="number"
                min="1"
                max="120"
                class="tnum h-8 w-16 rounded-lg border border-line bg-base-deep/60 px-2 text-center text-sm text-primary outline-none focus:border-accent"
              />
              分钟
            </label>
            <label class="flex flex-1 items-center gap-1.5 text-xs text-secondary">
              状态
              <select
                v-model="working.longBreakStateId"
                class="h-8 min-w-0 flex-1 rounded-lg border border-line bg-surface px-2 text-xs text-primary outline-none"
              >
                <option :value="null">自动匹配（首个休息状态）</option>
                <option v-for="s in config.states" :key="s.id" :value="s.id">
                  {{ s.emoji ? `${s.emoji} ` : "" }}{{ s.label }}
                </option>
              </select>
            </label>
          </div>
        </div>

        <!-- 循环与自动流转规则 -->
        <div class="rounded-xl border border-line bg-base-deep/30 p-3.5">
          <div class="text-xs font-medium text-primary">循环与切换规则</div>
          <div class="mt-2.5 space-y-2.5">
            <label class="flex items-center gap-2 text-xs text-secondary">
              每完成
              <input
                v-model.number="working.longBreakInterval"
                type="number"
                min="1"
                max="12"
                class="tnum h-8 w-14 rounded-lg border border-line bg-base-deep/60 px-2 text-center text-sm text-primary outline-none focus:border-accent"
              />
              轮专注后进入一次长休息
            </label>
            <label class="flex items-center gap-2 text-xs text-secondary">
              <input v-model="working.autoAdvance" type="checkbox" class="h-4 w-4" />
              阶段结束后自动开始下一段（关闭则提醒后等你手动点开始）
            </label>
          </div>
        </div>
      </div>

      <div class="mt-4 flex items-center justify-end gap-3">
        <span v-if="saveError" class="text-xs text-danger">{{ saveError }}</span>
        <span v-else-if="savedHint" class="text-xs text-success">已保存番茄钟配置</span>
        <span v-else-if="dirty" class="text-xs text-warning">有未保存的更改</span>
        <button
          class="rounded-xl bg-accent px-5 py-2 text-sm font-medium text-on-accent transition hover:opacity-90 disabled:opacity-40"
          :disabled="!dirty"
          @click="save"
        >
          保存番茄钟配置
        </button>
      </div>
    </section>
  </div>
</template>
