//! Port of `ZunColor.hpp`.

use crate::dx::D3DCOLOR;

pub const COLOR_RGB_MASK: u32 = 0x00ff_ffff;
pub const COLOR_ALPHA_MASK: u32 = 0xff00_0000;
pub const COLOR_ALPHA_SHIFT: u32 = 24;

#[inline]
pub const fn COLOR_RGB(color: D3DCOLOR) -> D3DCOLOR {
    color & COLOR_RGB_MASK
}

#[inline]
pub const fn COLOR_ALPHA(color: D3DCOLOR) -> u32 {
    (color & COLOR_ALPHA_MASK) >> COLOR_ALPHA_SHIFT
}

#[inline]
pub const fn COLOR_SET_ALPHA(color: D3DCOLOR, alpha: u32) -> D3DCOLOR {
    (alpha << COLOR_ALPHA_SHIFT) | COLOR_RGB(color)
}

#[inline]
pub const fn COLOR_SET_ALPHA2(color: D3DCOLOR, alpha: u32) -> D3DCOLOR {
    COLOR_RGB(color) | (alpha << COLOR_ALPHA_SHIFT)
}

#[inline]
pub const fn COLOR_COMBINE_ALPHA(color: D3DCOLOR, alpha: D3DCOLOR) -> D3DCOLOR {
    (alpha & COLOR_ALPHA_MASK) | COLOR_RGB(color)
}

#[inline]
pub const fn COLOR_SET_UNMASKED(color: D3DCOLOR, alpha: u32) -> D3DCOLOR {
    (alpha << COLOR_ALPHA_SHIFT) | color
}

#[inline]
pub const fn COLOR_GREYSCALE(shade: u32) -> D3DCOLOR {
    COLOR_ALPHA_MASK | (shade << 16) | (shade << 8) | shade
}

pub const COLOR_BLACK: D3DCOLOR = COLOR_GREYSCALE(0x00);
pub const COLOR_DARK_GREY: D3DCOLOR = COLOR_GREYSCALE(0x50);
pub const COLOR_ASHEN_GREY: D3DCOLOR = COLOR_GREYSCALE(0x60);
pub const COLOR_GREY: D3DCOLOR = COLOR_GREYSCALE(0x80);
pub const COLOR_MEDIUM_GREY: D3DCOLOR = COLOR_GREYSCALE(0xa0);
pub const COLOR_LIGHT_GREY: D3DCOLOR = COLOR_GREYSCALE(0xc0);
pub const COLOR_WHITE: D3DCOLOR = COLOR_GREYSCALE(0xff);

pub const COLOR_TRANSPARENT_WHITE: D3DCOLOR = 0x80ff_ffff;

pub const COLOR_RED: D3DCOLOR = 0xffff_0000;
pub const COLOR_BLUE: D3DCOLOR = 0xff00_00ff;
pub const COLOR_YELLOW: D3DCOLOR = 0xffff_ff00;
pub const COLOR_LIGHT_RED: D3DCOLOR = 0xffff_8080;
pub const COLOR_PASTEL_RED: D3DCOLOR = 0xffff_6060;
pub const COLOR_PASTEL_BLUE: D3DCOLOR = 0xffc0_c0ff;
pub const COLOR_PASTEL_YELLOW: D3DCOLOR = 0xffff_ffc0;
pub const COLOR_SUNSHINEYELLOW: D3DCOLOR = 0xffff_ff40;
pub const COLOR_PINK: D3DCOLOR = 0xffff_e0e0;
pub const COLOR_LIGHTCYAN: D3DCOLOR = 0xffe0_ffff;
pub const COLOR_LAVENDER: D3DCOLOR = 0xffe0_e0ff;
pub const COLOR_BABY_BLUE: D3DCOLOR = 0xff80_c0ff;
pub const COLOR_LIGHTBLUE: D3DCOLOR = 0xffd0_d0ff;
pub const COLOR_LIGHT_YELLOW: D3DCOLOR = 0xffff_ff80;
pub const COLOR_PALEBLUE: D3DCOLOR = 0xffc0_b0ff;
pub const COLOR_NEONBLUE: D3DCOLOR = 0xff40_40ff;
pub const COLOR_DEEPBLUE: D3DCOLOR = 0xff30_30ff;
pub const COLOR_GUI_1: D3DCOLOR = 0xffe8_f0ff;
pub const COLOR_GUI_2: D3DCOLOR = 0xffff_e8f0;
pub const COLOR_BARELY_BLUE: D3DCOLOR = 0xfff0_f0ff;
pub const COLOR_BARELY_RED: D3DCOLOR = 0xffff_f0f0;
pub const COLOR_DIRTY_PALE_RED: D3DCOLOR = 0xffc0_a0a0;

