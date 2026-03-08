// user/src/main.rs

#![no_std]
#![no_main]
#![feature(alloc_error_handler)]

extern crate alloc;

use alloc::vec::Vec;
use core::panic::PanicInfo;

mod allocator;
mod apps;
mod boot_params;
mod desktop;
mod gfx;
mod input;
mod syscall;
mod theme;
mod ui;
mod wm;

use apps::launcher::create_app;
use desktop::Desktop;
use gfx::canvas::Canvas;
use gfx::color::Color;
use input::{poll_all, InputEvent};
use syscall::{fb_blit, fb_get_info, fb_present, get_ticks, restart, shutdown, sleep_ms};
use ui::cursor;
use ui::start_menu::{MenuAction, StartMenu};
use ui::taskbar::{ClickResult, Taskbar};
use wm::{WindowManager, WmEvent};

unsafe fn debug_putc(c: u8) {
    let port = 0x3F8; // COM1
    while (inb(port + 5) & 0x20) == 0 {}
    outb(port, c);
}

unsafe fn debug_print(s: &str) {
    for &b in s.as_bytes() {
        debug_putc(b);
    }
}

unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack));
    val
}

unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
}

#[no_mangle]
#[link_section = ".text.entry"]
extern "C" fn _start() -> ! {
    unsafe {
        // Re-enable interrupts — the trampoline did `cli` and never restored
        // IF.  QEMU's PS/2 controller emulation needs IF=1 so the host mouse
        // events are delivered to the guest's i8042 output buffer.
        // PIC IRQs are fully masked (0xFF on both PIC data ports) in the
        // kernel's input::init(), so no spurious IRQ will actually fire.
        core::arch::asm!("sti", options(nomem, nostack));
        debug_print("Userland _start entered!\n");
    }
    let (fb_w, fb_h) = fb_get_info();
    let sw = fb_w as usize;
    let sh = fb_h as usize;

    // Double buffer — all rendering goes here, blitted to framebuffer once/frame
    let mut screen = Canvas::new(sw, sh);

    let mut wm = WindowManager::new(sw, sh);
    let mut taskbar = Taskbar::new(fb_w as i32, fb_h as i32);
    let mut desktop = Desktop::new(fb_w as i32, fb_h as i32);
    let mut start_menu = StartMenu::new(fb_w as i32, fb_h as i32);

    let mut mx: i32 = sw as i32 / 2;
    let mut my: i32 = sh as i32 / 2;
    let mut lmb_held = false;
    let mut last_frame = get_ticks();

    loop {
        // ── 1. Input ──────────────────────────────────────────────────────────
        let events = poll_all();
        let mut wm_events: Vec<WmEvent> = Vec::new();

        for ev in events {
            match ev {
                // ── Mouse move ────────────────────────────────────────────────
                InputEvent::MouseMove { x, y } => {
                    mx = x.clamp(0, fb_w as i32 - 1);
                    my = y.clamp(0, fb_h as i32 - 1);
                    wm.handle_move(mx, my);
                    taskbar.handle_hover(mx, my);
                    desktop.handle_hover(mx, my);
                    start_menu.handle_hover(mx, my);
                }

                // ── Left button press ─────────────────────────────────────────
                InputEvent::MouseButton {
                    x,
                    y,
                    button: 0,
                    pressed: true,
                } => {
                    mx = x;
                    my = y;
                    lmb_held = true;
                    taskbar.handle_press(mx, my);

                    // Start menu intercepts everything while open
                    if start_menu.open {
                        match start_menu.handle_click(mx, my) {
                            MenuAction::LaunchApp(id) => {
                                wm.open(create_app(id));
                            }
                            MenuAction::Shutdown => shutdown(),
                            MenuAction::Restart => restart(),
                            MenuAction::Dismiss | MenuAction::None => {}
                        }
                        continue;
                    }

                    // Taskbar
                    if my >= taskbar.y() {
                        match taskbar.handle_click(mx, my, &wm) {
                            ClickResult::StartButton => {
                                start_menu.toggle();
                            }
                            ClickResult::RestoreWindow(id) => {
                                wm.restore(id);
                            }
                            ClickResult::FocusWindow(id) => {
                                wm.restore(id);
                            }
                            ClickResult::None => {}
                        }
                        continue;
                    }

                    // Dismiss start menu on any non-taskbar click
                    start_menu.close();

                    // Windows
                    let evs = wm.handle_press(mx, my);
                    let hit_window = !evs.is_empty();
                    wm_events.extend(evs);

                    // Desktop icons (only when no window consumed the click)
                    if !hit_window {
                        if let Some(app_id) = desktop.handle_left_click(mx, my) {
                            wm.open(create_app(app_id));
                        }
                    }
                }

                // ── Left button release ───────────────────────────────────────
                InputEvent::MouseButton {
                    button: 0,
                    pressed: false,
                    ..
                } => {
                    lmb_held = false;
                    taskbar.handle_release();
                    wm.handle_release(mx, my);
                }

                // ── Right button press ────────────────────────────────────────
                InputEvent::MouseButton {
                    x,
                    y,
                    button: 1,
                    pressed: true,
                } => {
                    mx = x;
                    my = y;
                    if my < taskbar.y() && !start_menu.open {
                        let evs = wm.handle_press(mx, my);
                        if evs.is_empty() {
                            desktop.handle_right_click(mx, my);
                        }
                        wm_events.extend(evs);
                    }
                }

                // ── Key press ─────────────────────────────────────────────────
                InputEvent::Key {
                    scancode,
                    ch,
                    pressed: true,
                } => {
                    if scancode == 0x01 {
                        start_menu.close();
                    }
                    wm.dispatch_key(scancode, ch);
                }

                _ => {}
            }
        }

        // ── 2. WM event dispatch ──────────────────────────────────────────────
        for ev in &wm_events {
            if let WmEvent::ContentClick { id, x, y } = ev {
                wm.dispatch_content_click(*id, *x, *y);
            }
        }

        // ── 3. Compose frame ──────────────────────────────────────────────────

        // Clear the entire back-buffer first.  This guarantees that cursor
        // pixels drawn in the previous frame are fully erased before we
        // composite the new frame — without this, the cursor can appear
        // "stuck" if any later drawing step fails to cover a pixel it drew.
        screen.clear(Color::BLACK);

        // Desktop wallpaper + icons
        desktop.draw(&mut screen);

        // Windows (tick dirty apps, composite back-to-front)
        wm.tick_and_composite(&mut screen);

        // Taskbar (always above windows)
        taskbar.tick();
        taskbar.draw(&mut screen, &wm);

        // Start menu (above taskbar)
        start_menu.draw(&mut screen);

        // Cursor (topmost layer — drawn last so nothing overwrites it)
        cursor::draw(&mut screen, mx, my);

        // ── 4. Present to hardware framebuffer ────────────────────────────────
        fb_blit(screen.buf_ptr(), fb_w, fb_h);
        fb_present();

        // ── 5. Frame cap: ~60 fps (16 ms/frame) ──────────────────────────────
        let now = get_ticks();
        let elapsed = now.wrapping_sub(last_frame);
        if elapsed < 16 {
            sleep_ms(16 - elapsed);
        }
        last_frame = get_ticks();

        let _ = lmb_held;
    }
}

#[panic_handler]
fn on_panic(_: &PanicInfo) -> ! {
    loop {}
}
