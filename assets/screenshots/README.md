# Screenshots

No genuine application screenshots are available yet.

The TUI is implemented and its rendering is covered by automated tests with
ratatui's `TestBackend`, but it has not been run on a real Windows terminal in
this repository's development environment. Screenshots are therefore not
included, and no mockups are substituted for real captures.

Planned screenshots (to be added after the Rust TUI is verified on Windows 10/11):

| File | Screen |
|---|---|
| `dashboard.png` | Dashboard |
| `network.png` | Network Configuration |
| `diagnostics.png` | Diagnostics |
| `discovery.png` | Discovery |
| `planner.png` | IP Planner |
| `firewall.png` | Firewall |
| `smb.png` | SMB / Shares |

Capture rules:

- Use the release `lanagent.exe` running on a real Windows 10/11 machine.
- Do not edit values or create mockups; capture what the application shows.
- Hide computer names, IP addresses or share names that must not be public.
- Use a terminal with a dark theme at a fixed size (recommended 120 x 36).
