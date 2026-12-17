/** 摸鱼小游戏：类型与常量。逻辑分辨率 480×270，瓦片基准 16px（16-bit 原生像素比例）。 */

/** 逻辑画布宽（16:9，整数倍放大到 960×540） */
export const VIEW_W = 480;
/** 逻辑画布高 */
export const VIEW_H = 270;
/** Warped City 16-bit 瓦片边长 */
export const TILE = 16;
/** 更新频率（fixed timestep） */
export const FPS = 60;
export const STEP_MS = 1000 / FPS;
/** 一帧增量的钳制上限（后台回来不跳帧） */
export const MAX_FRAME_MS = 100;

/** 面朝方向：1 朝右，-1 朝左 */
export type Facing = 1 | -1;

/** 机枪 5 个角度档（度数，面朝半平面内；正数向上） */
export const AIM_ANGLES = [-90, -45, 0, 45, 90] as const;
/** 平射（0°）下标 */
export const AIM_DEFAULT_IDX = 2;

/** 敌人四类入场模式 */
export type EnemyKind = "crawler" | "flyer" | "dropper" | "rusher";

export interface Platform {
  /** 左边缘世界 x */
  x: number;
  /** 顶面 y */
  y: number;
  /** 瓦片列数 */
  cols: number;
  /** 建筑立面与屋顶霓虹装饰种子 */
  styleSeed: number;
  active: boolean;
}

export interface Bullet {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  active: boolean;
}

export interface Enemy {
  kind: EnemyKind;
  x: number;
  y: number;
  vx: number;
  vy: number;
  hp: number;
  /** 存活帧数（驱动多帧动画与飞行正弦相位） */
  t: number;
  /** 受击闪白剩余帧 */
  flash: number;
  /** flyer 正弦基准高度 */
  baseY: number;
  /** crawler 绑定的屋顶平台 */
  plat: Platform | null;
  active: boolean;
}

/** 左侧后方突袭敌人的提前预警标记 */
export interface WarningMark {
  y: number;
  timer: number;
  active: boolean;
}

/** 多帧像素特效（爆炸 / 子弹命中波纹） */
export interface VfxAnim {
  kind: "explosion" | "hit";
  x: number;
  y: number;
  frame: number;
  tick: number;
  active: boolean;
}

export interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  maxLife: number;
  color: string;
  size: number;
  active: boolean;
}

import type { GameAppearance } from "./themes";

export type GamePhase = "playing" | "paused" | "gameover";

/** 传给外层 Vue 高清 DOM HUD / 弹窗的只读快照 */
export interface GameHudState {
  phase: GamePhase;
  score: number;
  best: number;
  isNewBest: boolean;
  hp: number;
  aimIdx: number;
  facing: Facing;
  muted: boolean;
}

/** 窗口层与游戏逻辑层的接口约定 */
export interface GameHandle {
  pause(): void;
  resume(): void;
  restart(): void;
  toggleMute(): void;
  setAppearance(appearance: GameAppearance): void;
  getAppearance(): GameAppearance;
  destroy(): void;
}
