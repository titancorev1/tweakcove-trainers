# TweakCove — Public Trainer Index & SHA-256 Checksums

> Lightweight (~1.7 MB) portable Windows utility for **offline single-player Steam trainers**. Free core features, zero ads, no forced login, clean one-click uninstall, and bilingual EN / 中文 in-game overlays.

**Official Website:** [www.tweakcove.com/en/](https://www.tweakcove.com/en/) · [中文官网](https://www.tweakcove.com/) · [Security & Verification](https://www.tweakcove.com/en/security) · [Full Catalog](https://www.tweakcove.com/en/trainers)

This public repository serves as both the **MIT-licensed open-source desktop client** (`./client/`) and a **transparent verification hub** for players and researchers: every publicly listed single-player trainer includes its version, hotkey, feature summary, official SHA-256 digests, and direct VirusTotal lookup links.

## Open-Source Desktop Client (MIT License)

The sanitized Windows desktop manager source code is available right here in [`./client/`](./client/) under the [MIT License](./LICENSE).

### Latest Release — `v1.0.2` (VirusTotal `0 / 67` Clean)

- **Download**: [GitHub Releases (`v1.0.2`)](https://github.com/titancorev1/tweakcove-trainers/releases/tag/v1.0.2) · [Official Website](https://www.tweakcove.com/api/public_dl.php)
- **`TweakCove-v1.0.2.zip`** (`702,123` bytes / `685.67 KB`):
  - SHA-256: `138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259`
  - VirusTotal (`0 / 67`): [Inspect Report](https://www.virustotal.com/gui/file/138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259)
- **`TweakCove.exe`** (`1,796,608` bytes / `1.71 MB` inside zip):
  - SHA-256: `03ff9465d684f5ba61419747170c3c571a2faa923713c0b22c1707d6b3ef2a1b`
  - VirusTotal: [Lookup Digest](https://www.virustotal.com/gui/file/03ff9465d684f5ba61419747170c3c571a2faa923713c0b22c1707d6b3ef2a1b)

![VirusTotal 0/67 Clean Result for TweakCove-v1.0.2.zip](./assets/vt-v1.0.2.png)

- **Stack**: Native Rust (`tao` + `wry` / Windows WebView2 + `windows-sys`) — zero heavy Chromium bundling, ~1.7 MB portable `.exe` with full Windows version metadata
- **Transparency**: Anyone can audit how TweakCove locates Steam games, downloads trainer packages, verifies SHA-256 checksums, backs up replaced files, and performs clean one-click uninstalls — no background tray, no startup registry reads, no hardware fingerprinting
- **Build from source** (Windows MSVC + Rust toolchain):
  ```powershell
  cd client
  cargo build --release
  ```
- **Scope note**: Only the desktop client source code is open-sourced under MIT. Individual trainer payloads are tracked via SHA-256 digests and VirusTotal lookup links in [CHECKSUMS.md](./CHECKSUMS.md).

## Why TweakCove?

| Aspect | TweakCove | Typical Heavy Trainer Apps |
|---|---|---|
| **App Size** | ~1.7 MB portable EXE | 50–300 MB installer |
| **Login & Ads** | No forced login · Zero ads | Often requires account or paid queue |
| **Background Process** | Exits completely on close | Often stays in tray / startup |
| **Game Files** | Zero overwrites on original `.exe` / archives | Varies |
| **Checksums** | Public SHA-256 & VirusTotal links | Rarely published per file |
| **Design Philosophy** | Restrained **Casual & QoL** tab + separate **Power Cheats** | Often mixes extreme cheats |
| **Multiplayer Safety** | Strictly single-player; auto-locks in optional co-op | Varies |

## Public Single-Player Trainers (25 Titles)

| Game | AppID | Version | Hotkey | Highlights | Checksum |
|---|---:|---|---|---|---|
| [Summit's Wrong](https://www.tweakcove.com/en/trainer/5672650-summits-wrong) | `5672650` | `v1.0` | `F9 / Insert` | Stay Warm, Winch & Climb Boost, Refuel & Repair Van, Self-Rescue & Tow | [SHA-256](https://www.virustotal.com/gui/file/e7069d47a06c8410033a29a636de78a2f99d31935b28194b7e2e6ed058b1a735) |
| [50 Trillion Grains Of Sand](https://www.tweakcove.com/en/trainer/5589520-50-trillion-grains-of-sand) | `5589520` | `v1.0` | `F9 / Insert` | 2x Dig & Super Dig, No Slide & Speed, Scarabs & Rubies, Free Shop Upgrades | [SHA-256](https://www.virustotal.com/gui/file/208b31efc5ceab8a33013af9488e3952b201359e0881b95e3c343e9aa1caa814) |
| [777 HERO ~The One Who Defies Time~](https://www.tweakcove.com/en/trainer/5457010-777-hero-the-one-who-defies-time) | `5457010` | `v1.0` | `F9 / Insert` | Painless Auto-Battle, Free Ball Shots, Faster Game Pace, Luck & Damage Boost | [SHA-256](https://www.virustotal.com/gui/file/afe7d58bf6599215f7e1f0283babb50bb7100965116b38b4c98067d716fdceac) |
| [Dressmaker](https://www.tweakcove.com/en/trainer/4019220-dressmaker) | `4019220` | `v1.0` | `F9 / Insert` | Smart Auto Gown, Couture Presets, Sewing Assists, Auto Measure & Cut | [SHA-256](https://www.virustotal.com/gui/file/bf17c24b67f2ddee509ab8969d1a73cbeab1adf2b8f75da09d46a3d5b0732ef4) |
| [Hades II](https://www.tweakcove.com/en/trainer/1145350-hades-ii) | `1145350` | `v1.0` | `F9 / Insert` | 2x Gold & Meta, Passive Magick, Instant Garden, Infinite Rerolls | [SHA-256](https://www.virustotal.com/gui/file/8e99a15ae5d9cee07b183c5900894d5711f1cfecb20a59328e24628e5515b4f1) |
| [Hollow Knight: Silksong](https://www.tweakcove.com/en/trainer/1030300-hollow-knight-silksong) | `1030300` | `v1.0` | `F9 / Insert` | Free Compass, 2x Rosaries/Shards, Free Bench Refill, Keep Rosaries | [SHA-256](https://www.virustotal.com/gui/file/1a93217b032b38709c734cb1866b05baa75cf900bdbab14f2bdb88c9f96b5dc6) |
| [Hollow Knight](https://www.tweakcove.com/en/trainer/367520-hollow-knight) | `367520` | `v1.0` | `F9 / Insert` | Free Compass, 2x Geo Gain, Keep Geo on Death, Extra +2 Notches | [SHA-256](https://www.virustotal.com/gui/file/c5244319bd88d637fdc912e08bf047ada65a43f860887d354ae3138f5b5242ff) |
| [RimWorld](https://www.tweakcove.com/en/trainer/294100-rimworld) | `294100` | `v1.0` | `Insert / F9` | Essential QoL Suite, Allow & Clean All, Power & Speed, Instant Build & Tech | [SHA-256](https://www.virustotal.com/gui/file/c2ddf72751683e529c0390ae39cfcd2430e841bc8c49befaf350fa122926e249) |
| [GEARSMITH](https://www.tweakcove.com/en/trainer/5467120-gearsmith) | `5467120` | `v1.0` | `F9 / Insert` | Local Solo Only, No Shatter Guard, 2x Loot Gains, 100% Ashen Enhance | [SHA-256](https://www.virustotal.com/gui/file/1240c076b43793f54de557d5ed85ea51ab72d78eb37ab63b2c71f6754e5384f7) |
| [Probably Stolen](https://www.tweakcove.com/en/trainer/4348910-probably-stolen) | `4348910` | `v1.0` | `F9 / Insert` | Half Rent Pressure, 2x Scavenge & Heat Decay, 2x Machines & Power, 2x Rep & Wild Favor | [SHA-256](https://www.virustotal.com/gui/file/6a31fd883b601bcab73785f31e890ddbb9a849d5600f8069d5f51b4fcd827d69) |
| [Survival Log](https://www.tweakcove.com/en/trainer/4164790-survival-log) | `4164790` | `v1.0` | `F9 / Insert` | 2x Carry & Storage, 2x Shelf Life & XP, 50% Slower Drain, Home Chore Orders | [SHA-256](https://www.virustotal.com/gui/file/4e8e94795dd84c0062218f52ed50a695b5c7b2b3479a1facc8aedb98a14e6bbf) |
| [Bō: Path of the Teal Lotus](https://www.tweakcove.com/en/trainer/1614440-b-path-of-the-teal-lotus) | `1614440` | `v1.0` | `F9 / Insert` | Reveal Full Map, Travel Speed 1.5x, Invincibility, Infinite Tea | [SHA-256](https://www.virustotal.com/gui/file/bc4870b99a92a7216f87b5cc28eea7377543cf96d629bfa560d93010219069cc) |
| [Defilade](https://www.tweakcove.com/en/trainer/5246700-defilade) | `5246700` | `v1.0` | `F9 / Insert` | Local Solo Only, Reveal Fog of War, 2x Income & Build, Ally God Mode | [SHA-256](https://www.virustotal.com/gui/file/539436da4c3b7e40f2fc00ebfd9c58ce0373e91915b3b052577605bee67ddb35) |
| [Demon Lord: Just a Block](https://www.tweakcove.com/en/trainer/3720420-demon-lord-just-a-block) | `3720420` | `v1.0` | `F9 / Insert` | Remove Stat Caps, Attack Warnings, Safe 2x Speed, God & 1-Hit Kill | [SHA-256](https://www.virustotal.com/gui/file/24d46162c93f29979c884d67b1fcf093fff2b5fba16d2462704931a023bcd1ac) |
| [Professor Layton and the New World of Steam](https://www.tweakcove.com/en/trainer/3384600-professor-layton-and-the-new-world-of-steam) | `3384600` | `v1.0` | `F9 / Insert` | Keep Hint Coins, Safe Game Speed, Coin & Point Add, Max Coins & Pts | [SHA-256](https://www.virustotal.com/gui/file/746006ba63f6b3cb0ba02db09028db7da273c26ae13b4a0fea10a6c1d1b7be08) |
| [Cult of the Lamb](https://www.tweakcove.com/en/trainer/1313140-cult-of-the-lamb) | `1313140` | `v1.0` | `F9 / Insert` | Local Co-op Ready, 2x Gather & Build, Double Meals, 2x Lifespan | [SHA-256](https://www.virustotal.com/gui/file/f67fcdadd066227d995a4b355e3253b4fc2746d81065e37fa12a8db90ebbfc7b) |
| [PUKEY GODDESS SHOT TRICK](https://www.tweakcove.com/en/trainer/4150720-pukey-goddess-shot-trick) | `4150720` | `v1.1` | `F9` | Glass X-Ray HUD, Always Win Coin Flip, Never Get Drunk, Infinite TP | [SHA-256](https://www.virustotal.com/gui/file/7fb4d8be6fa8811a30efb02747e0d9ea8529170ee275722bb708724d7b9de28f) |
| [Witch's Apocalyptic Journey](https://www.tweakcove.com/en/trainer/3709430-witchs-apocalyptic-journey) | `3709430` | `v1.0` | `F9` | God Mode & Energy, Shield & Card Draw, Instant Battle Win, Gold & Crystals | [SHA-256](https://www.virustotal.com/gui/file/452c66e6288423ad5ae35f2a147a0059354a56668bd7264773f122bb48f2416f) |
| [Well Dweller](https://www.tweakcove.com/en/trainer/3699590-well-dweller) | `3699590` | `v2.0` | `F9` | Jump & Move Boost, Infinite Wall Climb, God Mode & Oil, Damage Multiplier | [SHA-256](https://www.virustotal.com/gui/file/0df6cd11c80bb09bc538ce1e092fefd3a0f4d521d72626b23911c6f27e0339e2) |
| [Outworld Station](https://www.tweakcove.com/en/trainer/3242950-outworld-station) | `3242950` | `v1.0` | `F9` | Add All Materials, Free Building, Invincible Drones, Reveal Full Map | [SHA-256](https://www.virustotal.com/gui/file/2bd8c2336a3b7f4bafe0a6ebe10d654f69536fbf176b7e43ba260081ebb8dfd7) |
| [Magical Girl Witch Trials](https://www.tweakcove.com/en/trainer/3101040-magical-girl-witch-trials) | `3101040` | `v1.0` | `F9` | Freeze Trial Timer, Key Choice Hints, Force Skip Text, Game Speed | [SHA-256](https://www.virustotal.com/gui/file/ca0481016a2e39420ebb56db57743d1ad651a2910fd296c12a341d3939bd2faa) |
| [Onimusha: Way of the Sword](https://www.tweakcove.com/en/trainer/2638890-onimusha-way-of-the-sword) | `2638890` | `v1.0` | `F9` | Easier Issen Parry, Soul Gain & Range, 360° Soul Absorb, God Mode | [SHA-256](https://www.virustotal.com/gui/file/9ef410669167f109a2eac41903fd51b3e3fc9dee5ee62a92070940fcaf75e2d1) |
| [Yao-Guai Hunter](https://www.tweakcove.com/en/trainer/1915510-yao-guai-hunter) | `1915510` | `v1.0` | `F9` | Battle Speed, Spirit Stone Boost, Extra Mana & Draw, God Mode | [SHA-256](https://www.virustotal.com/gui/file/c5c185407a657125c000f86cfdb7b05e33e393be13b0a9f1a50b52fe49eb471e) |
| [Farthest Frontier](https://www.tweakcove.com/en/trainer/1044720-farthest-frontier) | `1044720` | `v1.0` | `F9` | Instant Build, 2x Carry Weight, Resource Refill, Reveal Full Map | [SHA-256](https://www.virustotal.com/gui/file/2a1ba97351f71df5ab7c8fbb8bc511f2c93cfc7dbc34da8144fd57580049de10) |
| [Kingdom Two Crowns](https://www.tweakcove.com/en/trainer/701160-kingdom-two-crowns) | `701160` | `v1.0` | `F9` | 2x Coin Pouch, Mount Speed, Infinite Coins, God Mode | [SHA-256](https://www.virustotal.com/gui/file/d11ea265e5b7d2aad22484eadf5ebb124d8720563d223bb8c6d5fdf590dbcc4f) |

## Documentation
- [`./client/`](./client/) — Open-source TweakCove Windows desktop client source (Rust, MIT License)
- [LICENSE](./LICENSE) — MIT License covering the desktop client source code
- [CHECKSUMS.md](./CHECKSUMS.md) — Complete SHA-256 digests for every package and payload file
- [SECURITY.md](./SECURITY.md) — Safety commitments, co-op locking, and false-positive notes
- [CHANGELOG.md](./CHANGELOG.md) — Recent releases and engine update notes (including RimWorld 1.7)
- [README_ZH.md](./README_ZH.md) — 简体中文说明与公开修改器清单

_Last synced: 2026-12-29 · Scope: strictly offline single-player games only._
