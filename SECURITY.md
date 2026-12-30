# Security & Verification Policy

TweakCove is designed to stay clean, restrained, and independently verifiable for single-player PC gamers.

## Hard Commitments
1. **No Original Game File Overwrites**: Original `.exe` binaries and core archives are never modified. Closing the game and uninstalling cleanly removes added files without touching save data.
2. **Offline Single-Player Only**: Competitive online and market-economy games are excluded. Titles with optional co-op automatically detect active multiplayer sessions and lock/restore original values.
3. **Zero Bloat, Zero Ads, No Forced Login**: The portable Windows manager (~1.7 MB, built with standard Windows `VERSIONINFO` metadata) exits completely when closed and never installs persistent background services, tray workers, or startup entries.
4. **Open-Source Desktop Client (MIT)**: The sanitized Rust desktop client source code (`v1.0.2`) is published in [`./client/`](./client/) under the [MIT License](./LICENSE), so anyone can audit how downloads, SHA-256 checks, backups, and uninstalls work — and confirm zero hardware fingerprinting, zero background heartbeat threads, and zero hidden API calls.
5. **Public Integrity Verification**: Full SHA-256 digests and direct VirusTotal lookup links are published on both [www.tweakcove.com/en/security](https://www.tweakcove.com/en/security) and [CHECKSUMS.md](./CHECKSUMS.md).

## Latest Desktop Client Digest (`v1.0.2` — VirusTotal `0 / 67`)
- `TweakCove-v1.0.2.zip`: `138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259` ([VirusTotal Report](https://www.virustotal.com/gui/file/138742ccdd8604c57271fa03ffb3a913f5d5c960945158dd9ccf058f5c471259))
- `TweakCove.exe`: `03ff9465d684f5ba61419747170c3c571a2faa923713c0b22c1707d6b3ef2a1b` ([VirusTotal Lookup](https://www.virustotal.com/gui/file/03ff9465d684f5ba61419747170c3c571a2faa923713c0b22c1707d6b3ef2a1b))

![VirusTotal 0/67 Clean Result for TweakCove-v1.0.2.zip](./assets/vt-v1.0.2.png)

## Why Heuristic Antivirus Warnings Occasionally Happen
Game overlay helpers load alongside a running game process to provide in-game hotkeys and QoL toggles. Some heuristic scanners flag this pattern generically even for completely benign single-player tools. Always verify file digests against `CHECKSUMS.md` and download only from the official domain `https://www.tweakcove.com`.

## Reporting Issues or Requesting Games
- Submit a single-player game request: [www.tweakcove.com/en/trainers](https://www.tweakcove.com/en/trainers)
- Full security overview: [www.tweakcove.com/en/security](https://www.tweakcove.com/en/security)
- Machine-readable AI index: [www.tweakcove.com/llms.txt](https://www.tweakcove.com/llms.txt)
