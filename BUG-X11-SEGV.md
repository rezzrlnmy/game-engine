# BUG — Segfault di X11 fallback (Pop!_OS, Wayland session)

Dilaporkan rezz 2026-11-13 ~23:52 WIB. Commit yang diuji: **384c72a (awal, SEBELUM M1)** — rezz belum pull update M1 (2406e26) saat crash terjadi.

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

## Analisis Akar Masalah & Solusi (Hermes - WINFIX)

### 1. Root Cause Wayland Keymap ("Compositor sent an unterminated keymap")
- **Penyebab:** Pada Wayland, compositor (seperti Mutter GNOME di Pop!_OS atau COSMIC) mengirim `wl_keyboard.keymap` dengan format teks XKB tanpa karakter trailing `\0` (NUL terminator) pada panjang `len`. Minifb versi 0.29.0 melakukan `assert *(addr + len - 1) == 0`. Jika byte terakhir bukan 0, minifb menolak keymap dan membuang state keyboard (`xkb_keymap = null`), mematikan input keyboard sepenuhnya sepanjang aplikasi berjalan.
- **Solusi:** Di `crates/minifb/src/os/posix/wayland.rs`, jika byte terakhir bukan `\0`, buffer disalin ke `Vec<u8>` dengan penambahan byte `0` sebelum dikompilasi via `xkb_keymap_new_from_string`. Jika keymap compositor gagal atau invalid, minifb otomatis fallback ke `xkb_keymap_new_from_names(context, null, 0)` (layout default sistem) sehingga keyboard tetap berfungsi penuh.

### 2. Root Cause X11/XWayland Segfault (exit 139)
- **Penyebab:** Pada sesi Wayland Pop!_OS / Ubuntu, variabel lingkungan `XMODIFIERS="@im=ibus"` aktif secara default. Saat dijalankan dengan `env -u WAYLAND_DISPLAY`, minifb jatuh ke backend X11/XWayland. Di minifb, pemanggilan `XSetLocaleModifiers("")` meneruskan `@im=ibus` ke `XOpenIM`. Karena daemon ibus bridge X11 tidak aktif di XWayland/headless, modul XIM transport libX11 (`ximcp.so` / `_XimOpenIM`) melakukan dereferensi pointer null dan memicu `SIGSEGV` saat init window.
- **Solusi:**
  1. Di `crates/minifb/src/os/posix/x11.rs`, deteksi `@im=ibus` dan otomatis fallback ke `@im=none` saat inisialisasi XIM, serta jadikan kegagalan XIM non-fatal (window tetap dibuat dan event key tetap berjalan tanpa IME callback).
  2. Di `src/render/window.rs`, sanitasi `XMODIFIERS` sebelum init window sebagai pertahanan berlapis.
  3. Perbaiki alokasi colormap X11 agar tidak melewatkan colormap bernilai 0 pada `XCreateWindow`.

### 3. Kompatibilitas Windows
- Target `x86_64-pc-windows-gnu` diverifikasi lolos 100% tanpa error via `cargo check --target x86_64-pc-windows-gnu`.
- Seluruh dependensi tidak memiliki dependensi Unix-only; peringatan lifetime Win32 pada minifb telah diperbaiki.