pub const COLOR_NONE: D3DCOLOR = 0x0000_0000;
pub const COLOR_TRANSPARENT: D3DCOLOR = 0x0000_0000;

pub const COLOR_MENU_ACTIVE_BACKGROUND: D3DCOLOR = 0x4000_0000;
// TODO: find a better name for this color
pub const COLOR_START_MENU_ITEM_INACTIVE: D3DCOLOR = 0x8030_0000;

pub const COLOR_MENU_ITEM_HIGHLIGHT: D3DCOLOR = 0x8000_00ff;
pub const COLOR_MENU_ITEM_DEFAULT: D3DCOLOR = 0x8020_2050;

// BGR
pub const COLOR_END_TEXT_SHADOW: D3DCOLOR = 0x00c0_d0d0;
pub const COLOR_MUSIC_ROOM_SONG_TITLE_TEXT: D3DCOLOR = 0x00c0_e0ff;
pub const COLOR_MUSIC_ROOM_SONG_TITLE_SHADOW: D3DCOLOR = 0x0030_2080;
pub const COLOR_MUSIC_ROOM_SONG_DESC_TEXT: D3DCOLOR = 0x00ff_e0c0;
pub const COLOR_MUSIC_ROOM_SONG_DESC_SHADOW: D3DCOLOR = 0x0030_0000;

// D3DCOLOR is 0xAARRGGBB, stored as BGRA bytes on little-endian.
pub const COLOR_BLUE_BYTE_IDX: usize = 0;
pub const COLOR_GREEN_BYTE_IDX: usize = 1;
pub const COLOR_RED_BYTE_IDX: usize = 2;
pub const COLOR_ALPHA_BYTE_IDX: usize = 3;

/// `COLOR_CHANNEL(color, channel)` as a value (channel: 0 = blue, 1 = green, 2 = red, 3 = alpha).
#[inline]
pub const fn COLOR_CHANNEL(color: D3DCOLOR, channel: usize) -> u8 {
    ((color >> (channel * 8)) & 0xff) as u8
}

/// Mutable form of `COLOR_CHANNEL(color, channel) = value`.
#[inline]
pub fn set_color_channel(color: &mut D3DCOLOR, channel: usize, value: u8) {
    let shift = channel * 8;
    *color = (*color & !(0xffu32 << shift)) | ((value as u32) << shift);
}

/// `ALPHA(color) = value`.
#[inline]
pub fn set_alpha(color: &mut D3DCOLOR, alpha: u8) {
    set_color_channel(color, COLOR_ALPHA_BYTE_IDX, alpha);
}

/// `BLUE(color) = value`.
#[inline]
pub fn set_blue(color: &mut D3DCOLOR, blue: u8) {
    set_color_channel(color, COLOR_BLUE_BYTE_IDX, blue);
}

/// `GREEN(color) = value`.
#[inline]
pub fn set_green(color: &mut D3DCOLOR, green: u8) {
    set_color_channel(color, COLOR_GREEN_BYTE_IDX, green);
}

/// `RED(color) = value`.
#[inline]
pub fn set_red(color: &mut D3DCOLOR, red: u8) {
    set_color_channel(color, COLOR_RED_BYTE_IDX, red);
}
