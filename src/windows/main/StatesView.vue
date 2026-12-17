<script setup lang="ts">
import { computed, ref, shallowRef, watch } from "vue";
import { useConfigStore } from "../../stores/config";
import type { PulseState, StateEffectType, StateKind } from "../../lib/types";
import { EFFECT_ENTRIES } from "../../lib/effects";
import {
  SLACK_WEB_ENTRIES,
  openGameResourceDir,
  openSlackGame,
  openWebEntryInApp,
  openWebEntryInBrowser,
} from "../../lib/slackEntries";

const config = useConfigStore();
const emit = defineEmits<{ preview: [state: PulseState] }>();

const KINDS: { value: StateKind; label: string; hint: string; reaction: string }[] = [
  { value: "focus", label: "认真", hint: "进入时提醒", reaction: "结束前 5 分钟收尾预告" },
  { value: "slack", label: "摸鱼", hint: "轻松段", reaction: "结束前 2 分钟预告 · 顶栏露出摸鱼工具 · ⌘⇧H 掩护" },
  { value: "rest", label: "休息", hint: "主动安排的休息", reaction: "弹出休息屏（全屏/小窗）" },
  {
    value: "custom",
    label: "自定义",
    hint: "自由安排的时段",
    reaction: "切换通知 + 可配置加强特效（震动/蜘蛛纸牌结算）",
  },
];

const KIND_MAP = new Map(KINDS.map((k) => [k.value, k]));

const working = ref<PulseState[]>([]);
const saveError = shallowRef("");
const slackError = shallowRef("");

function normalizeStateForForm(raw: PulseState): PulseState {
  if (raw.kind !== "custom") return raw;
  return {
    ...raw,
    effectsEnabled: raw.effectsEnabled ?? true,
    effects: raw.effects ? [...raw.effects] : [],
  };
}

/** 比较表单与服务端状态：非 custom 状态忽略可能残留的特效键，避免误判未保存 */
function serializeForCompare(list: PulseState[]): string {
  return JSON.stringify(
    list.map((s) => {
      if (s.kind === "custom") {
        return {
          id: s.id,
          label: s.label,
          emoji: s.emoji,
          color: s.color,
          kind: s.kind,
          effectsEnabled: s.effectsEnabled ?? true,
          effects: s.effects ?? [],
        };
      }
      return {
        id: s.id,
        label: s.label,
        emoji: s.emoji,
        color: s.color,
        kind: s.kind,
      };
    }),
  );
}

const dirty = computed(
  () =>
    serializeForCompare(working.value) !== serializeForCompare(config.states) &&
    working.value.length > 0,
);

function resetFromConfig() {
  if (dirty.value) return;
  working.value = config.states.map((s) =>
    normalizeStateForForm(JSON.parse(JSON.stringify(s))),
  );
}

watch(() => config.states, resetFromConfig, { immediate: true });

const referencedIds = computed(() => {
  const set = new Set<string>();
  for (const s of config.schedules) {
    for (const b of s.blocks) set.add(b.stateId);
  }
  return set;
});

function addState() {
  working.value.push({
    id: crypto.randomUUID(),
    label: "新状态",
    emoji: "✨",
    color: "#d3869b",
    kind: "custom",
    effectsEnabled: true,
    effects: [],
  });
}

function removeState(id: string) {
  working.value = working.value.filter((s) => s.id !== id);
}

/** 从其他类型切为 custom 时显式补齐特效默认值，避免总开关出现 undefined 状态错位 */
function handleKindChange(s: PulseState) {
  if (s.kind === "custom") {
    if (s.effectsEnabled === undefined) s.effectsEnabled = true;
    if (s.effects === undefined) s.effects = [];
  }
}

function toggleEffect(s: PulseState, key: StateEffectType) {
  const list = s.effects ? [...s.effects] : [];
  const i = list.indexOf(key);
  if (i >= 0) list.splice(i, 1);
  else list.push(key);
  s.effects = list;
}

async function runSlackAction(action: () => Promise<void>) {
  slackError.value = "";
  try {
    await action();
  } catch (e) {
    slackError.value = String(e);
  }
}

