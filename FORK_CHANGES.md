# Fork changes

This is a modified version of VISF by fxceless (https://github.com/fxceless/VISF),
licensed GPL-3.0-or-later like the original. Based on upstream commit `58a9ba5` (v0.1.19-wip).
Every changed spot in the code is marked `[fork change]`.

## 1. Keyboard positioning for pole and lap dances

`mods/intimacy/src/lib.rs`. During a pole dance or VIP lap dance, the Nudge keys
(default Numpad 4/6/8/2 move, 7/9 down/up, / and * rotate 15 degrees, 5 reset) move the dance.
Upstream only supported this on a controller.

## 2. VISE compatibility mode

Off unless you turn it on. With it off, VISF behaves exactly like upstream.

Files: `mods/intimacy/src/vise_compat.rs` (new), `mods/intimacy/src/undress.rs`,
`mods/intimacy/src/lib.rs`, `payload/src/lib.rs`, `tools/visf-vise-bridge/` (new).

What it does:
- Skips VISF's detour of the natives-lock release (`0x04D9DAB0`), which hangs the game with
  VISE (fxceless/VISF#11). VISE byte-checks and calls that function itself.
- `visf-vise-bridge.asi`, a VISE plugin, runs VISF's script-thread work from VISE's script
  tick instead.

Install:
1. Put `bbc_mods.dll` in VODKA's `mods\` folder (VISF self-starts; VISE keeps `xinput1_4.dll`).
2. Put `visf-vise-bridge.asi` in VISE's `plugins\` folder.
3. Create an empty file named `visf-vise-compat.txt` in the game folder, beside `intimacy-keys.ini`.

Log lines to look for in `logs\visf.log` (in the game folder):
- `VISE compatibility mode ON`
- `skipped hook RVA_UNLOCK`
- `bridge connected (first tick from VISE)`
- `script handler present on VISE tick = true` (if `false`, dances and club effects won't start)
