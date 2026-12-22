# Lupard

**گرگ نگهبان اینترنت تو**  
**Your internet, guarded.**

Lupard is a lightweight, professional per-app internet control tool. It lets you choose which installed or portable apps may use the internet, how fast each app may download and upload, and how much data each app may consume.

## Platforms

- **Lupard for Windows** — Rust engine/service with a native C#/WPF Persian RTL and English UI.
- **Lupard for Android** — planned after the Windows version stabilizes, with Kotlin/Jetpack Compose and a shared Rust core where practical.

## Planned capabilities

- Simple installed-app list with real app icons
- Easy portable-app addition, including drag-and-drop and running-process selection
- Automatic VPN and proxy detection
- Per-app allow, block, and ask-on-first-connection rules
- Separate download and upload speed limits
- Daily, weekly, and monthly data quotas
- Profiles, schedules, live usage, and history
- Fail-open emergency recovery so a crash does not permanently cut internet access
- No account, login, subscription, or cloud upload of app and usage data

## Status

Early development. The initial open-source audit is complete: Lupard will be built independently with a Rust service, a non-admin WPF UI, user-mode WFP for allow/block rules, and WinDivert for bounded per-app shaping. See the Persian specification in [`docs/specification.fa.md`](docs/specification.fa.md) and the audit decision in [`docs/audit-decision.fa.md`](docs/audit-decision.fa.md).

## License

No license has been selected yet. The license will be chosen after the open-source audit establishes which upstream code, if any, is reused and which license obligations apply. Until a license file is added, no permission is granted to copy, modify, or redistribute this code.
