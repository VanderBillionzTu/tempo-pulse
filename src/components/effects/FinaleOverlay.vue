<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef } from "vue";
import type { PulseState } from "../../lib/types";

/**
 * 结算特效：仿经典 Windows 蜘蛛纸牌胜利画面。
 * 竖版卡片从顶部多组发牌位抛射而出，重力弹跳并在离屏画布累积残影拖尾，
 * 约 3.2 秒后整体淡出结束；点击任意位置或按 Esc 可提前结束。
 */
const props = defineProps<{ state: PulseState }>();
const emit = defineEmits<{ done: [] }>();

const DURATION_MS = 3200;
const SPAWN_WINDOW_MS = 2100;
const SPAWN_INTERVAL_MS = 140;
const FADE_MS = 700;
const GRAVITY = 2100;
const BOUNCE_DAMPING = 0.78;
const CARD_W = 58;
const CARD_H = 80;
const CARD_RADIUS = 7;
const MAX_ACTIVE_CARDS = 12;

interface FlyingCard {
  x: number;
  y: number;
  vx: number;
  vy: number;
  accent: string;
  symbol: string;
}

const canvasEl = useTemplateRef<HTMLCanvasElement>("canvasEl");
/** 离屏累积画布：每帧叠加新位置卡片而不清屏，保留经典纸牌弹跳拖影 */
let trailCanvas: HTMLCanvasElement | null = null;
let trailCtx: CanvasRenderingContext2D | null = null;
let activeCards: FlyingCard[] = [];
let rafId = 0;
let startMs = 0;
let lastFrameMs = 0;
let lastSpawnMs = 0;
let deckIndex = 0;
let ended = false;

function finish() {
  if (ended) return;
  ended = true;
  cancelAnimationFrame(rafId);
  emit("done");
}

function onKeyDown(e: KeyboardEvent) {
  if (e.key === "Escape") finish();
}

function resize() {
  const canvas = canvasEl.value;
  if (!canvas) return;
  const dpr = window.devicePixelRatio || 1;
  const pw = Math.max(1, Math.round(canvas.clientWidth * dpr));
  const ph = Math.max(1, Math.round(canvas.clientHeight * dpr));
  canvas.width = pw;
  canvas.height = ph;

  // 保留已有拖影并在尺寸变化时重建离屏画布
  const nextTrail = document.createElement("canvas");
  nextTrail.width = pw;
  nextTrail.height = ph;
  const nextCtx = nextTrail.getContext("2d");
  if (nextCtx && trailCanvas) {
    nextCtx.drawImage(trailCanvas, 0, 0, pw, ph);
  }
  trailCanvas = nextTrail;
  trailCtx = nextCtx;
}

