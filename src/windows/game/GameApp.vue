<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, useTemplateRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { startGame, type GameHandle, type GameHudState } from "../../game";
import {
  DEFAULT_APPEARANCE,
  loadAppearance,
  type GameAppearance,
} from "../../game/themes";
import { AIM_ANGLES } from "../../game/types";
import AppearanceModal from "./AppearanceModal.vue";

const GAME_MODE_KEY = "tempo-pulse.game.miniMode";

const canvasRef = useTemplateRef<HTMLCanvasElement>("canvasRef");
let handle: GameHandle | null = null;
let closing = false;
let restoreMiniAfterSettings = false;

function detectInitialMini(): boolean {
  const q = new URLSearchParams(window.location.search).get("mode");
  if (q === "mini") return true;
  if (q === "full") return false;
  return window.innerWidth <= 400;
}

const isMini = shallowRef(detectInitialMini());
const pinned = shallowRef(isMini.value);
const settingsOpen = shallowRef(false);
const appearance = ref<GameAppearance>(loadAppearance());
const hud = ref<GameHudState>({
  phase: "playing",
  score: 0,
  best: 0,
  isNewBest: false,
  hp: 3,
  aimIdx: 2,
  facing: 1,
  muted: false,
});

const scoreText = computed(() => String(hud.value.score).padStart(5, "0"));
const bestText = computed(() => String(hud.value.best).padStart(5, "0"));

function syncWindowModeFromWidth() {
  const nextMini = window.innerWidth <= 400;
  isMini.value = nextMini;
  if (!nextMini && !restoreMiniAfterSettings) {
    pinned.value = false;
  }
}

/**
 * 菜单退出/顶栏关闭：先停止 60fps 动画循环和音频，等最后一帧提交结束后
 * 再走正常 close() 销毁窗口，避免 macOS WKWebView 在图层提交中途被强撕。
 */
function closeWindow() {
  if (closing) return;
  closing = true;
  handle?.destroy();
  handle = null;
  window.setTimeout(() => {
    void getCurrentWindow().close();
  }, 50);
}

async function switchMiniMode(mini: boolean, persist = true) {
  isMini.value = mini;
  if (mini) {
    pinned.value = true;
  } else {
    pinned.value = false;
  }
  if (persist) {
    try {
      localStorage.setItem(GAME_MODE_KEY, mini ? "1" : "0");
    } catch {
      /* 忽略本地存储写入异常 */
    }
  }
  await invoke("set_game_window_mode", { mini, pinOnMini: pinned.value });
}

async function togglePin() {
  const next = !pinned.value;
  pinned.value = next;
  await invoke("set_game_always_on_top", { onTop: next });
}

async function openSettings() {
  handle?.pause();
  if (isMini.value) {
    restoreMiniAfterSettings = true;
    await switchMiniMode(false, false);
  }
  settingsOpen.value = true;
}

async function closeSettings() {
  settingsOpen.value = false;
  if (restoreMiniAfterSettings) {
    restoreMiniAfterSettings = false;
    await switchMiniMode(true, false);
  }
}

function updateAppearance(next: GameAppearance) {
  appearance.value = { ...next };
  handle?.setAppearance(next);
}

function handleResume() {
  settingsOpen.value = false;
  handle?.resume();
}

function handleRestart() {
  settingsOpen.value = false;
  handle?.restart();
}

function handleToggleMute() {
  handle?.toggleMute();
}

onMounted(() => {
  window.addEventListener("resize", syncWindowModeFromWidth);
  syncWindowModeFromWidth();
  try {
    localStorage.setItem(GAME_MODE_KEY, isMini.value ? "1" : "0");
  } catch {
    /* 忽略本地存储写入异常 */
  }
  if (!canvasRef.value) return;
  appearance.value = loadAppearance() ?? { ...DEFAULT_APPEARANCE };
  handle = startGame(canvasRef.value, {
    onExit: closeWindow,
    onHudChange: (next) => {
      hud.value = next;
    },
  });
});

