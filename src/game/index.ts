/**
 * 游戏主体：fixed timestep 60Hz 更新 + rAF 渲染、魂斗罗式 5 角度方向瞄准、
 * 5 套主题实时切换与混搭、四类敌人与多帧爆炸特效。
 * HUD 与菜单状态通过 onHudChange 推送给外层 Vue 高清 DOM 层。
 */

import { loadGameAssets, type GameSprites, type HeroState } from "./assets";
import { GameAudio } from "./audio";
import {
  BOTTOM_Y,
  enemyDef,
  enemyHitbox,
  getGunMuzzle,
  HERO_H,
  HERO_W,
  HERO_X,
  makeBulletPool,
  makeEnemyPool,
  makeParticlePool,
  makePlatformPool,
  makeVfxPool,
  makeWarningPool,
  spawnBullet,
  spawnBurst,
  spawnDust,
  spawnEnemy,
  spawnPlatform,
  spawnVfx,
} from "./entities";
import { Renderer, type GameView } from "./render";
import {
  loadAppearance,
  saveAppearance,
  type GameAppearance,
} from "./themes";
import {
  AIM_DEFAULT_IDX,
  MAX_FRAME_MS,
  STEP_MS,
  TILE,
  VIEW_H,
  VIEW_W,
  type Facing,
  type GameHandle,
  type GameHudState,
  type GamePhase,
  type Platform,
} from "./types";

export type { GameHandle, GameHudState } from "./types";

const BEST_KEY = "tempo-pulse.game.best";
const ROW_MIN = 8;
const ROW_MAX = 14;

const GRAVITY = 0.36;
const JUMP_VY = -7.0;
const JUMP_CUT_VY = -2.8;
const MAX_FALL = 7.6;
const SHOOT_COOLDOWN = 7;
const INVULN_FRAMES = 90;
const BULLET_SPEED = 6.2;
const BASE_SCROLL = 1.3;
const MAX_SCROLL = 2.45;
const RUSHER_WARN_FRAMES = 36;

export interface GameOptions {
  onExit(): void;
  onHudChange?(hud: GameHudState): void;
}

class Game implements GameView {
  phase: GamePhase = "playing";
  frame = 0;
  score = 0;
  hp = 3;
  best = 0;
  isNewBest = false;
  invuln = 0;
  aimIdx = AIM_DEFAULT_IDX;
  facing: Facing = 1;
  muted = false;
  shake = 0;
  appearance: GameAppearance = loadAppearance();
  platforms = makePlatformPool();
  bullets = makeBulletPool();
  enemies = makeEnemyPool();
  warnings = makeWarningPool();
  vfx = makeVfxPool();
  particles = makeParticlePool();
  heroY = 13 * TILE;
  heroVy = 0;
  onGround = true;
  heroState: HeroState = "idle";
  crouching = false;
  heroVisible = true;
  muzzle = 0;

  private scroll = BASE_SCROLL;
  private shootTimer = 0;
  private hurtTimer = 0;
  private enemyTimer = 75;
  private coyote = 0;
  private jumpBuffer = 0;
  private keys = new Set<string>();
  private renderer!: Renderer;
  private sprites!: GameSprites;
  private audio = new GameAudio();
  private ctx: CanvasRenderingContext2D;
  private rafId = 0;
  private lastTime = 0;
  private acc = 0;
  private destroyed = false;
  private lastHudKey = "";

  constructor(
    private canvas: HTMLCanvasElement,
    private opts: GameOptions,
  ) {
    this.canvas.width = VIEW_W;
    this.canvas.height = VIEW_H;
    this.ctx = this.canvas.getContext("2d")!;
    const saved = Number(localStorage.getItem(BEST_KEY));
    this.best = Number.isFinite(saved) && saved > 0 ? saved : 0;
    this.resetWorld();
    this.emitHud();
    void this.boot();
  }