function cardPath(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

/** 绘制单张纸牌（牌面浅色 + 状态色边框与角标 + 中央大图标） */
function stampCard(ctx: CanvasRenderingContext2D, card: FlyingCard) {
  const left = card.x - CARD_W / 2;
  const top = card.y - CARD_H / 2;

  ctx.save();
  // 牌面底色与边框
  cardPath(ctx, left, top, CARD_W, CARD_H, CARD_RADIUS);
  ctx.fillStyle = "#fbf1c7";
  ctx.fill();
  ctx.lineWidth = 2;
  ctx.strokeStyle = card.accent;
  ctx.stroke();

  // 内侧装饰框线，增强叠加拖影时的层次感
  cardPath(ctx, left + 4, top + 4, CARD_W - 8, CARD_H - 8, CARD_RADIUS - 3);
  ctx.lineWidth = 1;
  ctx.strokeStyle = "rgba(40, 40, 40, 0.22)";
  ctx.stroke();

  // 左上与右下状态色角标
  ctx.fillStyle = card.accent;
  ctx.font = 'bold 10px system-ui, -apple-system, sans-serif';
  ctx.textAlign = "left";
  ctx.textBaseline = "top";
  ctx.fillText(card.symbol, left + 7, top + 6);

  ctx.textAlign = "right";
  ctx.textBaseline = "bottom";
  ctx.fillText(card.symbol, left + CARD_W - 7, top + CARD_H - 6);

  // 中央主图标
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.font = '26px "Apple Color Emoji", "Segoe UI Emoji", system-ui, sans-serif';
  ctx.fillText(card.symbol, card.x, card.y + 1);
  ctx.restore();
}

/** 从顶部 5 组发牌堆依次弹出一张纸牌 */
function spawnDeckCard(w: number) {
  if (activeCards.length >= MAX_ACTIVE_CARDS) return;
  const cols = 5;
  const slot = deckIndex % cols;
  deckIndex++;
  const margin = Math.max(CARD_W, w * 0.1);
  const span = Math.max(1, w - margin * 2);
  const startX = margin + (slot / (cols - 1)) * span;
  const dir = slot < cols / 2 ? 1 : slot > cols / 2 ? -1 : deckIndex % 2 === 0 ? 1 : -1;
  const speedX = (220 + Math.random() * 240) * dir;
  const symbol = props.state.emoji?.trim() || props.state.label.slice(0, 1) || "★";

  activeCards.push({
    x: startX,
    y: CARD_H * 0.55 + 12,
    vx: speedX,
    vy: -(180 + Math.random() * 240),
    accent: props.state.color || "#fe8019",
    symbol,
  });
}

function frame(now: number) {
  if (ended) return;
  const canvas = canvasEl.value;
  const ctx = canvas?.getContext("2d");
  if (!canvas || !ctx || !trailCanvas || !trailCtx) return;

  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  const elapsed = now - startMs;
  const dt = Math.min((now - lastFrameMs) / 1000, 0.04);
  lastFrameMs = now;

  if (elapsed < SPAWN_WINDOW_MS && now - lastSpawnMs >= SPAWN_INTERVAL_MS) {
    lastSpawnMs = now;
    spawnDeckCard(w);
  }

  const dpr = window.devicePixelRatio || 1;
  trailCtx.setTransform(dpr, 0, 0, dpr, 0, 0);

  // 把每一帧按子步推进，确保高速弹跳时的拖影连贯不跳格
  const subSteps = 2;
  const stepDt = dt / subSteps;
  const floorY = h - CARD_H / 2;

  for (let s = 0; s < subSteps; s++) {
    for (const c of activeCards) {
      c.vy += GRAVITY * stepDt;
      c.x += c.vx * stepDt;
      c.y += c.vy * stepDt;
      if (c.y >= floorY) {
        c.y = floorY;
        c.vy = -Math.abs(c.vy) * BOUNCE_DAMPING;
        if (Math.abs(c.vy) < 90) {
          c.vy = -140;
        }
      }
      stampCard(trailCtx, c);
    }
  }

  // 飞出左右边界的卡片移出活跃列表，拖影留在离屏画布上
  activeCards = activeCards.filter(
    (c) => c.x > -CARD_W && c.x < w + CARD_W,
  );

  const fadeStart = DURATION_MS - FADE_MS;
  const alpha =
    elapsed <= fadeStart ? 1 : Math.max(1 - (elapsed - fadeStart) / FADE_MS, 0);

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.globalAlpha = alpha;
  ctx.drawImage(trailCanvas, 0, 0);
  ctx.globalAlpha = 1;

  if (elapsed >= DURATION_MS) {
    finish();
    return;
  }
  rafId = requestAnimationFrame(frame);
}

onMounted(() => {
  resize();
  window.addEventListener("resize", resize);
  window.addEventListener("keydown", onKeyDown);
  startMs = performance.now();
  lastFrameMs = startMs;
  lastSpawnMs = startMs - SPAWN_INTERVAL_MS;
  // 开场先发出两张卡片，视觉反馈立刻跟上
  const w = canvasEl.value?.clientWidth ?? 980;
  spawnDeckCard(w);
  spawnDeckCard(w);
  rafId = requestAnimationFrame(frame);
});

onBeforeUnmount(() => {
  ended = true;
  cancelAnimationFrame(rafId);
  window.removeEventListener("resize", resize);
  window.removeEventListener("keydown", onKeyDown);
  trailCanvas = null;
  trailCtx = null;
});
</script>

<template>
  <!-- 特效层容器是 pointer-events:none，这里恢复点击以便随时关闭 -->
  <div class="finale" title="点击或按 Esc 提前结束" @click="finish">
    <canvas ref="canvasEl" class="finale-canvas"></canvas>
  </div>
</template>

<style scoped>
.finale {
  position: fixed;
  inset: 0;
  z-index: 50;
  cursor: pointer;
  pointer-events: auto;
}

.finale-canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
</style>
