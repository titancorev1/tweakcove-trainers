# TweakCove — 公开单机修改器索引与 SHA-256 校验库

> 仅约 **1.7 MB** 的轻量绿色 Windows 单机修改器管理工具：自动识别本机 Steam 游戏、一键安装更新、内置中英双语封面面板、免登录零广告、关闭彻底退出、卸载一键还原。

**官方网址：** [中文官网](https://www.tweakcove.com/) · [English Site](https://www.tweakcove.com/en/) · [安全说明](https://www.tweakcove.com/security) · [全部修改器库](https://www.tweakcove.com/trainers)

## 桌面客户端开源（MIT 协议）

本仓库同时公开了脱敏后的 TweakCove Windows 桌面客户端源码，位于 [`./client/`](./client/) 目录，采用 [MIT 开源协议](./LICENSE)。

### 最新版本 `v1.0.2`（VirusTotal `0 / 67` 全绿零报毒）

- **下载地址**：[GitHub Releases (`v1.0.2`)](https://github.com/titancorev1/tweakcove-trainers/releases/tag/v1.0.2) · [官网直下](https://www.tweakcove.com/api/public_dl.php)
- **`TweakCove-v1.0.2.zip`**（`702,123` 字节 / `685.67 KB`）：
  - SHA-256：`138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259`
  - VirusTotal 查验（`0 / 67` 全绿）：[查看检测报告](https://www.virustotal.com/gui/file/138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259)
- **`TweakCove.exe`**（压缩包内主程序，`1,796,608` 字节 / `1.71 MB`）：
  - SHA-256：`03ff9465d684f5ba61419747170c3c571a2faa923713c0b22c1707d6b3ef2a1b`
  - VirusTotal 查验：[查看校验页](https://www.virustotal.com/gui/file/03ff9465d684f5ba61419747170c3c571a2faa923713c0b22c1707d6b3ef2a1b)

![TweakCove-v1.0.2.zip VirusTotal 0/67 全绿检测截图](./assets/vt-v1.0.2.png)

- **技术架构**：原生 Rust（`tao` + `wry` / 系统 WebView2 + `windows-sys`），不捆绑臃肿浏览器内核，生成约 1.7 MB 的绿色单文件（含完整 Windows 文件版本信息）
- **透明可审计**：任何人都可以审查客户端如何识别 Steam 目录、下载校验修改器 SHA-256、备份与一键还原卸载，确认无后台驻留、无开机项读取、无硬件指纹采集、无广告（仅随正常请求附带纯随机匿名编号用于聚合日活与搜索统计）
- **自行编译**（需 Windows MSVC 与 Rust 环境）：
  ```powershell
  cd client
  cargo build --release
  ```
- **开源范围说明**：MIT 协议仅覆盖桌面客户端源码；各款修改器本体提供完整 SHA-256 指纹与 VirusTotal 查验直链，详见 [CHECKSUMS.md](./CHECKSUMS.md)。

## 已公开全年龄单机修改器（共 25 款）

| 游戏 | AppID | 版本 | 热键 | 核心亮点 | 校验 |
|---|---:|---|---|---|---|
| [Summit's Wrong](https://www.tweakcove.com/trainer/5672650-summits-wrong) | `5672650` | `v1.0` | `F9 / Insert` | 体温恒暖防冻、省力绞盘爬坡、一键加油修车、破雪起身脱困 | [SHA-256](https://www.virustotal.com/gui/file/e7069d47a06c8410033a29a636de78a2f99d31935b28194b7e2e6ed058b1a735) |
| [50 万亿粒沙](https://www.tweakcove.com/trainer/5589520-50-trillion-grains-of-sand) | `5589520` | `v1.0` | `F9 / Insert` | 挖掘容量效率翻倍、沙坡防滑与提速、圣甲虫币与红宝石、商店免费购物 | [SHA-256](https://www.virustotal.com/gui/file/208b31efc5ceab8a33013af9488e3952b201359e0881b95e3c343e9aa1caa814) |
| [777勇者 ～逆时之人～](https://www.tweakcove.com/trainer/5457010-777-hero-the-one-who-defies-time) | `5457010` | `v1.0` | `F9 / Insert` | 无痛自动挂机、免耗灵魂发珠、节奏流畅提速、爆率与伤害增强 | [SHA-256](https://www.virustotal.com/gui/file/afe7d58bf6599215f7e1f0283babb50bb7100965116b38b4c98067d716fdceac) |
| [针影裁梦](https://www.tweakcove.com/trainer/4019220-dressmaker) | `4019220` | `v1.0` | `F9 / Insert` | 智能按单成衣、多套高定预设、缝纫容错辅助、自动量体裁布 | [SHA-256](https://www.virustotal.com/gui/file/bf17c24b67f2ddee509ab8969d1a73cbeab1adf2b8f75da09d46a3d5b0732ef4) |
| [黑帝斯 2](https://www.tweakcove.com/trainer/1145350-hades-ii) | `1145350` | `v1.0` | `F9 / Insert` | 局内外资源 2x、法力自然回复、药圃瞬间成熟、无限重随骰子 | [SHA-256](https://www.virustotal.com/gui/file/8e99a15ae5d9cee07b183c5900894d5711f1cfecb20a59328e24628e5515b4f1) |
| [空洞骑士：丝之歌](https://www.tweakcove.com/trainer/1030300-hollow-knight-silksong) | `1030300` | `v1.0` | `F9 / Insert` | 常驻指南针、念珠碎片 2x、长椅免费补工具、死亡不丢念珠 | [SHA-256](https://www.virustotal.com/gui/file/1a93217b032b38709c734cb1866b05baa75cf900bdbab14f2bdb88c9f96b5dc6) |
| [空洞骑士](https://www.tweakcove.com/trainer/367520-hollow-knight) | `367520` | `v1.0` | `F9 / Insert` | 常驻指南针、吉欧 2 倍获取、死亡不丢吉欧、护符槽 +2 扩展 | [SHA-256](https://www.virustotal.com/gui/file/c5244319bd88d637fdc912e08bf047ada65a43f860887d354ae3138f5b5242ff) |
| [边缘世界](https://www.tweakcove.com/trainer/294100-rimworld) | `294100` | `v1.0` | `Insert / F9` | 痛点护肝合集、一键解禁清洁、无限电力倍速、瞬建秒研治愈 | [SHA-256](https://www.virustotal.com/gui/file/c2ddf72751683e529c0390ae39cfcd2430e841bc8c49befaf350fa122926e249) |
| [装备大师](https://www.tweakcove.com/trainer/5467120-gearsmith) | `5467120` | `v1.0` | `F9 / Insert` | 仅限本地单人、强化不碎保护、掉落获取 2x、灰烬强化必成 | [SHA-256](https://www.virustotal.com/gui/file/1240c076b43793f54de557d5ed85ea51ab72d78eb37ab63b2c71f6754e5384f7) |
| [深空当铺：可能是偷的](https://www.tweakcove.com/trainer/4348910-probably-stolen) | `4348910` | `v1.0` | `F9 / Insert` | 房租压力减半、拾荒与消热 2x、机器与电池 2x、声望恩情 2x | [SHA-256](https://www.virustotal.com/gui/file/6a31fd883b601bcab73785f31e890ddbb9a849d5600f8069d5f51b4fcd827d69) |
| [生存日志](https://www.tweakcove.com/trainer/4164790-survival-log) | `4164790` | `v1.0` | `F9 / Insert` | 负重与仓储 2x、保鲜与经验 2x、消耗与耗电减半、一键排活家务 | [SHA-256](https://www.virustotal.com/gui/file/4e8e94795dd84c0062218f52ed50a695b5c7b2b3479a1facc8aedb98a14e6bbf) |
| [波与月夜之青莲](https://www.tweakcove.com/trainer/1614440-b-path-of-the-teal-lotus) | `1614440` | `v1.0` | `F9 / Insert` | 显示全地图、跑图加速 1.5x、无敌锁血、无限茶水 | [SHA-256](https://www.virustotal.com/gui/file/bc4870b99a92a7216f87b5cc28eea7377543cf96d629bfa560d93010219069cc) |
| [Defilade](https://www.tweakcove.com/trainer/5246700-defilade) | `5246700` | `v1.0` | `F9 / Insert` | 仅限本地单人、战争迷雾全开、补给造兵 2x、我方全员无敌 | [SHA-256](https://www.virustotal.com/gui/file/539436da4c3b7e40f2fc00ebfd9c58ce0373e91915b3b052577605bee67ddb35) |
| [卡片魔王：只剩个头！](https://www.tweakcove.com/trainer/3720420-demon-lord-just-a-block) | `3720420` | `v1.0` | `F9 / Insert` | 解除成长上限、攻击预警显示、安全 2x 倍速、无敌一击秒杀 | [SHA-256](https://www.virustotal.com/gui/file/24d46162c93f29979c884d67b1fcf093fff2b5fba16d2462704931a023bcd1ac) |
| [雷顿教授与蒸汽新世界](https://www.tweakcove.com/trainer/3384600-professor-layton-and-the-new-world-of-steam) | `3384600` | `v1.0` | `F9 / Insert` | 提示硬币不减、安全游戏倍速、硬币点数补给、一键满币满点 | [SHA-256](https://www.virustotal.com/gui/file/746006ba63f6b3cb0ba02db09028db7da273c26ae13b4a0fea10a6c1d1b7be08) |
| [咩咩启示录](https://www.tweakcove.com/trainer/1313140-cult-of-the-lamb) | `1313140` | `v1.0` | `F9 / Insert` | 本地双人全局、采集建造 2x、做饭出双份、教徒寿命 2x | [SHA-256](https://www.virustotal.com/gui/file/f67fcdadd066227d995a4b355e3253b4fc2746d81065e37fa12a8db90ebbfc7b) |
| [酒鬼女神的酒诡](https://www.tweakcove.com/trainer/4150720-pukey-goddess-shot-trick) | `4150720` | `v1.1` | `F9` | 悬浮透视酒杯、抛硬币必赢、千杯不倒、无限技巧点 | [SHA-256](https://www.virustotal.com/gui/file/7fb4d8be6fa8811a30efb02747e0d9ea8529170ee275722bb708724d7b9de28f) |
| [魔女终末旅途](https://www.tweakcove.com/trainer/3709430-witchs-apocalyptic-journey) | `3709430` | `v1.0` | `F9` | 锁血与无限能量、叠盾与抽牌、战斗一键胜利、金币真理水晶 | [SHA-256](https://www.virustotal.com/gui/file/452c66e6288423ad5ae35f2a147a0059354a56668bd7264773f122bb48f2416f) |
| [黯井微光](https://www.tweakcove.com/trainer/3699590-well-dweller) | `3699590` | `v2.0` | `F9` | 跳跃移速微调、无限攀墙耐力、无敌与无限油瓶、高额攻击倍率 | [SHA-256](https://www.virustotal.com/gui/file/0df6cd11c80bb09bc538ce1e092fefd3a0f4d521d72626b23911c6f27e0339e2) |
| [异星空间站](https://www.tweakcove.com/trainer/3242950-outworld-station) | `3242950` | `v1.0` | `F9` | 全材料发放、自由免材建造、无人机无敌、驱散战争迷雾 | [SHA-256](https://www.virustotal.com/gui/file/2bd8c2336a3b7f4bafe0a6ebe10d654f69536fbf176b7e43ba260081ebb8dfd7) |
| [魔法少女的魔女审判](https://www.tweakcove.com/trainer/3101040-magical-girl-witch-trials) | `3101040` | `v1.0` | `F9` | 审判倒计时冻结、关键选项提示、强制全局快进、全局游戏倍速 | [SHA-256](https://www.virustotal.com/gui/file/ca0481016a2e39420ebb56db57743d1ad651a2910fd296c12a341d3939bd2faa) |
| [鬼武者：剑之道](https://www.tweakcove.com/trainer/2638890-onimusha-way-of-the-sword) | `2638890` | `v1.0` | `F9` | 一闪窗口放宽、吸魂倍率范围、360°吸魂、无敌模式 | [SHA-256](https://www.virustotal.com/gui/file/9ef410669167f109a2eac41903fd51b3e3fc9dee5ee62a92070940fcaf75e2d1) |
| [降妖散记](https://www.tweakcove.com/trainer/1915510-yao-guai-hunter) | `1915510` | `v1.0` | `F9` | 战斗倍速、灵石掉率倍率、额外灵力抽牌、无敌锁血 | [SHA-256](https://www.virustotal.com/gui/file/c5c185407a657125c000f86cfdb7b05e33e393be13b0a9f1a50b52fe49eb471e) |
| [最远的边陲](https://www.tweakcove.com/trainer/1044720-farthest-frontier) | `1044720` | `v1.0` | `F9` | 建筑1秒造好、携带量翻倍、建材食物补给、全图驱散迷雾 | [SHA-256](https://www.virustotal.com/gui/file/2a1ba97351f71df5ab7c8fbb8bc511f2c93cfc7dbc34da8144fd57580049de10) |
| [王国：两位君主](https://www.tweakcove.com/trainer/701160-kingdom-two-crowns) | `701160` | `v1.0` | `F9` | 钱袋翻倍、坐骑加速、无限金币、君主无敌 | [SHA-256](https://www.virustotal.com/gui/file/d11ea265e5b7d2aad22484eadf5ebb124d8720563d223bb8c6d5fdf590dbcc4f) |

## 更多文档
- [`./client/`](./client/) — TweakCove Windows 桌面客户端脱敏源码（Rust，MIT 协议）
- [LICENSE](./LICENSE) — MIT 开源协议文本
- [CHECKSUMS.md](./CHECKSUMS.md) — 全部公开包的完整 SHA-256 校验值与 VirusTotal 查验直链
- [SECURITY.md](./SECURITY.md) — 安全承诺、工作原理与误报说明
- [CHANGELOG.md](./CHANGELOG.md) — 近期更新日志

_同步日期：2026-12-29 · 仅收录离线单机全年龄公开作品。_