  private async boot() {
    const sprites = await loadGameAssets();
    if (this.destroyed) return;
    this.sprites = sprites;
    this.renderer = new Renderer(this.sprites, (Date.now() ^ (Math.random() * 1e9)) >>> 0);
    void this.audio.loadBgm(this.sprites.bgmPath);
    this.attachInput();
    this.lastTime = performance.now();
    this.rafId = requestAnimationFrame(this.loop);
  }

  private emitHud() {
    if (!this.opts.onHudChange) return;
    const key = `${this.phase}|${this.score}|${this.best}|${this.isNewBest}|${this.hp}|${this.aimIdx}|${this.facing}|${this.muted}`;
    if (key === this.lastHudKey) return;
    this.lastHudKey = key;
    this.opts.onHudChange({
      phase: this.phase,
      score: this.score,
      best: Math.max(this.best, this.score),
      isNewBest: this.isNewBest,
      hp: this.hp,
      aimIdx: this.aimIdx,
      facing: this.facing,
      muted: this.muted,
    });
  }

  private resetWorld() {
    this.platforms.clear();
    this.bullets.clear();
    this.enemies.clear();
    this.warnings.clear();
    this.vfx.clear();
    this.particles.clear();
    this.score = 0;
    this.isNewBest = false;
    this.hp = 3;
    this.frame = 0;
    this.shake = 0;
    this.scroll = BASE_SCROLL;
    this.invuln = 90;
    this.aimIdx = AIM_DEFAULT_IDX;
    this.facing = 1;
    this.heroY = 13 * TILE;
    this.heroVy = 0;
    this.onGround = true;
    this.crouching = false;
    this.coyote = 0;
    this.jumpBuffer = 0;
    this.enemyTimer = 75;
    this.hurtTimer = 0;
    this.muzzle = 0;
    spawnPlatform(this.platforms, -32, 13 * TILE, 36);
    this.renderer?.advance(0);
  }

  private setPhase(next: GamePhase) {
    this.phase = next;
    this.audio.setPaused(next !== "playing");
    if (next === "playing") {
      this.lastTime = performance.now();
    }
    this.emitHud();
  }

  pause() {
    if (this.phase === "playing") this.setPhase("paused");
  }

  resume() {
    if (this.phase === "paused") {
      this.audio.unlock();
      this.setPhase("playing");
    }
  }

  restart() {
    if (!this.sprites) return;
    this.renderer = new Renderer(this.sprites, (Date.now() ^ (Math.random() * 1e9)) >>> 0);
    this.resetWorld();
    this.setPhase("playing");
    this.audio.unlock();
    this.emitHud();
  }

  toggleMute() {
    this.muted = !this.muted;
    this.audio.setMuted(this.muted);
    this.emitHud();
  }

  setAppearance(next: GameAppearance) {
    this.appearance = { ...next };
    saveAppearance(this.appearance);
    // 暂停或结算界面调整外观时立即重绘一帧，方便玩家实时预览
    if (this.renderer) {
      this.renderer.render(this.ctx, this);
    }
  }

  getAppearance(): GameAppearance {
    return { ...this.appearance };
  }

  // ---- 输入 ----

  private attachInput() {
    window.addEventListener("keydown", this.onKeyDown);
    window.addEventListener("keyup", this.onKeyUp);
    window.addEventListener("blur", this.onBlur);
  }

  private detachInput() {
    window.removeEventListener("keydown", this.onKeyDown);
    window.removeEventListener("keyup", this.onKeyUp);
    window.removeEventListener("blur", this.onBlur);
  }

