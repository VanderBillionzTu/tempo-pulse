/**
 * 纯像素渲染层：按 6 部位自由混搭渲染 5 套 16-bit 美术（夜空、大月亮、双层云朵、
 * 远近城市楼群剪影、屋顶高楼建筑、主角与 5 角度独立旋转枪械、四类多帧敌人与 6 帧爆炸）。
 * HUD 与菜单全部交由 GameApp.vue 高清 DOM 层渲染，画布零糊字。
 */

import type { GameSprites, HeroState, SpriteSheet } from "./assets";
import { getGunMuzzle, HERO_X, Pool } from "./entities";
import { THEME_METAS, type GameAppearance } from "./themes";
import {
  AIM_ANGLES,
  TILE,
  VIEW_H,
  VIEW_W,
  type Bullet,
  type Enemy,
  type Facing,
  type GamePhase,
  type Particle,
  type Platform,
  type VfxAnim,
  type WarningMark,
} from "./types";

export interface GameView {
  phase: GamePhase;
  frame: number;
  invuln: number;
  aimIdx: number;
  facing: Facing;
  shake: number;
  appearance: GameAppearance;
  platforms: Pool<Platform>;
  bullets: Pool<Bullet>;
  enemies: Pool<Enemy>;
  warnings: Pool<WarningMark>;
  vfx: Pool<VfxAnim>;
  particles: Pool<Particle>;
  heroY: number;
  heroVy: number;
  onGround: boolean;
  heroState: HeroState;
  crouching: boolean;
  heroVisible: boolean;
  muzzle: number;
}

interface CloudInst {
  x: number;
  y: number;
  kind: 0 | 1;
  speedMul: number;
  alpha: number;
}