onUnmounted(() => {
  window.removeEventListener("resize", syncWindowModeFromWidth);
  handle?.destroy();
  handle = null;
});
</script>

<template>
  <!-- 双尺寸固定窗：迷你小窗 288×186（24px 顶栏 + 288×162 画布）/ 标准大窗 960×576（36px 顶栏 + 960×540 画布） -->
  <div class="flex h-screen w-screen flex-col overflow-hidden bg-[#0e1022]">
    <header
      data-tauri-drag-region
      class="flex shrink-0 items-center justify-between border-b border-[#2c2e48] bg-[#13162b]"
      :class="isMini ? 'h-6 px-2' : 'h-9 px-3'"
    >
      <div data-tauri-drag-region class="flex min-w-0 items-center gap-2.5">
        <span
          data-tauri-drag-region
          class="select-none font-semibold text-[#fbf1c7]"
          :class="isMini ? 'text-[10px]' : 'text-xs'"
          :title="isMini ? '←→ 转身 · ↑↓ 瞄准 · 空格跳 · J/X 射击 · Esc 暂停' : undefined"
        >
          {{ isMini ? "摸鱼" : "摸鱼突击" }}
        </span>
        <span
          v-if="!isMini"
          data-tauri-drag-region
          class="select-none whitespace-nowrap text-[11px] text-[#94a3b8]"
        >
          ←→ 转身 · ↑↓ 瞄准（组合键斜射）· 空格跳 · J/X 射击 · Esc 暂停
        </span>
      </div>

      <div class="flex items-center" :class="isMini ? 'gap-1' : 'gap-1.5'">
        <button
          class="rounded border transition"
          :class="[
            isMini ? 'px-1.5 py-0.5 text-[10px]' : 'rounded-md px-2 py-1 text-[11px]',
            pinned
              ? 'border-[#fbbf24] bg-[#fbbf24]/20 text-[#fef3c7]'
              : 'border-[#334155] bg-[#1c2138] text-[#cbd5e1] hover:border-[#38bdf8] hover:text-white',
          ]"
          :title="pinned ? '取消窗口置顶' : '窗口置顶在最前'"
          @click="togglePin"
        >
          {{ isMini ? "顶" : pinned ? "已置顶" : "置顶" }}
        </button>

        <button
          class="rounded border border-[#334155] bg-[#1c2138] text-[#e2e8f0] transition hover:border-[#38bdf8] hover:text-white"
          :class="isMini ? 'px-1.5 py-0.5 text-[10px]' : 'rounded-md px-2.5 py-1 text-[11px]'"
          :title="isMini ? '切换为 960×576 标准大窗' : '切换为 288×186 迷你摸鱼小窗'"
          @click="switchMiniMode(!isMini)"
        >
          {{ isMini ? "大窗" : "迷你小窗" }}
        </button>

        <button
          v-if="!isMini"
          class="rounded-md border border-[#334155] bg-[#1c2138] px-2.5 py-1 text-[11px] text-[#e2e8f0] transition hover:border-[#38bdf8] hover:text-white"
          @click="openSettings"
        >
          外观设置
        </button>

        <button
          class="rounded border border-[#334155] bg-[#1c2138] text-[#cbd5e1] transition hover:border-[#38bdf8] hover:text-white"
          :class="isMini ? 'px-1.5 py-0.5 text-[10px]' : 'rounded-md px-2 py-1 text-[11px]'"
          title="切换静音 (M)"
          @click="handleToggleMute"
        >
          {{ isMini ? (hud.muted ? "静" : "音") : `音效：${hud.muted ? "关" : "开"}` }}
        </button>

        <button
          class="flex items-center justify-center rounded-md text-[#94a3b8] transition hover:bg-[#fb4934] hover:text-white"
          :class="isMini ? 'h-4 w-4' : 'ml-1 h-6 w-6'"
          aria-label="关闭游戏窗口"
          @click="closeWindow"
        >
          <svg
            :width="isMini ? 8 : 10"
            :height="isMini ? 8 : 10"
            viewBox="0 0 10 10"
            aria-hidden="true"
          >
            <path d="M1 1 L9 9 M9 1 L1 9" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
          </svg>
        </button>
      </div>
    </header>

    <div class="relative flex-1 bg-[#0e1022]">
      <canvas
        ref="canvasRef"
        class="block h-full w-full"
        style="image-rendering: pixelated"
      ></canvas>

      <!-- 高清 HUD 层：自动适配迷你小窗与大窗 -->
      <div
        class="pointer-events-none absolute inset-0 z-10 flex flex-col justify-between"
        :class="isMini ? 'p-1.5' : 'p-4'"
      >
        <div class="flex items-start justify-between">
          <!-- 左上血量红心 -->
          <div
            class="flex items-center border border-white/10 bg-[#0b0e1e]/60 backdrop-blur-[2px]"
            :class="isMini ? 'gap-1 rounded-md px-1.5 py-0.5' : 'gap-1.5 rounded-xl px-3 py-1.5'"
          >
            <svg
              v-for="i in 3"
              :key="i"
              :width="isMini ? 10 : 18"
              :height="isMini ? 9 : 16"
              viewBox="0 0 18 16"
              aria-hidden="true"
            >
              <path
                d="M9 15.2l-1.2-1.1C3.2 10.1 0.5 7.6 0.5 4.5 0.5 2 2.4 0.2 4.9 0.2c1.4 0 2.8.7 3.6 1.8h1c.8-1.1 2.2-1.8 3.6-1.8 2.5 0 4.4 1.8 4.4 4.3 0 3.1-2.7 5.6-7.3 9.6L9 15.2z"
                :fill="i <= hud.hp ? '#fb4934' : '#334155'"
              />
            </svg>
          </div>

          <!-- 右上高清分数 -->
          <div
            class="border border-white/10 bg-[#0b0e1e]/60 text-right backdrop-blur-[2px]"
            :class="isMini ? 'rounded-md px-2 py-0.5' : 'rounded-xl px-3.5 py-1.5'"
          >
            <div
              class="tnum font-bold leading-tight tracking-wider text-[#fbf1c7]"
              :class="isMini ? 'text-[10px]' : 'text-sm'"
            >
              {{ isMini ? hud.score : `SCORE ${scoreText}` }}
            </div>
            <div
              v-if="!isMini"
              class="tnum mt-0.5 text-[11px] font-medium tracking-wider text-[#67e8f9]"
            >
              BEST {{ bestText }}
            </div>
          </div>
        </div>

        <!-- 左下高清 5 角度瞄准拨盘（大窗显示，迷你小窗隐藏以让出视野） -->
        <div v-if="!isMini" class="flex items-end justify-between">
          <div
            class="flex items-center gap-2 rounded-xl border border-white/10 bg-[#0b0e1e]/60 px-3 py-2 backdrop-blur-[2px]"
          >
            <svg width="46" height="46" viewBox="-23 -23 46 46" aria-hidden="true">
              <circle cx="0" cy="0" r="19" fill="rgba(15,23,42,0.45)" stroke="rgba(148,163,184,0.25)" stroke-width="1" />
              <circle cx="0" cy="0" r="2.5" fill="#fbf1c7" />
              <circle
                v-for="(ang, idx) in AIM_ANGLES"
                :key="ang"
                :cx="Math.cos((ang * Math.PI) / 180) * 13 * hud.facing"
                :cy="-Math.sin((ang * Math.PI) / 180) * 13"
                :r="idx === hud.aimIdx ? 3.5 : 2"
                :fill="idx === hud.aimIdx ? '#fbbf24' : '#64748b'"
              />
              <polygon
                :points="hud.facing === 1 ? '17,-3 17,3 22,0' : '-17,-3 -17,3 -22,0'"
                fill="#38bdf8"
              />
            </svg>
            <div class="text-[11px] leading-tight text-[#cbd5e1]">
              <div class="font-medium text-[#fbf1c7]">
                {{ hud.facing === 1 ? "朝右" : "朝左" }}
              </div>
              <div class="tnum mt-0.5 text-[#fbbf24]">
                {{ AIM_ANGLES[hud.aimIdx] > 0 ? `+${AIM_ANGLES[hud.aimIdx]}°` : `${AIM_ANGLES[hud.aimIdx]}°` }}
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- 高清暂停弹窗（自动适配迷你小窗与标准大窗） -->
      <div
        v-if="hud.phase === 'paused' && !settingsOpen"
        class="absolute inset-0 z-20 flex items-center justify-center bg-[#080a18]/75 backdrop-blur-[2px]"
      >
        <div
          v-if="isMini"
          class="w-56 rounded-xl border border-[#38bdf8]/50 bg-[#121629]/95 p-3 text-center shadow-2xl"
        >
          <div class="text-xs font-bold tracking-wide text-[#fbf1c7]">已暂停</div>
          <div class="mt-2.5 grid grid-cols-2 gap-1.5">
            <button
              class="rounded-lg bg-[#38bdf8] py-1.5 text-[11px] font-semibold text-[#0b1120] transition hover:bg-[#7dd3fc]"
              @click="handleResume"
            >
              继续 (Esc)
            </button>
            <button
              class="rounded-lg border border-[#334155] bg-[#1b213a] py-1.5 text-[11px] text-[#cbd5e1] transition hover:border-[#38bdf8] hover:text-white"
              @click="handleRestart"
            >
              重开 (R)
            </button>
            <button
              class="rounded-lg border border-[#334155] bg-[#1b213a] py-1.5 text-[11px] text-[#e2e8f0] transition hover:border-[#fbbf24] hover:text-white"
              @click="openSettings"
            >
              外观搭配
            </button>
            <button
              class="rounded-lg border border-[#334155]/70 bg-transparent py-1.5 text-[11px] text-[#94a3b8] transition hover:border-[#fb4934] hover:text-[#fca5a5]"
              @click="closeWindow"
            >
              退出 (Q)
            </button>
          </div>
        </div>

        <div
          v-else
          class="w-80 rounded-2xl border border-[#38bdf8]/50 bg-[#121629]/95 p-6 text-center shadow-2xl"
        >
          <h2 class="text-xl font-bold tracking-wide text-[#fbf1c7]">已暂停</h2>
          <p class="mt-1.5 text-xs text-[#94a3b8]">
            窗口失焦会自动暂停，回来后手动继续
          </p>
          <div class="mt-5 flex flex-col gap-2.5">
            <button
              class="w-full rounded-xl bg-[#38bdf8] py-2.5 text-sm font-semibold text-[#0b1120] transition hover:bg-[#7dd3fc]"
              @click="handleResume"
            >
              继续游戏 (Esc)
            </button>
            <button
              class="w-full rounded-xl border border-[#334155] bg-[#1b213a] py-2 text-sm text-[#e2e8f0] transition hover:border-[#fbbf24] hover:text-white"
              @click="openSettings"
            >
              外观与场景搭配
            </button>
            <button
              class="w-full rounded-xl border border-[#334155] bg-[#1b213a] py-2 text-sm text-[#cbd5e1] transition hover:border-[#38bdf8] hover:text-white"
              @click="handleRestart"
            >
              重新开始 (R)
            </button>
            <button
              class="w-full rounded-xl border border-[#334155]/70 bg-transparent py-2 text-sm text-[#94a3b8] transition hover:border-[#fb4934] hover:text-[#fca5a5]"
              @click="closeWindow"
            >
              退出窗口 (Q)
            </button>
          </div>
        </div>
      </div>

      <!-- 高清结算弹窗（自动适配迷你小窗与标准大窗） -->
      <div
        v-if="hud.phase === 'gameover' && !settingsOpen"
        class="absolute inset-0 z-20 flex items-center justify-center bg-[#080a18]/78 backdrop-blur-[2px]"
      >
        <div
          v-if="isMini"
          class="w-56 rounded-xl border border-[#38bdf8]/50 bg-[#121629]/95 p-3 text-center shadow-2xl"
        >
          <div class="text-xs font-bold tracking-wide text-[#fb4934]">本局结束</div>
          <div class="tnum mt-1 flex items-baseline justify-center gap-2">
            <span class="text-lg font-bold text-[#fbf1c7]">{{ hud.score }}</span>
            <span class="text-[10px] text-[#67e8f9]">最高 {{ hud.best }}</span>
          </div>
          <div class="mt-2.5 flex flex-col gap-1.5">
            <button
              class="w-full rounded-lg bg-[#38bdf8] py-1.5 text-[11px] font-semibold text-[#0b1120] transition hover:bg-[#7dd3fc]"
              @click="handleRestart"
            >
              再来一局 (Enter)
            </button>
            <div class="grid grid-cols-2 gap-1.5">
              <button
                class="rounded-lg border border-[#334155] bg-[#1b213a] py-1 text-[10px] text-[#e2e8f0] transition hover:border-[#fbbf24]"
                @click="openSettings"
              >
                换外观
              </button>
              <button
                class="rounded-lg border border-[#334155]/70 bg-transparent py-1 text-[10px] text-[#94a3b8] transition hover:border-[#fb4934] hover:text-[#fca5a5]"
                @click="closeWindow"
              >
                退出 (Q)
              </button>
            </div>
          </div>
        </div>

        <div
          v-else
          class="w-80 rounded-2xl border border-[#38bdf8]/50 bg-[#121629]/95 p-6 text-center shadow-2xl"
        >
          <h2 class="text-2xl font-bold tracking-wide text-[#fb4934]">本局结束</h2>
          <div class="mt-4 rounded-xl border border-[#262d47] bg-[#0d1122] px-4 py-3">
            <div class="text-xs text-[#94a3b8]">本局分数</div>
            <div class="tnum mt-0.5 text-3xl font-bold text-[#fbf1c7]">
              {{ hud.score }}
            </div>
            <div class="tnum mt-1.5 flex items-center justify-center gap-2 text-xs text-[#67e8f9]">
              <span>历史最高 {{ hud.best }}</span>
              <span
                v-if="hud.isNewBest && hud.score > 0"
                class="rounded-full bg-[#fbbf24]/20 px-2 py-0.5 text-[11px] font-medium text-[#fbbf24]"
              >
                新纪录
              </span>
            </div>
          </div>

          <div class="mt-5 flex flex-col gap-2.5">
            <button
              class="w-full rounded-xl bg-[#38bdf8] py-2.5 text-sm font-semibold text-[#0b1120] transition hover:bg-[#7dd3fc]"
              @click="handleRestart"
            >
              再来一局 (Enter)
            </button>
            <button
              class="w-full rounded-xl border border-[#334155] bg-[#1b213a] py-2 text-sm text-[#e2e8f0] transition hover:border-[#fbbf24] hover:text-white"
              @click="openSettings"
            >
              更换外观搭配
            </button>
            <button
              class="w-full rounded-xl border border-[#334155]/70 bg-transparent py-2 text-sm text-[#94a3b8] transition hover:border-[#fb4934] hover:text-[#fca5a5]"
              @click="closeWindow"
            >
              退出窗口 (Q)
            </button>
          </div>
        </div>
      </div>

      <!-- 高清外观搭配面板（迷你小窗下点开时已自动临时展开为大窗） -->
      <AppearanceModal
        v-if="settingsOpen"
        :appearance="appearance"
        @update="updateAppearance"
        @close="closeSettings"
      />
    </div>
  </div>
</template>