  private onKeyDown = (e: KeyboardEvent) => {
    this.audio.unlock();
    const blockDefault = [
      "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown",
      "KeyA", "KeyD", "KeyW", "KeyS", "Space", "KeyJ", "KeyX",
    ];
    if (blockDefault.includes(e.code)) e.preventDefault();

    if (e.code === "Escape") {
      if (this.phase === "playing") this.setPhase("paused");
      else if (this.phase === "paused") this.setPhase("playing");
      return;
    }
    if (this.phase === "gameover") {
      if (e.code === "Enter" || e.code === "Space") this.restart();
      if (e.code === "KeyQ") this.opts.onExit();
      return;
    }
    if (this.phase === "paused") {
      if (e.code === "KeyR") this.restart();
      if (e.code === "KeyQ") this.opts.onExit();
      return;
    }

    if (!e.repeat) {
      if (e.code === "ArrowLeft" || e.code === "KeyA") {
        this.facing = -1;
      } else if (e.code === "ArrowRight" || e.code === "KeyD") {
        this.facing = 1;
      } else if (e.code === "Space" || e.code === "KeyK") {
        this.jumpBuffer = 6;
      } else if (e.code === "KeyM") {
        this.toggleMute();
      }
    }
    this.keys.add(e.code);
  };

  private onKeyUp = (e: KeyboardEvent) => {
    this.keys.delete(e.code);
    if ((e.code === "Space" || e.code === "KeyK") && this.heroVy < JUMP_CUT_VY) {
      this.heroVy = JUMP_CUT_VY;
    }
  };

  private onBlur = () => {
    if (this.phase === "playing") this.setPhase("paused");
    this.keys.clear();
  };

  private computeAimIndex(): number {
    const up = this.keys.has("ArrowUp") || this.keys.has("KeyW");
    const down = this.keys.has("ArrowDown") || this.keys.has("KeyS");
    const left = this.keys.has("ArrowLeft") || this.keys.has("KeyA");
    const right = this.keys.has("ArrowRight") || this.keys.has("KeyD");

    if (left && !right) this.facing = -1;
    else if (right && !left) this.facing = 1;

    this.crouching = this.onGround && down && !up;

    const horizontalHeld = left || right;
    if (up && !down) return horizontalHeld ? 3 : 4;
    if (down && !up) return !this.onGround && !horizontalHeld ? 0 : 1;
    return 2;
  }

  // ---- 主循环 ----

  private loop = (now: number) => {
    if (this.destroyed) return;
    this.rafId = requestAnimationFrame(this.loop);
    let delta = now - this.lastTime;
    this.lastTime = now;
    if (delta > MAX_FRAME_MS) delta = MAX_FRAME_MS;
    this.acc += delta;
    while (this.acc >= STEP_MS) {
      this.step();
      this.acc -= STEP_MS;
    }
    this.renderer?.render(this.ctx, this);
    this.emitHud();
  };

  private step() {
    this.frame++;
    if (this.phase !== "playing") return;
    if (this.shake > 0) this.shake--;
    this.updateWorld();
    this.updateHero();
    this.updateBullets();
    this.updateWarnings();
    this.updateEnemies();
    this.collide();
    this.updateVfx();
    this.updateParticles();
    this.decideHeroVisual();
  }

  private maxSafeGapTiles(dyRows: number): number {
    const deltaY = dyRows * TILE;
    const disc = JUMP_VY * JUMP_VY + 2 * GRAVITY * deltaY;
    if (disc <= 0) return 1;
    const airFrames = (-JUMP_VY + Math.sqrt(disc)) / GRAVITY;
    const maxPx = airFrames * this.scroll * 0.7;
    return Math.max(1, Math.min(4, Math.floor(maxPx / TILE)));
  }

  private updateWorld() {
    this.scroll = Math.min(MAX_SCROLL, BASE_SCROLL + this.frame * 0.00016);
    this.renderer.advance(this.scroll);

    for (const p of this.platforms.items) {
      if (p.active) p.x -= this.scroll;
    }
    for (const p of this.platforms.items) {
      if (p.active && p.x + p.cols * TILE < -32) p.active = false;
    }

    let rightEdge = -Infinity;
    let lastRow = 13;
    for (const p of this.platforms.items) {
      if (!p.active) continue;
      const edge = p.x + p.cols * TILE;
      if (edge > rightEdge) {
        rightEdge = edge;
        lastRow = Math.round(p.y / TILE);
      }
    }

    if (rightEdge < VIEW_W + 40) {
      const dyPool = [-2, -1, -1, 0, 0, 1, 1, 2];
      const rawDy = dyPool[(Math.random() * dyPool.length) | 0];
      const row = Math.max(ROW_MIN, Math.min(ROW_MAX, lastRow + rawDy));
      const actualDy = row - lastRow;
      const maxGap = this.maxSafeGapTiles(actualDy);
      const gap = 1 + ((Math.random() * maxGap) | 0);
      const cols = 7 + ((Math.random() * 9) | 0);
      spawnPlatform(this.platforms, rightEdge + gap * TILE, row * TILE, cols);
    }
  }

