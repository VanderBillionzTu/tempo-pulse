/**
 * 实体与对象池：子弹、敌人、预警标、多帧像素特效、粒子、屋顶高楼平台。
 */

import {
  AIM_ANGLES,
  TILE,
  VIEW_H,
  VIEW_W,
  type Bullet,
  type Enemy,
  type EnemyKind,
  type Facing,
  type Particle,
  type Platform,
  type VfxAnim,
  type WarningMark,
} from "./types";

export class Pool<T extends { active: boolean }> {
  readonly items: T[] = [];
  constructor(make: () => T, size: number) {
    for (let i = 0; i < size; i++) this.items.push(make());
  }

  obtain(): T | null {
    for (const it of this.items) {
      if (!it.active) return it;
    }
    return null;
  }

  clear() {
    for (const it of this.items) it.active = false;
  }
}

export function makeBulletPool(size = 48): Pool<Bullet> {
  return new Pool<Bullet>(
    () => ({ x: 0, y: 0, vx: 0, vy: 0, life: 0, active: false }),
    size,
  );
}

export function makeEnemyPool(size = 28): Pool<Enemy> {
  return new Pool<Enemy>(
    () => ({
      kind: "crawler" as const,
      x: 0,
      y: 0,
      vx: 0,
      vy: 0,
      hp: 1,
      t: 0,
      flash: 0,
      baseY: 0,
      plat: null,
      active: false,
    }),
    size,
  );
}

export function makeWarningPool(size = 6): Pool<WarningMark> {
  return new Pool<WarningMark>(
    () => ({ y: 0, timer: 0, active: false }),
    size,
  );
}

export function makeVfxPool(size = 24): Pool<VfxAnim> {
  return new Pool<VfxAnim>(
    () => ({ kind: "explosion", x: 0, y: 0, frame: 0, tick: 0, active: false }),
    size,
  );
}

export function makeParticlePool(size = 120): Pool<Particle> {
  return new Pool<Particle>(
    () => ({
      x: 0,
      y: 0,
      vx: 0,
      vy: 0,
      life: 0,
      maxLife: 1,
      color: "#fff",
      size: 2,
      active: false,
    }),
    size,
  );
}

export function makePlatformPool(size = 12): Pool<Platform> {
  return new Pool<Platform>(
    () => ({ x: 0, y: 0, cols: 0, styleSeed: 0, active: false }),
    size,
  );
}

/** 主角碰撞盒（匹配 56×56 16-bit 主角躯干，脚底在 heroY） */
export const HERO_X = Math.round(VIEW_W / 3);
export const HERO_W = 18;
export const HERO_H = 42;
export const GUN_LEN = 22;

/** 统一计算枪械枢轴与枪口尖端坐标，保证独立旋转枪械与子弹出生点精准重合 */
export function getGunMuzzle(
  heroY: number,
  aimIdx: number,
  facing: Facing,
): { ox: number; oy: number; mx: number; my: number } {
  const ox = HERO_X + facing * 4;
  const oy = heroY - 27;
  const rad = (AIM_ANGLES[aimIdx] * Math.PI) / 180;
  return {
    ox,
    oy,
    mx: ox + Math.cos(rad) * GUN_LEN * facing,
    my: oy - Math.sin(rad) * GUN_LEN,
  };
}

/** 四类敌人参数表（碰撞盒略小于视觉轮廓，保证街机手感公平） */
const ENEMY_DEFS: Record<
  EnemyKind,
  { hp: number; speed: number; w: number; h: number; score: number }
> = {
  crawler: { hp: 2, speed: 0.42, w: 22, h: 22, score: 100 },
  flyer: { hp: 2, speed: 0.85, w: 28, h: 28, score: 150 },
  dropper: { hp: 2, speed: 1.25, w: 34, h: 22, score: 140 },
  rusher: { hp: 2, speed: 3.15, w: 50, h: 20, score: 240 },
};

export function enemyDef(kind: EnemyKind) {
  return ENEMY_DEFS[kind];
}

export function enemyHitbox(e: Enemy): { x: number; y: number; w: number; h: number } {
  const d = ENEMY_DEFS[e.kind];
  return { x: e.x - d.w / 2, y: e.y - d.h / 2, w: d.w, h: d.h };
}

export function spawnEnemy(
  pool: Pool<Enemy>,
  kind: EnemyKind,
  x: number,
  y: number,
): Enemy | null {
  const e = pool.obtain();
  if (!e) return null;
  const d = ENEMY_DEFS[kind];
  e.kind = kind;
  e.x = x;
  e.y = y;
  e.hp = d.hp;
  e.t = 0;
  e.flash = 0;
  e.baseY = y;
  e.plat = null;
  e.vx = kind === "rusher" ? d.speed : -d.speed;
  e.vy = kind === "dropper" ? d.speed : 0;
  e.active = true;
  return e;
}

export function spawnBullet(
  pool: Pool<Bullet>,
  x: number,
  y: number,
  aimIdx: number,
  facing: Facing,
  speed = 6.2,
  life = 64,
): Bullet | null {
  const b = pool.obtain();
  if (!b) return null;
  const rad = (AIM_ANGLES[aimIdx] * Math.PI) / 180;
  b.x = x;
  b.y = y;
  b.vx = Math.cos(rad) * speed * facing;
  b.vy = -Math.sin(rad) * speed;
  b.life = life;
  b.active = true;
  return b;
}

export function spawnVfx(
  pool: Pool<VfxAnim>,
  kind: VfxAnim["kind"],
  x: number,
  y: number,
) {
  const v = pool.obtain();
  if (!v) return;
  v.kind = kind;
  v.x = x;
  v.y = y;
  v.frame = 0;
  v.tick = 0;
  v.active = true;
}

export function spawnBurst(
  pool: Pool<Particle>,
  x: number,
  y: number,
  colors: string[],
  count = 8,
) {
  for (let i = 0; i < count; i++) {
    const p = pool.obtain();
    if (!p) return;
    const ang = Math.random() * Math.PI * 2;
    const sp = 0.6 + Math.random() * 2.2;
    p.x = x;
    p.y = y;
    p.vx = Math.cos(ang) * sp;
    p.vy = Math.sin(ang) * sp - 0.7;
    p.maxLife = 18 + Math.random() * 16;
    p.life = p.maxLife;
    p.color = colors[(Math.random() * colors.length) | 0];
    p.size = 1 + ((Math.random() * 2) | 0);
    p.active = true;
  }
}

export function spawnDust(pool: Pool<Particle>, x: number, y: number) {
  for (let i = 0; i < 4; i++) {
    const p = pool.obtain();
    if (!p) return;
    p.x = x + (Math.random() - 0.5) * 12;
    p.y = y - 1;
    p.vx = -0.4 - Math.random() * 0.55;
    p.vy = -0.3 - Math.random() * 0.45;
    p.maxLife = 14 + ((Math.random() * 6) | 0);
    p.life = p.maxLife;
    p.color = "rgba(180, 210, 235, 0.75)";
    p.size = 2;
    p.active = true;
  }
}

let platformSeq = 1;
export function spawnPlatform(
  pool: Pool<Platform>,
  x: number,
  y: number,
  cols: number,
): Platform | null {
  const p = pool.obtain();
  if (!p) return null;
  p.x = x;
  p.y = y;
  p.cols = cols;
  p.styleSeed = (platformSeq++ * 2654435761) >>> 0;
  p.active = true;
  return p;
}

/** 主角掉出屏幕底部的边界 */
export const BOTTOM_Y = VIEW_H + TILE + 12;
