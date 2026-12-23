# LAN profile examples

`SCHOOL-18-PC.json` is the bundled example LAN profile (also built into the
application as the default profile):

| Field | Value |
|---|---|
| Network | `192.168.10.0/24` |
| Gateway | `192.168.10.1` |
| Static range | `192.168.10.10` - `192.168.10.27` (18 PCs) |
| Reserved | `192.168.10.2`, `192.168.10.3` |
| DNS | `192.168.10.1`, `8.8.8.8` |
| Names | `SCHOOL-PC-01` ... `SCHOOL-PC-18` |

The live profile store is `C:\ProgramData\Nanaininai\profiles.json` (PascalCase
JSON, same format). Profiles are editable in the TUI **IP Planner** screen
(`e` edit, `n` new, `s` save, `x` delete). Drop additional `*.json` files here
as documentation-friendly copies of profiles you use; the application reads
only the profile store file and never writes into this directory.
