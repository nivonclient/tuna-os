// user/src/gfx/color.rs — ARGB8888 colour type.

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Color(pub u32); // 0xAARRGGBB

impl Color {
    #[inline]
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Color(0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }
    #[inline]
    pub const fn from_argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Color(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }
    #[inline]
    pub fn a(self) -> u8 {
        ((self.0 >> 24) & 0xFF) as u8
    }
    #[inline]
    pub fn r(self) -> u8 {
        ((self.0 >> 16) & 0xFF) as u8
    }
    #[inline]
    pub fn g(self) -> u8 {
        ((self.0 >> 8) & 0xFF) as u8
    }
    #[inline]
    pub fn b(self) -> u8 {
        (self.0 & 0xFF) as u8
    }

    #[inline]
    pub fn blend(self, src: Color) -> Color {
        let a = src.a() as u32;
        if a == 255 {
            return src;
        }
        if a == 0 {
            return self;
        }
        let ia = 255 - a;
        let r = (self.r() as u32 * ia + src.r() as u32 * a) / 255;
        let g = (self.g() as u32 * ia + src.g() as u32 * a) / 255;
        let b = (self.b() as u32 * ia + src.b() as u32 * a) / 255;
        Color::from_rgb(r as u8, g as u8, b as u8)
    }

    #[inline]
    pub fn lerp(self, other: Color, t_256: u32) -> Color {
        let it = 256 - t_256;
        let r = (self.r() as u32 * it + other.r() as u32 * t_256) >> 8;
        let g = (self.g() as u32 * it + other.g() as u32 * t_256) >> 8;
        let b = (self.b() as u32 * it + other.b() as u32 * t_256) >> 8;
        Color::from_rgb(r as u8, g as u8, b as u8)
    }

    #[inline]
    pub fn darken(self, pct: u8) -> Color {
        self.lerp(Color::BLACK, pct as u32)
    }

    #[inline]
    pub fn lighten(self, pct: u8) -> Color {
        self.lerp(Color::WHITE, pct as u32)
    }

    pub const TRANSPARENT: Color = Color::from_argb(0, 0, 0, 0);
    pub const BLACK: Color = Color::from_rgb(0, 0, 0);
    pub const WHITE: Color = Color::from_rgb(255, 255, 255);
}
