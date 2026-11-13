# BUG — Segfault di X11 fallback (Pop!_OS, Wayland session)

Dilaporkan rezz 2026-11-13 ~23:52 WIB. Commit 2406e26 (M1).

## Repro
```
rezz@pop-os:~/game-engine$ env -u WAYLAND_DISPLAY cargo run --release
    Finished `release` profile [optimized] target(s) in 0.06s
     Running `target/release/nodus`
[Nodus Engine] Starting native Linux game engine...
[Nodus Engine] Mode: Window
[Nodus Engine] SceneTree initialized successfully.
[Nodus Engine] Tree structure:
  - NodeId(1) @ (0.0, 0.0)
  ... (9 node)
Segmentation fault (core dumped)
```

## Fakta
- Crash terjadi SETELAH SceneTree init, saat/sesaat sebelum window muncul (tidak ada window sama sekali).
- Jalur Wayland (default, tanpa env): window muncul, render 59 FPS, tapi error keymap ("Compositor sent an unterminated keymap") dan keyboard kemungkinan mati.
- Jalur X11 fallback (env -u WAYLAND_DISPLAY, XWayland): segfault, tidak ada window.
- Jadi: Wayland = jalan tapi keyboard mati; X11 = crash total.

## Dugaan
- minifb backend X11 crash saat init window di bawah XWayland (Pop!_OS).
- Perlu backtrace: `RUST_BACKTRACE=1 env -u WAYLAND_DISPLAY cargo run --release`.

## Yang harus diperbaiki (Hermes)
1. Cari penyebab segfault di window creation X11 (minifb) — jangan biarkan crash tanpa pesan.
2. Tangani keymap Wayland dengan graceful (fallback keymap default, jangan error keras) — sudah dicatat di prompt M2.
3. Setelah diperbaiki, verifikasi di mesin Linux Wayland + XWayland (atau minta QA device rezz).