function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export class Renderer {
  private skyOffset = 0;
  private moonX = 368;
  private farOffset = 0;
  private nearOffset = 0;
  private clouds: CloudInst[] = [];
  private rng: () => number;

  constructor(
    private sprites: GameSprites,
    seed: number,
  ) {
    this.rng = mulberry32(seed);
    this.initClouds();
  }

  private initClouds() {
    const rng = this.rng;
    for (let i = 0; i < 6; i++) {
      this.clouds.push({
        x: i * 116 + rng() * 44,
        y: 12 + (i % 3) * 24 + rng() * 12,
        kind: (i % 2) as 0 | 1,
        speedMul: 0.032 + (i % 3) * 0.014,
        alpha: 0.74 + (i % 2) * 0.16,
      });
    }
  }

  advance(scroll: number) {
    this.skyOffset += scroll * 0.028;
    this.moonX -= scroll * 0.008;
    if (this.moonX < -78) this.moonX = VIEW_W + 24;

    for (const c of this.clouds) {
      c.x -= scroll * c.speedMul;
      if (c.x < -160) c.x = VIEW_W + 24 + this.rng() * 80;
    }

    this.farOffset += scroll * 0.14;
    this.nearOffset += scroll * 0.34;
  }

  private drawTiled(
    ctx: CanvasRenderingContext2D,
    img: CanvasImageSource,
    offset: number,
    y: number,
  ) {
    const w =
      img instanceof HTMLImageElement
        ? img.naturalWidth || 128
        : (img as HTMLCanvasElement).width || 128;
    const startX = -(((offset % w) + w) % w);
    for (let x = Math.floor(startX); x < VIEW_W + w; x += w) {
      ctx.drawImage(img, x, y);
    }
  }

  private sourceHeight(img: CanvasImageSource): number {
    return img instanceof HTMLImageElement
      ? img.naturalHeight || 128
      : (img as HTMLCanvasElement).height || 128;
  }

  private drawSheetFrame(
    ctx: CanvasRenderingContext2D,
    s: SpriteSheet,
    frameIdx: number,
    dx: number,
    dy: number,
  ) {
    const idx = ((frameIdx % s.frames) + s.frames) % s.frames;
    ctx.drawImage(
      s.img,
      idx * s.frameW,
      0,
      s.frameW,
      s.frameH,
      dx,
      dy,
      s.frameW,
      s.frameH,
    );
  }

  render(ctx: CanvasRenderingContext2D, g: GameView) {
    ctx.imageSmoothingEnabled = false;
    ctx.save();

    if (g.shake > 0 && g.phase === "playing") {
      const sx = ((Math.random() - 0.5) * 3) | 0;
      const sy = ((Math.random() - 0.5) * 3) | 0;
      ctx.translate(sx, sy);
    }

    const skyPack = this.sprites.themes[g.appearance.sky];
    const skyMeta = THEME_METAS[g.appearance.sky];
    const moonPack = this.sprites.themes[g.appearance.moon];
    const moonMeta = THEME_METAS[g.appearance.moon];
    const cloudPack = this.sprites.themes[g.appearance.clouds];

    // 1. 远景夜空（顶部纯色无缝衔接所选 sky.png 首行，下部无缝滚动平铺）
    ctx.fillStyle = skyMeta.skyTop;
    ctx.fillRect(0, 0, VIEW_W, VIEW_H);
    const skyY = Math.max(0, VIEW_H - (skyPack.sky.naturalHeight || 128) - 48);
    this.drawTiled(ctx, skyPack.sky, this.skyOffset, skyY);
    // 地平线以下延伸压暗，防止露出空白
    ctx.fillStyle = "rgba(8, 10, 22, 0.72)";
    ctx.fillRect(0, skyY + (skyPack.sky.naturalHeight || 128), VIEW_W, VIEW_H);

    // 若用户放了自定义 bg.png，像素化后柔和叠加在夜空层
    if (this.sprites.customBg) {
      ctx.globalAlpha = 0.72;
      ctx.drawImage(this.sprites.customBg, 0, 0);
      ctx.globalAlpha = 1;
    }

    // 2. 大月亮（极缓慢移动 + 对应主题色柔和月晕）
    const mx = Math.round(this.moonX);
    const my = 14;
    const moonW = moonPack.moon.naturalWidth || 68;
    const mcx = mx + moonW / 2;
    const mcy = my + moonW / 2;
    ctx.globalAlpha = 0.14;
    ctx.fillStyle = moonMeta.moonGlow;
    ctx.beginPath();
    ctx.arc(mcx, mcy, moonW * 0.72, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = 0.22;
    ctx.beginPath();
    ctx.arc(mcx, mcy, moonW * 0.56, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = 1;
    ctx.drawImage(moonPack.moon, mx, my);

    // 3. 像素云层（所选主题两款云朵错落缓慢飘过）
    for (const c of this.clouds) {
      const img = cloudPack.clouds[c.kind];
      ctx.globalAlpha = c.alpha;
      ctx.drawImage(img, Math.round(c.x), Math.round(c.y));
    }
    ctx.globalAlpha = 1;

    // 4. 该夜景主题专属的远景与近景两层城市楼群（随 sky 主题完整切换，不再残留固定紫色大楼）
    ctx.globalAlpha = g.appearance.sky === "b" ? 0.78 : 0.88;
    const farY = VIEW_H - this.sourceHeight(skyPack.cityFar) - 6;
    this.drawTiled(ctx, skyPack.cityFar, this.farOffset, farY);
    ctx.globalAlpha = g.appearance.sky === "b" ? 0.88 : 0.94;
    const nearY = VIEW_H - this.sourceHeight(skyPack.cityNear) + (g.appearance.sky === "b" ? 14 : 4);
    this.drawTiled(ctx, skyPack.cityNear, this.nearOffset, nearY);
    ctx.globalAlpha = 1;

    // 5. 屋顶高楼平台（按所选 roof 主题平铺，并精确对齐可踩屋顶平面）
    for (const p of g.platforms.items) {
      if (!p.active) continue;
      this.drawRooftopBuilding(ctx, p, g.appearance.roof);
    }

    // 6. 粒子（扬尘与火星）
    for (const p of g.particles.items) {
      if (!p.active) continue;
      ctx.globalAlpha = Math.max(0, p.life / p.maxLife);
      ctx.fillStyle = p.color;
      ctx.fillRect(Math.round(p.x), Math.round(p.y), p.size, p.size);
    }
    ctx.globalAlpha = 1;

    // 7. 四类多帧敌人
    for (const e of g.enemies.items) {
      if (!e.active) continue;
      this.drawEnemy(ctx, e, g.frame);
    }

    // 8. 左侧后方突袭预警标志
    this.drawWarnings(ctx, g);

    // 9. 能量子弹（3 帧循环 + 按弹道旋转）
    for (const b of g.bullets.items) {
      if (!b.active) continue;
      const s = this.sprites.vfx.shot;
      const fi = ((g.frame / 3) | 0) % s.frames;
      ctx.save();
      ctx.translate(Math.round(b.x), Math.round(b.y));
      ctx.rotate(Math.atan2(b.vy, b.vx));
      this.drawSheetFrame(ctx, s, fi, -Math.round(s.frameW / 2), -Math.round(s.frameH / 2));
      ctx.restore();
    }

    // 10. 主角与独立 5 角度旋转枪械
    if (g.heroVisible) {
      this.drawHeroAndGun(ctx, g);
    }

    // 11. 多帧像素特效（6 帧烈焰大爆炸 & 4 帧命中波纹）
    for (const v of g.vfx.items) {
      if (!v.active) continue;
      const sheet = v.kind === "explosion" ? this.sprites.vfx.explosion : this.sprites.vfx.shotHit;
      this.drawSheetFrame(
        ctx,
        sheet,
        v.frame,
        Math.round(v.x - sheet.frameW / 2),
        Math.round(v.y - sheet.frameH / 2),
      );
    }

    ctx.restore();
  }

  /** 按所选主题屋顶条带平铺建筑，屋顶踩踏面精确贴齐 p.y，下方延伸同色楼体与窗格 */
  private drawRooftopBuilding(
    ctx: CanvasRenderingContext2D,
    p: Platform,
    roofTheme: GameAppearance["roof"],
  ) {
    const roofImg = this.sprites.themes[roofTheme].roof;
    const meta = THEME_METAS[roofTheme];
    const px = Math.round(p.x);
    const py = Math.round(p.y);
    const pw = p.cols * TILE;
    const imgW = roofImg.naturalWidth || 360;
    const imgH = roofImg.naturalHeight || 48;
    const drawTop = py - meta.roofSurfaceY;
    const stripBottom = drawTop + imgH;

    // 下方楼体延伸墙面（当屋顶位置较高、roof.png 底部未触屏底时无缝续墙）
    if (stripBottom < VIEW_H) {
      const extH = VIEW_H - stripBottom + 4;
      ctx.fillStyle = meta.wallFill;
      ctx.fillRect(px + 2, stripBottom - 2, Math.max(0, pw - 4), extH);
      // 建筑左右立体描边
      ctx.fillStyle = "rgba(255, 255, 255, 0.08)";
      ctx.fillRect(px + 2, stripBottom - 2, 2, extH);
      ctx.fillStyle = "rgba(0, 0, 0, 0.35)";
      ctx.fillRect(px + pw - 4, stripBottom - 2, 2, extH);

      // 延伸墙面窗格点阵
      const cols = Math.max(1, Math.floor((pw - 16) / 14));
      const rows = Math.max(0, Math.floor((extH - 6) / 14));
      let h = p.styleSeed;
      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
          h = Math.imul(h ^ (h >>> 13), 1274126177) >>> 0;
          const wx = px + 8 + c * 14;
          const wy = stripBottom + 5 + r * 14;
          if (wx + 7 > px + pw - 6) continue;
          if (h % 100 < 28) {
            ctx.fillStyle = meta.winColor;
            ctx.globalAlpha = 0.72;
            ctx.fillRect(wx, wy, 7, 8);
            ctx.globalAlpha = 1;
          } else {
            ctx.fillStyle = "rgba(0, 0, 0, 0.32)";
            ctx.fillRect(wx, wy, 7, 8);
          }
        }
      }
    }

    // 裁切至当前平台宽度，从主题屋顶条带中按 styleSeed 取不同起始片段（让每栋楼屋顶景致错落）
    ctx.save();
    ctx.beginPath();
    ctx.rect(px, 0, pw, VIEW_H);
    ctx.clip();

    const startOffset = (p.styleSeed % Math.max(1, imgW - 40)) | 0;
    let drawn = 0;
    while (drawn < pw) {
      const srcX = (startOffset + drawn) % imgW;
      const chunkW = Math.min(pw - drawn, imgW - srcX);
      ctx.drawImage(roofImg, srcX, 0, chunkW, imgH, px + drawn, drawTop, chunkW, imgH);
      drawn += chunkW;
    }
    ctx.restore();

    // 屋顶踩踏面微弱高光线，让玩家在高强度射击时一眼看清边缘
    ctx.fillStyle = "rgba(255, 255, 255, 0.24)";
    ctx.fillRect(px + 2, py, Math.max(0, pw - 4), 1);
  }

  private drawEnemy(ctx: CanvasRenderingContext2D, e: Enemy, frame: number) {
    ctx.save();
    if (e.flash > 0) {
      ctx.filter = "brightness(3)";
    }

    switch (e.kind) {
      case "crawler": {
        const s = this.sprites.enemies.turret;
        const fi = ((e.t / 7) | 0) % s.frames;
        this.drawSheetFrame(
          ctx,
          s,
          fi,
          Math.round(e.x - s.frameW / 2),
          Math.round(e.y - s.frameH / 2),
        );
        break;
      }
      case "flyer": {
        const s = this.sprites.enemies.drone;
        const fi = ((e.t / 6) | 0) % s.frames;
        this.drawSheetFrame(
          ctx,
          s,
          fi,
          Math.round(e.x - s.frameW / 2),
          Math.round(e.y - s.frameH / 2),
        );
        break;
      }
      case "dropper": {
        const img = this.sprites.enemies.dropper;
        const dx = Math.round(e.x - img.width / 2);
        const dy = Math.round(e.y - img.height / 2);
        if (frame % 4 < 2) {
          ctx.fillStyle = "#5eead4";
          ctx.fillRect(Math.round(e.x - 5), dy - 5, 10, 5);
          ctx.fillStyle = "#f0fdfa";
          ctx.fillRect(Math.round(e.x - 2), dy - 3, 4, 3);
        }
        ctx.drawImage(img, dx, dy);
        break;
      }
      case "rusher": {
        const img = this.sprites.enemies.rusher;
        ctx.translate(Math.round(e.x), Math.round(e.y));
        ctx.scale(-1, 1);
        ctx.drawImage(img, -Math.round(img.width / 2), -Math.round(img.height / 2));
        const flameLen = 6 + (frame % 3) * 3;
        ctx.fillStyle = "#38bdf8";
        ctx.fillRect(Math.round(img.width / 2) - 2, -2, flameLen, 5);
        ctx.fillStyle = "#e0f2fe";
        ctx.fillRect(Math.round(img.width / 2) - 2, -1, Math.round(flameLen * 0.6), 3);
        break;
      }
    }

    ctx.restore();
  }

  /** 绘制主角（6 帧双腿交叉奔跑 / 跳跃腾空帧）与独立 5 角度旋转枪械 */
  private drawHeroAndGun(ctx: CanvasRenderingContext2D, g: GameView) {
    const customImg =
      this.sprites.heroCustom[g.heroState] ??
      (g.heroState === "run" ? this.sprites.heroCustom.idle : undefined);
    const heroPack = this.sprites.themes[g.appearance.hero];
    const gunImg = this.sprites.themes[g.appearance.gun].gun;
    const gunMeta = THEME_METAS[g.appearance.gun];

    const running = g.onGround && g.heroState !== "idle" && !g.crouching;
    const runFrame = ((g.frame / 5) | 0) % heroPack.heroRun.frames;
    const scaleY = g.crouching ? 0.84 : 1;

    ctx.save();
    ctx.translate(HERO_X, Math.round(g.heroY));
    ctx.scale(g.facing, scaleY);
    if (g.heroState === "hurt") {
      ctx.rotate(-0.14);
      ctx.filter = "brightness(2.4) saturate(1.4)";
    }

    if (customImg) {
      ctx.drawImage(customImg, -28, -56, 56, 56);
    } else if (!g.onGround) {
      ctx.drawImage(heroPack.heroJump, -28, -56, 56, 56);
    } else if (running) {
      this.drawSheetFrame(ctx, heroPack.heroRun, runFrame, -28, -56);
    } else {
      ctx.drawImage(heroPack.hero, -28, -56, 56, 56);
    }
    ctx.restore();

    // 独立枪械：握在手部枢轴（随奔跑帧有 1px 自然跟随），按 5 角度旋转（含开火后坐力）
    const gunBob = running ? (runFrame === 1 || runFrame === 4 ? 1 : runFrame === 2 || runFrame === 5 ? -1 : 0) : 0;
    const gun = getGunMuzzle(Math.round(g.heroY) + gunBob + (g.crouching ? 5 : 0), g.aimIdx, g.facing);
    const angleRad = (AIM_ANGLES[g.aimIdx] * Math.PI) / 180;
    const recoil = g.muzzle > 1 ? -2.5 : 0;
    const gw = gunImg.naturalWidth || 32;
    const gh = gunImg.naturalHeight || 14;

    ctx.save();
    ctx.translate(Math.round(gun.ox), Math.round(gun.oy));
    ctx.scale(g.facing, 1);
    ctx.rotate(-angleRad);
    ctx.drawImage(gunImg, Math.round(-gw * 0.28 + recoil), Math.round(-gh * 0.52), gw, gh);
    ctx.restore();

    // 瞄准激光准星点
    const dx = Math.cos(angleRad) * g.facing;
    const dy = -Math.sin(angleRad);
    ctx.fillStyle = gunMeta.muzzleColor;
    ctx.globalAlpha = 0.65;
    for (const dist of [26, 33, 40]) {
      ctx.fillRect(Math.round(gun.ox + dx * dist), Math.round(gun.oy + dy * dist), 2, 2);
    }
    ctx.globalAlpha = 1;

    // 枪口火光
    if (g.muzzle > 0) {
      ctx.fillStyle = gunMeta.muzzleColor;
      ctx.beginPath();
      ctx.arc(gun.mx, gun.my, 5.2, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = "#ffffff";
      ctx.beginPath();
      ctx.arc(gun.mx, gun.my, 2.4, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  private drawWarnings(ctx: CanvasRenderingContext2D, g: GameView) {
    for (const w of g.warnings.items) {
      if (!w.active) continue;
      if (((g.frame / 4) | 0) % 2 === 0) continue;
      const wy = Math.max(24, Math.min(VIEW_H - 24, Math.round(w.y)));
      ctx.fillStyle = "#fb4934";
      ctx.fillRect(5, wy - 8, 13, 16);
      ctx.strokeStyle = "#fbf1c7";
      ctx.strokeRect(5.5, wy - 7.5, 12, 15);
      ctx.fillStyle = "#fbf1c7";
      ctx.fillRect(10, wy - 5, 3, 6);
      ctx.fillRect(10, wy + 3, 3, 2);
    }
  }
}
