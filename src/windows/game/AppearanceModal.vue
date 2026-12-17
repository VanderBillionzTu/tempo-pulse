<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, shallowRef, useTemplateRef } from "vue";
import {
  ASSET_SLOTS,
  SLOT_LABELS,
  THEME_LIST,
  makeFullPreset,
  type AssetSlot,
  type GameAppearance,
  type ThemeId,
} from "../../game/themes";

const props = defineProps<{
  appearance: GameAppearance;
}>();

const emit = defineEmits<{
  update: [next: GameAppearance];
  close: [];
}>();

const panelRef = useTemplateRef<HTMLDivElement>("panelRef");
const posX = shallowRef(448);
const posY = shallowRef(14);
const dragging = shallowRef(false);

let dragOffsetX = 0;
let dragOffsetY = 0;

const activePreset = computed<ThemeId | null>(() => {
  const first = props.appearance.hero;
  return ASSET_SLOTS.every((s) => props.appearance[s] === first) ? first : null;
});

function clampPosition(x: number, y: number): { x: number; y: number } {
  const panel = panelRef.value;
  const parent = panel?.parentElement;
  if (!panel || !parent) return { x, y };
  const maxX = Math.max(8, parent.clientWidth - panel.offsetWidth - 8);
  const maxY = Math.max(8, parent.clientHeight - panel.offsetHeight - 8);
  return {
    x: Math.min(Math.max(8, x), maxX),
    y: Math.min(Math.max(8, y), maxY),
  };
}

function onPointerDown(e: PointerEvent) {
  if (e.button !== 0) return;
  const panel = panelRef.value;
  const parent = panel?.parentElement;
  if (!panel || !parent) return;
  const parentRect = parent.getBoundingClientRect();
  dragging.value = true;
  dragOffsetX = e.clientX - parentRect.left - posX.value;
  dragOffsetY = e.clientY - parentRect.top - posY.value;
  window.addEventListener("pointermove", onPointerMove);
  window.addEventListener("pointerup", onPointerUp);
}

function onPointerMove(e: PointerEvent) {
  if (!dragging.value) return;
  const parent = panelRef.value?.parentElement;
  if (!parent) return;
  const parentRect = parent.getBoundingClientRect();
  const next = clampPosition(
    e.clientX - parentRect.left - dragOffsetX,
    e.clientY - parentRect.top - dragOffsetY,
  );
  posX.value = next.x;
  posY.value = next.y;
}

function onPointerUp() {
  dragging.value = false;
  window.removeEventListener("pointermove", onPointerMove);
  window.removeEventListener("pointerup", onPointerUp);
}

function selectPreset(id: ThemeId) {
  emit("update", makeFullPreset(id));
}

function selectSlot(slot: AssetSlot, id: ThemeId) {
  emit("update", { ...props.appearance, [slot]: id });
}

onMounted(() => {
  const clamped = clampPosition(posX.value, posY.value);
  posX.value = clamped.x;
  posY.value = clamped.y;
});

onBeforeUnmount(() => {
  onPointerUp();
});
</script>

<template>
  <!-- 去掉全屏暗色遮罩，保留背后画布 100% 透亮可见，面板本身可按住顶栏自由拖动 -->
  <div class="pointer-events-none absolute inset-0 z-30">
    <div
      ref="panelRef"
      class="pointer-events-auto absolute w-[496px] rounded-2xl border border-[#38bdf8]/55 bg-[#121629]/92 text-[#ebdbb2] shadow-2xl backdrop-blur-[2px]"
      :style="{ left: `${posX}px`, top: `${posY}px` }"
    >
      <!-- 可拖动标题栏 -->
      <div
        class="flex select-none items-center justify-between gap-3 border-b border-[#262d47] px-4 py-2.5"
        :class="dragging ? 'cursor-grabbing' : 'cursor-grab'"
        @pointerdown="onPointerDown"
      >
        <div class="flex items-baseline gap-2">
          <h2 class="text-sm font-semibold tracking-wide text-[#fbf1c7]">
            外观与场景搭配
          </h2>
          <span class="text-[11px] text-[#94a3b8]">按住这里可自由拖动查看画面</span>
        </div>
        <button
          class="rounded-lg border border-[#334155] bg-[#1e243d] px-3 py-1 text-xs text-[#cbd5e1] transition hover:border-[#38bdf8] hover:text-white"
          @pointerdown.stop
          @click="emit('close')"
        >
          完成
        </button>
      </div>

      <div class="p-4">
        <!-- 一键整套主题 -->
        <div>
          <div class="mb-1.5 flex items-center justify-between text-xs">
            <span class="font-medium text-[#cbd5e1]">整套预设</span>
            <span v-if="!activePreset" class="text-[11px] text-[#38bdf8]">当前为自定义混搭</span>
          </div>
          <div class="grid grid-cols-5 gap-1.5">
            <button
              v-for="t in THEME_LIST"
              :key="t.id"
              class="rounded-lg border px-1.5 py-1.5 text-center transition"
              :class="
                activePreset === t.id
                  ? 'border-[#38bdf8] bg-[#38bdf8]/20 text-white'
                  : 'border-[#2c3352] bg-[#181e36] text-[#cbd5e1] hover:border-[#64748b] hover:text-white'
              "
              :title="t.desc"
              @click="selectPreset(t.id)"
            >
              <div class="text-xs font-semibold">{{ t.id.toUpperCase() }} 组</div>
              <div class="text-[10px] opacity-85">{{ t.shortName }}</div>
            </button>
          </div>
        </div>

        <!-- 6 部位自由混搭 -->
        <div class="mt-3 space-y-1.5 border-t border-[#262d47] pt-3">
          <div
            v-for="slot in ASSET_SLOTS"
            :key="slot"
            class="flex items-center justify-between gap-2.5"
          >
            <span class="w-16 shrink-0 text-xs font-medium text-[#cbd5e1]">
              {{ SLOT_LABELS[slot] }}
            </span>
            <div class="grid flex-1 grid-cols-5 gap-1.5">
              <button
                v-for="t in THEME_LIST"
                :key="t.id"
                class="rounded-md border py-1 text-[11px] transition"
                :class="
                  appearance[slot] === t.id
                    ? 'border-[#fbbf24] bg-[#fbbf24]/20 font-medium text-[#fef3c7]'
                    : 'border-[#262d47] bg-[#171c33] text-[#94a3b8] hover:border-[#475569] hover:text-[#e2e8f0]'
                "
                @click="selectSlot(slot, t.id)"
              >
                {{ t.id.toUpperCase() }}·{{ t.shortName }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