  private platformUnder(feetY: number): Platform | null {
    const footLeft = HERO_X - HERO_W / 2 + 2;
    const footRight = HERO_X + HERO_W / 2 - 2;
    let bestPlat: Platform | null = null;
    for (const p of this.platforms.items) {
      if (!p.active) continue;
      if (footRight < p.x || footLeft > p.x + p.cols * TILE) continue;
      if (feetY >= p.y && (!bestPlat || p.y < bestPlat.y)) bestPlat = p;
    }
    return bestPlat;
  }

  private performJump() {
    this.heroVy = JUMP_VY;
    this.onGround = false;
    this.coyote = 0;
    this.jumpBuffer = 0;
    spawnDust(this.particles, HERO_X, this.heroY);
    this.audio.jump();
  }

  private updateHero() {
    const prevFeet = this.heroY;
    if (this.jumpBuffer > 0) this.jumpBuffer--;

    if (this.onGround) {
      const ground = this.platformUnder(this.heroY + 2);
      if (ground) {
        this.heroY = ground.y;
        if (this.jumpBuffer > 0) this.performJump();
      } else {
        this.onGround = false;
        this.coyote = 6;
      }
    }

    if (!this.onGround) {
      if (this.coyote > 0 && this.jumpBuffer > 0) {
        this.performJump();
      } else {
        this.heroVy = Math.min(MAX_FALL, this.heroVy + GRAVITY);
        this.heroY += this.heroVy;
        if (this.heroVy > 0) {
          const plat = this.platformUnder(this.heroY);
          if (plat && prevFeet <= plat.y + 4) {
            this.heroY = plat.y;
            this.heroVy = 0;
            this.onGround = true;
            spawnDust(this.particles, HERO_X, this.heroY);
            if (this.jumpBuffer > 0) this.performJump();
          }
        }
        if (this.coyote > 0) this.coyote--;
      }
    }

    if (this.heroY > BOTTOM_Y) {
      this.damage(true);
      if (this.phase === "playing") this.respawn();
    }

    this.aimIdx = this.computeAimIndex();

    if (this.shootTimer > 0) this.shootTimer--;
    if (this.muzzle > 0) this.muzzle--;
    if (this.keys.has("KeyJ") || this.keys.has("KeyX")) {
      if (this.shootTimer <= 0) {
        const gun = getGunMuzzle(
          this.heroY + (this.crouching ? 5 : 0),
          this.aimIdx,
          this.facing,
        );
        if (spawnBullet(this.bullets, gun.mx, gun.my, this.aimIdx, this.facing, BULLET_SPEED)) {
          this.shootTimer = SHOOT_COOLDOWN;
          this.muzzle = 4;
          this.audio.shoot();
        }
      }
    }

    if (this.invuln > 0) this.invuln--;
    if (this.hurtTimer > 0) this.hurtTimer--;
  }

  private respawn() {
    let target: Platform | null = null;
    for (const p of this.platforms.items) {
      if (!p.active) continue;
      if (HERO_X >= p.x + 10 && HERO_X <= p.x + p.cols * TILE - 10) {
        if (!target || p.y < target.y) target = p;
      }
    }
    if (!target) {
      let refRow = 13;
      for (const p of this.platforms.items) {
        if (!p.active) continue;
        if (p.x >= HERO_X) {
          refRow = Math.round(p.y / TILE);
          break;
        }
      }
      target = spawnPlatform(this.platforms, HERO_X - 3 * TILE, refRow * TILE, 9);
    }
    const safeY = target ? target.y : 13 * TILE;
    this.heroY = safeY - 46;
    this.heroVy = 0;
    this.onGround = false;
    this.invuln = INVULN_FRAMES;
  }

