# Changelog

## 2026-12-30
- **Desktop Client `v1.0.2` (MIT)**: Streamlined TweakCove into a pure, focused single-player trainer manager — removed the optional security guard, junk cleaner, and background tray worker to minimize antivirus false positives (zero `NtQueryInformationProcess`, `WinVerifyTrust`, or startup-registry API calls; exiting always closes cleanly with zero background process).
- **Windows File Metadata & Build Hygiene**: Embedded standard PE `VERSIONINFO` metadata (`CompanyName`, `ProductName`, `FileDescription`, `FileVersion`, `LegalCopyright`) and switched release builds to standard optimization settings (`opt-level = 2`, `lto = "thin"`).
- **Popular 20 Discovery View & Data-Driven Hotkeys**: Added an **Installed / Popular 20** toggle (automatically showing the latest 20 public SFW titles with lazy-loaded covers when no local games match). All hotkey badges and usage guides strictly reflect each trainer's own manifest `hotkey` field.
- **Anonymous Aggregate Stats**: Sends only a random per-install `client_id` (zero hardware/registry fingerprinting, zero background heartbeat threads) along with existing match/search requests for aggregate daily usage counts.
- **VirusTotal `0 / 67` Clean Scan**: Verified `TweakCove-v1.0.2.zip` (`138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259`) with zero detections across 67 engines ([Report](https://www.virustotal.com/gui/file/138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259)).

## 2026-12-29
- **Open-Source Desktop Client (MIT)**: Published the sanitized Rust desktop client source code (`./client/`) under the [MIT License](./LICENSE) for full transparency and independent security review.
- **RimWorld (`294100`, v1.0)**: Added standalone trainer for the December 2026 **RimWorld 1.7 engine update**. Requires zero Harmony or Steam Workshop dependencies, writes zero custom save data, and bundles 35 verified QoL and power options (enable once under Mods on the main menu).
- **777 HERO ~The One Who Defies Time~ (`5457010`, v1.0)**: Added lightweight single-file trainer with painless auto-battle, faster pace, luck boosts, and resource actions.
- **Summit's Wrong (`5672650`, v1.0)**: Added solo expedition relief trainer (stay warm, winch/climb boost, refuel & repair van, self-rescue, repel wildlife) with automatic co-op lock.
- **50 Trillion Grains Of Sand (`5589520`, v1.0)**: Added single-file excavation trainer (dig boosts, no sand sliding, free shop, free fly + return-to-camp) with automatic co-op lock.
- **Website Transparency Upgrade**: Launched `/security` and `/en/security`, plus public SHA-256 digests and VirusTotal lookup links on every public trainer detail page.

_Total public single-player titles listed: 25._
