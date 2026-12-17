# 游戏素材登记表

仓库内游戏素材全部来自项目定制 16-bit 主题资产与开源 CC0 素材包。

| 子目录 | 文件 | 来源 / 原始路径 | 许可证 | 用途 |
| --- | --- | --- | --- | --- |
| `themes/a/` | `hero.png`、`hero-run.png`、`hero-jump.png`、`gun.png`、`moon.png`、`cloud-1..2.png`、`sky.png`、`roof.png` | 项目定制 16-bit 军武夜战主题（默认） | 项目自有 | 魂斗罗风主角（含 6 帧跑步与跳跃）、脉冲机枪、冷银满月、夜云、探照灯夜空、水塔水泥屋顶 |
| `themes/b/` | `hero.png`、`hero-run.png`、`hero-jump.png`、`gun.png`、`moon.png`、`cloud-1..2.png`、`sky.png`、`roof.png` | 项目定制 16-bit 新东京赛博主题 | 项目自有 | 赛博特工（含 6 帧跑步与跳跃）、光轨步枪、紫青晕轮满月、霓虹夜云、洋红星夜、全息霓虹屋顶 |
| `themes/c/` | `hero.png`、`hero-run.png`、`hero-jump.png`、`gun.png`、`moon.png`、`cloud-1..2.png`、`sky.png`、`roof.png` | 项目定制 16-bit 红月哥特主题 | 项目自有 | 风衣猎人（含 6 帧跑步与跳跃）、双管连发步枪、绯红血月、红边风暴云、暗红星夜、哥特石砌屋顶 |
| `themes/d/` | `hero.png`、`hero-run.png`、`hero-jump.png`、`gun.png`、`moon.png`、`cloud-1..2.png`、`sky.png`、`roof.png` | 项目定制 16-bit 重工机甲主题 | 项目自有 | 动力装甲战士（含 6 帧跑步与跳跃）、六管加特林、琥珀金月、工业云雾、炼油塔星夜、重钢工厂屋顶 |
| `themes/e/` | `hero.png`、`hero-run.png`、`hero-jump.png`、`gun.png`、`moon.png`、`cloud-1..2.png`、`sky.png`、`roof.png` | 项目定制 16-bit 怀旧动漫主题 | 项目自有 | 棒球夹克少年（含 6 帧跑步与跳跃）、科幻冲锋枪、奶油满月、晚霞夜云、深蓝渐紫星夜、日式公寓天台 |
| `warped-city/` | `bg/`、`enemies/`、`vfx/`、`world/`、`props/`、`player/` | Ansimuz《Warped City》 | CC0 | 赛博主题双层城市楼群剪影、四类多帧敌人（炮塔/无人机/空降车/警车）、3 帧能量弹、4 帧命中波纹、6 帧爆炸动画 |
| `custom-sky/` | `moon.png`、`cloud-1..3.png` | 项目定制像素天空素材 | 项目自有 | 备用像素月亮与夜云素材 |
| `kenney/` | `tiles/`、`blocks/`、`bullets/` | Kenney Pixel Platformer / Shmup | CC0 | 预留基础像素素材 |

## 用户自定义资源（不进仓库，运行时自动加载并像素化）

放进应用数据目录 `game/`（状态页「摸鱼工具」里的「游戏资源目录」直达），探测逻辑集中在 `src-tauri/src/commands.rs` 与 `src/game/assets.ts`：

- 背景音乐：`game/bgm.mp3`、`game/bgm.m4a` 或 `game/bgm.wav`（按此顺序取第一个存在的文件）。没有文件则保持静音，不报错。
- 自定义夜景背景：`game/bg.png`、`game/bg.jpg`、`game/bg.jpeg` 或 `game/bg.webp`。加载时自动等比降采样并量化色阶为像素风夜色背景。
- 主角各状态图：`game/hero/hero-idle.png`、`hero-run.png`、`hero-jump.png`、`hero-shoot.png`、`hero-hurt.png`。放入后优先覆盖当前所选主题的主角精灵。