  private damage(bypassInvuln = false) {
    if (!bypassInvuln && this.invuln > 0) return;
    this.hp--;
    this.invuln = INVULN_FRAMES;
    this.hurtTimer = 22;
    this.shake = 5;
    this.audio.hurt();
    spawnBurst(this.particles, HERO_X, this.heroY - 24, ["#fb4934", "#fabd2f"], 12);
    if (this.hp <= 0) {
      if (this.score > this.best) {
        this.best = this.score;
        this.isNewBest = true;
        localStorage.setItem(BEST_KEY, String(this.best));
      }
      this.setPhase("gameover");
      this.audio.gameover();
    }
  }

  private updateBullets() {
    for (const b of this.bullets.items) {
      if (!b.active) continue;
      b.x += b.vx;
      b.y += b.vy;
      b.life--;
      if (b.life <= 0 || b.x < -12 || b.x > VIEW_W + 12 || b.y < -12 || b.y > VIEW_H + 12) {
        b.active = false;
      }
    }
  }

  private updateWarnings() {
    for (const w of this.warnings.items) {
      if (!w.active) continue;
      w.timer--;
      if (w.timer <= 0) {
        w.active = false;
        spawnEnemy(this.enemies, "rusher", -34, w.y);
      }
    }
  }

  private updateEnemies() {
    this.enemyTimer--;
    if (this.enemyTimer <= 0) {
      const base = Math.max(32, 92 - this.frame * 0.0085);
      this.enemyTimer = base * (0.72 + Math.random() * 0.56);
      this.spawnOneEnemy();
    }

    for (const e of this.enemies.items) {
      if (!e.active) continue;
      e.t++;
      if (e.flash > 0) e.flash--;

      switch (e.kind) {
        case "crawler": {
          const plat = e.plat;
          if (!plat || !plat.active) {
            e.active = false;
            break;
          }
          e.x -= this.scroll + enemyDef("crawler").speed;
          e.y = plat.y - enemyDef("crawler").h / 2;
          if (e.x < plat.x + 6 || e.x < -24) e.active = false;
          break;
        }
        case "flyer":
          e.x -= this.scroll + enemyDef("flyer").speed;
          e.y = e.baseY + Math.sin(e.t * 0.055) * 24;
          if (e.x < -36) e.active = false;
          break;
        case "dropper": {
          const prevY = e.y;
          e.y += e.vy;
          e.x -= this.scroll * 0.35;
          for (const p of this.platforms.items) {
            if (!p.active) continue;
            if (e.x < p.x || e.x > p.x + p.cols * TILE) continue;
            if (prevY <= p.y - 10 && e.y >= p.y - 10) {
              spawnVfx(this.vfx, "explosion", e.x, p.y - 14);
              e.active = false;
              break;
            }
          }
          if (e.y > VIEW_H + 28) e.active = false;
          break;
        }
        case "rusher":
          e.x += e.vx;
          if (e.x > VIEW_W + 44) e.active = false;
          break;
      }
    }
  }

  private spawnOneEnemy() {
    const allowRusher = this.frame > 900;
    const roll = Math.random() * (allowRusher ? 11 : 9);
    if (roll < 3.6) {
      let plat: Platform | null = null;
      for (const p of this.platforms.items) {
        if (!p.active) continue;
        const right = p.x + p.cols * TILE;
        if (right >= VIEW_W - 6 && p.x < VIEW_W + 24) plat = p;
      }
      if (plat) {
        const e = spawnEnemy(this.enemies, "crawler", VIEW_W + 8, plat.y - 11);
        if (e) e.plat = plat;
      } else {
        spawnEnemy(this.enemies, "flyer", VIEW_W + 24, 52 + Math.random() * 100);
      }
    } else if (roll < 6.6) {
      spawnEnemy(this.enemies, "flyer", VIEW_W + 24, 52 + Math.random() * 100);
    } else if (roll < 9) {
      spawnEnemy(this.enemies, "dropper", HERO_X + (Math.random() - 0.3) * 150, -18);
    } else {
      const w = this.warnings.obtain();
      if (w) {
        w.y = Math.max(54, Math.min(VIEW_H - 42, this.heroY - 22));
        w.timer = RUSHER_WARN_FRAMES;
        w.active = true;
      }
    }
  }

