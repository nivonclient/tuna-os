// user/src/wm/compositor.rs
use super::window::Window;
use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;
use crate::theme::*;

pub struct Compositor;

impl Compositor {
    pub fn render(screen: &mut Canvas, win: &Window) {
        let (ox, oy, ow, oh) = win.outer();

        // ── Drop shadow ───────────────────────────────────────────────────────
        screen.fill_rect_alpha(ox + 4, oy + 4, ow, oh, Color::from_argb(80, 0, 0, 0));

        // ── Outer border ──────────────────────────────────────────────────────
        let border_col = if win.focused {
            WIN_BORDER_ACT
        } else {
            WIN_BORDER_INA
        };
        for i in 0..BORDER_W {
            screen.draw_rect(ox + i, oy + i, ow - 2 * i, oh - 2 * i, border_col);
        }

        // ── Title bar ─────────────────────────────────────────────────────────
        let tb_x = ox + BORDER_W;
        let tb_y = oy + BORDER_W;
        let tb_w = ow - 2 * BORDER_W;

        if win.focused {
            screen.fill_rect_gradient_h(tb_x, tb_y, tb_w, TITLE_H, TITLE_ACT_L, TITLE_ACT_R);
            // Highlight stripe along top edge
            screen.fill_rect(tb_x, tb_y, tb_w, 1, TITLE_ACT_STRIPE);
            // Inner glow
            screen.fill_rect(
                tb_x,
                tb_y + 1,
                tb_w,
                1,
                TITLE_ACT_L.lerp(TITLE_ACT_STRIPE, 100),
            );
        } else {
            screen.fill_rect_gradient_h(tb_x, tb_y, tb_w, TITLE_H, TITLE_INA_L, TITLE_INA_R);
        }

        // Title text
        let txt_col = if win.focused {
            TITLE_TEXT_ACT
        } else {
            TITLE_TEXT_INA
        };
        let tw = Canvas::text_width(&win.title.as_str());
        let tx = tb_x + 6;
        let ty = tb_y + (TITLE_H - 8) / 2;
        screen.draw_text_shadow(tx, ty, &win.title.as_str(), txt_col);
        let _ = tw;

        // ── Chrome buttons ────────────────────────────────────────────────────
        Self::draw_close_btn(screen, win);
        Self::draw_max_btn(screen, win);
        Self::draw_min_btn(screen, win);

        // ── Content surface ───────────────────────────────────────────────────
        let (cx, cy) = win.content_origin();
        screen.blit(&win.surface, cx, cy);

        // ── Resize handle hint ────────────────────────────────────────────────
        let rx = ox + ow - 10;
        let ry = oy + oh - 10;
        for i in 0..3i32 {
            screen.fill_rect(rx + i * 3, ry + i * 3, 2, 2, WIN_BORDER_INA);
        }
    }

    fn draw_close_btn(screen: &mut Canvas, win: &Window) {
        let (bx, by, bw, bh) = win.close_btn_rect();
        screen.fill_rect(bx, by, bw, bh, CLOSE_NORMAL);
        screen.draw_border_raised(bx, by, bw, bh);
        // X icon
        let cx = bx + bw / 2;
        let cy = by + bh / 2;
        for d in -1..=1i32 {
            screen.draw_line(cx - 5, cy - 5 + d, cx + 5, cy + 5 + d, Color::WHITE);
            screen.draw_line(cx + 5, cy - 5 + d, cx - 5, cy + 5 + d, Color::WHITE);
        }
    }

    fn draw_max_btn(screen: &mut Canvas, win: &Window) {
        let (bx, by, bw, bh) = win.max_btn_rect();
        screen.fill_rect(bx, by, bw, bh, CHROME_NORMAL);
        screen.draw_border_raised(bx, by, bw, bh);
        let cx = bx + bw / 2;
        let cy = by + bh / 2;
        // Square icon
        screen.draw_rect(cx - 5, cy - 4, 10, 9, Color::WHITE);
        screen.fill_rect(cx - 5, cy - 4, 10, 2, Color::WHITE);
    }

    fn draw_min_btn(screen: &mut Canvas, win: &Window) {
        let (bx, by, bw, bh) = win.min_btn_rect();
        screen.fill_rect(bx, by, bw, bh, CHROME_NORMAL);
        screen.draw_border_raised(bx, by, bw, bh);
        let cx = bx + bw / 2;
        let cy = by + bh / 2;
        // Dash icon
        screen.fill_rect(cx - 5, cy + 3, 10, 2, Color::WHITE);
    }
}