async function save() {
  saveError.value = "";
  const labels = new Set<string>();
  for (const s of working.value) {
    const key = s.label.trim();
    if (!key) {
      saveError.value = "状态名称不能为空";
      return;
    }
    if (labels.has(key)) {
      saveError.value = `状态名称重复：「${key}」`;
      return;
    }
    labels.add(key);
  }
  if (!working.value.some((s) => s.kind === "rest")) {
    saveError.value = "至少保留一个「休息」类型的状态（休息屏依赖它）";
    return;
  }
  try {
    const payload = working.value.map((s) => {
      const cloned: PulseState = JSON.parse(JSON.stringify(s));
      if (cloned.kind === "custom") {
        cloned.effectsEnabled = cloned.effectsEnabled ?? true;
        cloned.effects = cloned.effects ?? [];
      }
      return cloned;
    });
    await config.saveStates(payload);
  } catch (e) {
    saveError.value = String(e);
  }
}
</script>

<template>
  <div class="space-y-4 pb-4">
    <!-- 摸鱼工具：默认 980px 主窗下三列等宽并排，随时可点开 -->
    <section class="rounded-2xl border border-line bg-surface p-5">
      <div class="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <h3 class="text-sm font-medium text-secondary">摸鱼工具</h3>
          <p class="mt-0.5 text-xs text-tertiary">
            独立窗口随时打开，⌘⇧H 一键隐藏全部摸鱼窗口；进入摸鱼时段时顶栏也会直接显示入口
          </p>
        </div>
        <span v-if="slackError" class="text-xs text-danger">{{ slackError }}</span>
      </div>

      <div class="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-3">
        <div
          v-for="w in SLACK_WEB_ENTRIES"
          :key="w.id"
          class="flex flex-col justify-between rounded-xl border border-line bg-base-deep/30 p-3.5"
        >
          <div>
            <div class="text-sm font-medium text-primary">{{ w.label }}</div>
            <p class="mt-1 text-xs leading-relaxed text-tertiary">{{ w.desc }}</p>
          </div>
          <div class="mt-3 flex flex-wrap gap-2">
            <button
              class="rounded-lg bg-accent px-3 py-1.5 text-xs font-medium text-on-accent transition hover:opacity-90"
              @click="runSlackAction(() => openWebEntryInApp(w.id))"
            >
              应用内打开
            </button>
            <button
              class="rounded-lg border border-line bg-base-deep/40 px-3 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
              @click="runSlackAction(() => openWebEntryInBrowser(w.url))"
            >
              浏览器打开
            </button>
          </div>
        </div>

        <!-- 摸鱼小游戏入口卡 -->
        <div class="flex flex-col justify-between rounded-xl border border-line bg-base-deep/30 p-3.5">
          <div>
            <div class="text-sm font-medium text-primary">摸鱼突击（小游戏）</div>
            <p class="mt-1 text-xs leading-relaxed text-tertiary">
              支持 288px 迷你摸鱼小窗与大窗一键切换 · Esc 暂停 · 关窗不影响计时
            </p>
          </div>
          <div class="mt-3 flex flex-wrap gap-1.5">
            <button
              class="rounded-lg bg-accent px-3 py-1.5 text-xs font-medium text-on-accent transition hover:opacity-90"
              @click="runSlackAction(() => openSlackGame(true))"
            >
              小窗玩
            </button>
            <button
              class="rounded-lg border border-line bg-base-deep/40 px-2.5 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
              @click="runSlackAction(() => openSlackGame(false))"
            >
              大窗
            </button>
            <button
              class="rounded-lg border border-line bg-base-deep/40 px-2.5 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
              @click="runSlackAction(openGameResourceDir)"
            >
              资源目录
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- 我的状态：单列宽卡，名称/类型/反应与自定义特效整齐排布 -->
    <section class="rounded-2xl border border-line bg-surface p-5">
      <div class="mb-4 flex items-center justify-between">
        <div>
          <h3 class="text-sm font-medium text-secondary">我的状态</h3>
          <p class="mt-0.5 text-xs text-tertiary">
            时间块绑定状态；修改类型即可切换对应反应，自定义状态支持配置加强特效
          </p>
        </div>
        <button
          class="rounded-lg border border-line bg-base-deep/40 px-3 py-1.5 text-xs text-secondary transition hover:bg-raised hover:text-primary"
          @click="addState"
        >
          + 添加状态
        </button>
      </div>

      <div class="space-y-2.5">
        <div
          v-for="s in working"
          :key="s.id"
          class="rounded-xl border border-line bg-base-deep/30 p-3.5"
        >
          <div class="flex items-center gap-3">
            <div
              class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl text-2xl"
              :style="{ backgroundColor: s.color + '22' }"
            >
              <input
                v-model="s.emoji"
                maxlength="4"
                class="w-full bg-transparent text-center outline-none"
                title="图标"
              />
            </div>

            <div class="flex min-w-0 flex-1 flex-wrap items-center gap-2.5">
              <input
                v-model="s.label"
                class="h-8 w-36 rounded-lg border border-line bg-base-deep/50 px-2.5 text-sm text-primary outline-none placeholder:text-tertiary/70 focus:border-accent"
                placeholder="名称"
              />
              <select
                v-model="s.kind"
                class="h-8 rounded-lg border border-line bg-surface px-2.5 text-xs text-primary outline-none"
                :title="KIND_MAP.get(s.kind)?.hint"
                @change="handleKindChange(s)"
              >
                <option v-for="k in KINDS" :key="k.value" :value="k.value">
                  {{ k.label }}
                </option>
              </select>
              <label class="flex items-center gap-1.5 text-xs text-tertiary">
                <input
                  v-model="s.color"
                  type="color"
                  class="h-7 w-9 cursor-pointer rounded border-none bg-transparent"
                />
                颜色
              </label>
              <span class="min-w-0 flex-1 truncate text-xs text-accent">
                {{ KIND_MAP.get(s.kind)?.reaction }}
              </span>
            </div>

            <button
              class="rounded-lg px-2 py-1 text-tertiary transition hover:bg-danger hover:text-on-accent disabled:cursor-not-allowed disabled:opacity-30 disabled:hover:bg-transparent"
              :disabled="referencedIds.has(s.id)"
              :title="referencedIds.has(s.id) ? '已被时间块引用，不可删除' : '删除此状态'"
              @click="removeState(s.id)"
            >
              ✕
            </button>
          </div>

          <!-- custom 类型：加强通知特效配置区（从注册表动态渲染选项） -->
          <div
            v-if="s.kind === 'custom'"
            class="mt-3 flex flex-wrap items-center justify-between gap-3 border-t border-line/80 pt-3 pl-14"
          >
            <div class="flex flex-wrap items-center gap-x-5 gap-y-2">
              <label
                class="flex items-center gap-2 text-xs font-medium text-primary"
                title="关闭总开关可临时停用特效，同时保留下方已选组合"
              >
                <input v-model="s.effectsEnabled" type="checkbox" class="h-4 w-4" />
                启用加强特效
              </label>

              <span class="h-3.5 w-px bg-line"></span>

              <label
                v-for="e in EFFECT_ENTRIES"
                :key="e.key"
                class="flex items-center gap-1.5 text-xs transition"
                :class="s.effectsEnabled === false ? 'text-tertiary' : 'text-secondary'"
              >
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  :checked="(s.effects ?? []).includes(e.key)"
                  @change="toggleEffect(s, e.key)"
                />
                {{ e.def.label }}
              </label>
            </div>

            <button
              class="rounded-lg border border-line bg-base-deep/40 px-3 py-1 text-xs text-secondary transition hover:bg-raised hover:text-primary disabled:cursor-not-allowed disabled:opacity-30 disabled:hover:bg-transparent"
              :disabled="(s.effects ?? []).length === 0"
              title="立即播放一次当前勾选的特效组合"
              @click="emit('preview', s)"
            >
              预览特效
            </button>
          </div>
        </div>
      </div>

      <div class="mt-4 flex items-center justify-end gap-3">
        <span v-if="saveError" class="text-xs text-danger">{{ saveError }}</span>
        <span v-else-if="dirty" class="text-xs text-warning">有未保存的更改</span>
        <button
          class="rounded-xl bg-accent px-5 py-2 text-sm font-medium text-on-accent transition hover:opacity-90 disabled:opacity-40"
          :disabled="!dirty"
          @click="save"
        >
          保存状态
        </button>
      </div>
    </section>

    <!-- 状态类型参考说明 -->
    <section class="rounded-2xl border border-line bg-surface p-5">
      <h3 class="text-sm font-medium text-secondary">状态类型说明</h3>
      <p class="mt-0.5 text-xs text-tertiary">
        每种类型绑定不同提醒方式；结束前预告可在「设置」中关闭
      </p>
      <div class="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
        <div
          v-for="k in KINDS"
          :key="k.value"
          class="rounded-xl border border-line bg-base-deep/30 px-3 py-2.5"
        >
          <div class="flex items-baseline gap-2">
            <span class="text-sm font-medium text-primary">{{ k.label }}</span>
            <span class="text-xs text-tertiary">{{ k.hint }}</span>
          </div>
          <div class="mt-1 text-xs text-accent">{{ k.reaction }}</div>
        </div>
      </div>
    </section>
  </div>
</template>