  private collide() {
    const heroBox = {
      x: HERO_X - HERO_W / 2,
      y: this.heroY - HERO_H,
      w: HERO_W,
      h: HERO_H,
    };

    for (const b of this.bullets.items) {
      if (!b.active) continue;
      for (const e of this.enemies.items) {
        if (!e.active) continue;
        const box = enemyHitbox(e);
        if (
          b.x >= box.x - 4 &&
          b.x <= box.x + box.w + 4 &&
          b.y >= box.y - 4 &&
          b.y <= box.y + box.h + 4
        ) {
          b.active = false;
          e.hp--;
          e.flash = 4;
          if (e.hp <= 0) {
            e.active = false;
            this.score += enemyDef(e.kind).score;
            this.shake = 3;
            spawnVfx(this.vfx, "explosion", e.x, e.y);
            spawnBurst(this.particles, e.x, e.y, ["#fabd2f", "#fe8019", "#fbf1c7"], 8);
            this.audio.explode();
          } else {
            spawnVfx(this.vfx, "hit", b.x, b.y);
            this.audio.hit();
          }
          break;
        }
      }
    }

    if (this.invuln <= 0) {
      for (const e of this.enemies.items) {
        if (!e.active) continue;
        const box = enemyHitbox(e);
        if (
          heroBox.x < box.x + box.w &&
          heroBox.x + heroBox.w > box.x &&
          heroBox.y < box.y + box.h &&
          heroBox.y + heroBox.h > box.y
        ) {
          e.active = false;
          spawnVfx(this.vfx, "explosion", e.x, e.y);
          this.damage(false);
          break;
        }
      }
    }
  }

  private updateVfx() {
    for (const v of this.vfx.items) {
      if (!v.active) continue;
      v.x -= this.scroll * 0.35;
      v.tick++;
      const stepFrames = v.kind === "explosion" ? 4 : 3;
      const total = v.kind === "explosion" ? 6 : 4;
      if (v.tick >= stepFrames) {
        v.tick = 0;
        v.frame++;
        if (v.frame >= total) v.active = false;
      }
    }
  }

  private updateParticles() {
    for (const p of this.particles.items) {
      if (!p.active) continue;
      p.x += p.vx - this.scroll * 0.45;
      p.y += p.vy;
      p.vy += 0.06;
      p.life--;
      if (p.life <= 0) p.active = false;
    }
  }

  private decideHeroVisual() {
    this.heroVisible = !(this.invuln > 0 && this.frame % 8 < 4);
    if (this.hurtTimer > 0) {
      this.heroState = "hurt";
    } else if (!this.onGround) {
      this.heroState = "jump";
    } else if (this.muzzle > 0) {
      this.heroState = "shoot";
    } else if (this.frame < 24) {
      this.heroState = "idle";
    } else {
      this.heroState = "run";
    }
  }

  destroy() {
    this.destroyed = true;
    cancelAnimationFrame(this.rafId);
    this.detachInput();
    this.audio.destroy();
  }
}

export function startGame(canvas: HTMLCanvasElement, opts: GameOptions): GameHandle {
  const game = new Game(canvas, opts);
  return {
    pause: () => game.pause(),
    resume: () => game.resume(),
    restart: () => game.restart(),
    toggleMute: () => game.toggleMute(),
    setAppearance: (a) => game.setAppearance(a),
    getAppearance: () => game.getAppearance(),
    destroy: () => game.destroy(),
  };
}
