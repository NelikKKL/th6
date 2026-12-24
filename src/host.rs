//! Host boundary between the Rust port and the browser (see `web/js/*.js`).
//!
//! On `wasm32` every function here forwards to an imported JS function on the
//! `TH06Host` global object (defined in `web/js/host.js`). On native targets
//! (unit tests, Rust Playground compile checks) minimal stubs keep the crate
//! self-contained. No game data is required for native builds.

#![allow(non_snake_case, dead_code, unused_variables)]

use crate::dx::D3DVIEWPORT8;

// ===========================================================================
// wasm32: imported JS functions
// ===========================================================================

#[cfg(target_arch = "wasm32")]
mod raw {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        // ---- logging / time ----
        #[wasm_bindgen(js_namespace = TH06Host, js_name = log)]
        pub fn log(ptr: *const u8, len: usize);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = logDebug)]
        pub fn log_debug(ptr: *const u8, len: usize);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = timeMs)]
        pub fn time_ms() -> u32;

        // ---- filesystem / virtual game data ----
        #[wasm_bindgen(js_namespace = TH06Host, js_name = fsOpen)]
        pub fn fs_open(ptr: *const u8, len: usize) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = fsLen)]
        pub fn fs_len(handle: u32) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = fsRead)]
        pub fn fs_read(handle: u32, dst: *mut u8, len: u32) -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = fsClose)]
        pub fn fs_close(handle: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = fsExists)]
        pub fn fs_exists(ptr: *const u8, len: usize) -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = fsWrite)]
        pub fn fs_write(path_ptr: *const u8, path_len: usize, data: *const u8, data_len: usize) -> i32;

        // ---- input ----
        #[wasm_bindgen(js_namespace = TH06Host, js_name = inputButtons)]
        pub fn input_buttons() -> u16;

        // ---- graphics (WebGL2 D3D8 emulation, see web/js/gfx.js) ----
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSetRenderState)]
        pub fn gfx_set_render_state(state: u32, value: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSetTextureStageState)]
        pub fn gfx_set_texture_stage_state(stage: u32, kind: u32, value: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSetTexture)]
        pub fn gfx_set_texture(stage: u32, tex: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSetTransform)]
        pub fn gfx_set_transform(state: u32, ptr: *const u8);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSetViewport)]
        pub fn gfx_set_viewport(x: i32, y: i32, w: i32, h: i32, minz: f32, maxz: f32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxGetViewport)]
        pub fn gfx_get_viewport(out: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSetFvf)]
        pub fn gfx_set_fvf(fvf: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSetStreamSource)]
        pub fn gfx_set_stream_source(vb: u32, stride: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxDrawPrimitive)]
        pub fn gfx_draw_primitive(pt: u32, start: u32, count: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxDrawPrimitiveUp)]
        pub fn gfx_draw_primitive_up(pt: u32, count: u32, ptr: *const u8, stride: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxClear)]
        pub fn gfx_clear(flags: u32, color: u32, z: f32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxBeginScene)]
        pub fn gfx_begin_scene();
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxEndScene)]
        pub fn gfx_end_scene();
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxPresent)]
        pub fn gfx_present() -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxReset)]
        pub fn gfx_reset() -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxCreateTexture)]
        pub fn gfx_create_texture(w: u32, h: u32, levels: u32, format: u32) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxCreateTextureFromImage)]
        pub fn gfx_create_texture_from_image(ptr: *const u8, size: usize, format: u32, color_key: u32) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxTextureSetAlphaFromImage)]
        pub fn gfx_texture_set_alpha_from_image(tex: u32, ptr: *const u8, size: usize, color_key: u32) -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxTexGetDesc)]
        pub fn gfx_tex_get_desc(tex: u32, w: *mut i32, h: *mut i32, fmt: *mut u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxCreateSurface)]
        pub fn gfx_create_surface(w: u32, h: u32, format: u32, is_rt: u32) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxCreateVertexBuffer)]
        pub fn gfx_create_vertex_buffer(size: u32, fvf: u32) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxVertexBufferUpload)]
        pub fn gfx_vb_upload(vb: u32, src: *const u8, size: usize);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxResourceRelease)]
        pub fn gfx_resource_release(id: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxSurfaceLoadImage)]
        pub fn gfx_surface_load_image(surface: u32, data: *const u8, size: usize, w: *mut i32, h: *mut i32) -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxBlit)]
        pub fn gfx_blit(dst: u32, dx: i32, dy: i32, src: u32, sx: i32, sy: i32, w: i32, h: i32) -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxBackbufferToTexture)]
        pub fn gfx_backbuffer_to_texture(tex: u32, x: i32, y: i32, w: i32, h: i32) -> i32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = gfxTextRenderToTexture)]
        pub fn gfx_text_render_to_texture(
            tex: u32,
            x_pos: i32,
            y_pos: i32,
            sprite_width: i32,
            sprite_height: i32,
            font_height: i32,
            font_width: i32,
            text_color: u32,
            shadow_color: u32,
            ptr: *const u8,
            len: usize,
        );

        // ---- audio (WebAudio host, see web/js/audio.js) ----
        #[wasm_bindgen(js_namespace = TH06Host, js_name = sndInit)]
        pub fn snd_init();
        #[wasm_bindgen(js_namespace = TH06Host, js_name = sndWavLoad)]
        pub fn snd_wav_load(ptr: *const u8, len: usize) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = sndWavPlay)]
        pub fn snd_wav_play(id: u32, volume: f32, panning: f32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = sndBgmPlay)]
        pub fn snd_bgm_play(id: u32, loop_start: i32) -> u32;
        #[wasm_bindgen(js_namespace = TH06Host, js_name = sndBgmSetVolume)]
        pub fn snd_bgm_set_volume(voice: u32, volume: f32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = sndBgmStop)]
        pub fn snd_bgm_stop(voice: u32, fade_seconds: f32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = sndBgmPause)]
        pub fn snd_bgm_pause(voice: u32, pause: i32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = midiOpen)]
        pub fn midi_open();
        #[wasm_bindgen(js_namespace = TH06Host, js_name = midiClose)]
        pub fn midi_close();
        #[wasm_bindgen(js_namespace = TH06Host, js_name = midiShortMsg)]
        pub fn midi_short_msg(msg: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = midiLongMsg)]
        pub fn midi_long_msg(ptr: *const u8, len: usize);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = midiTimerStart)]
        pub fn midi_timer_start(period_ms: u32);
        #[wasm_bindgen(js_namespace = TH06Host, js_name = midiTimerStop)]
        pub fn midi_timer_stop();
    }
}

// ===========================================================================
// Public uniform API (wasm32 -> raw imports, native -> stubs)
// ===========================================================================

#[inline]
pub fn log(s: &str) {
    #[cfg(target_arch = "wasm32")]
    raw::log(s.as_ptr(), s.len());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = s;
    }
}

#[inline]
pub fn log_debug(s: &str) {
    #[cfg(target_arch = "wasm32")]
    raw::log_debug(s.as_ptr(), s.len());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = s;
        #[cfg(test)]
        eprintln!("{}", s);
    }
}

/// Milliseconds since an arbitrary epoch (Win32 `timeGetTime` semantics: wraps at 2^32).
#[inline]
pub fn time_ms() -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::time_ms()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static START: OnceLock<Instant> = OnceLock::new();
        let start = START.get_or_init(Instant::now);
        start.elapsed().as_millis() as u32
    }
}

// ---------------------------------------------------------------------------
// Filesystem
// ---------------------------------------------------------------------------

pub fn fs_open(path: &str) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        unsafe { raw::fs_open(path.as_ptr(), path.len()) }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native_fs::open(path)
    }
}

pub fn fs_len(handle: u32) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::fs_len(handle)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native_fs::len(handle)
    }
}

/// # Safety
/// `dst` must point to at least `len` writable bytes.
pub unsafe fn fs_read(handle: u32, dst: *mut u8, len: u32) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::fs_read(handle, dst, len)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native_fs::read(handle, dst, len)
    }
}

pub fn fs_close(handle: u32) {
    #[cfg(target_arch = "wasm32")]
    {
        raw::fs_close(handle);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native_fs::close(handle);
    }
}

pub fn fs_exists(path: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        unsafe { raw::fs_exists(path.as_ptr(), path.len()) != 0 }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::path::Path::new(path).exists()
    }
}

pub fn fs_write(path: &str, data: &[u8]) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        unsafe { raw::fs_write(path.as_ptr(), path.len(), data.as_ptr(), data.len()) }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        match std::fs::write(path, data) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native_fs {
    use std::sync::{Mutex, OnceLock};

    struct Entry {
        data: Vec<u8>,
        pos: usize,
    }

    fn files() -> &'static Mutex<Vec<Option<Entry>>> {
        static FILES: OnceLock<Mutex<Vec<Option<Entry>>>> = OnceLock::new();
        FILES.get_or_init(|| Mutex::new(Vec::new()))
    }

    pub fn open(path: &str) -> u32 {
        let data = match std::fs::read(path) {
            Ok(d) => d,
            Err(_) => return 0,
        };
        let mut files = files().lock().unwrap();
        files.push(Some(Entry { data, pos: 0 }));
        files.len() as u32
    }

    pub fn len(handle: u32) -> u32 {
        let files = files().lock().unwrap();
        match files.get(handle as usize - 1) {
            Some(Some(e)) => e.data.len() as u32,
            _ => 0,
        }
    }

    pub unsafe fn read(handle: u32, dst: *mut u8, len: u32) -> i32 {
        let mut files = files().lock().unwrap();
        match files.get_mut(handle as usize - 1) {
            Some(Some(e)) => {
                let remaining = e.data.len().saturating_sub(e.pos);
                let n = (len as usize).min(remaining);
                std::ptr::copy_nonoverlapping(e.data.as_ptr().add(e.pos), dst, n);
                e.pos += n;
                n as i32
            }
            _ => -1,
        }
    }

    pub fn close(handle: u32) {
        let mut files = files().lock().unwrap();
        if let Some(slot) = files.get_mut(handle as usize - 1) {
            *slot = None;
        }
    }
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

pub fn input_buttons() -> u16 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::input_buttons()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

// ---------------------------------------------------------------------------
// Graphics
// ---------------------------------------------------------------------------

pub fn host_gfx_set_render_state(state: u32, value: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_set_render_state(state, value);
}

pub fn host_gfx_set_texture_stage_state(stage: u32, kind: u32, value: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_set_texture_stage_state(stage, kind, value);
}

pub fn host_gfx_set_texture(stage: u32, tex: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_set_texture(stage, tex);
}

/// # Safety
/// `ptr` must point to a 4x4 matrix of f32.
pub unsafe fn host_gfx_set_transform(state: u32, ptr: *const f32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_set_transform(state, ptr as *const u8);
}

pub fn host_gfx_set_viewport(x: i32, y: i32, w: i32, h: i32, minz: f32, maxz: f32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_set_viewport(x, y, w, h, minz, maxz);
}

/// # Safety
/// `vp` must point to a writable `D3DVIEWPORT8`.
pub unsafe fn host_gfx_get_viewport(vp: *mut D3DVIEWPORT8) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_get_viewport(vp as u32);
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Sensible native default (640x480 viewport, z in [0, 1]).
        *vp = D3DVIEWPORT8 {
            X: 0,
            Y: 0,
            Width: 640,
            Height: 480,
            MinZ: 0.0,
            MaxZ: 1.0,
        };
    }
}

pub fn host_gfx_set_fvf(fvf: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_set_fvf(fvf);
}

pub fn host_gfx_set_stream_source(vb: u32, stride: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_set_stream_source(vb, stride);
}

pub fn host_gfx_draw_primitive(pt: u32, start: u32, count: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_draw_primitive(pt, start, count);
}

/// # Safety
/// `data` must point to `stride * vertex_count` readable bytes.
pub unsafe fn host_gfx_draw_primitive_up(pt: u32, count: u32, data: *const u8, stride: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_draw_primitive_up(pt, count, data, stride);
}

pub fn host_gfx_clear(flags: u32, color: u32, z: f32) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_clear(flags, color, z);
    }
    0
}

pub fn host_gfx_begin_scene() {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_begin_scene();
}

pub fn host_gfx_end_scene() {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_end_scene();
}

pub fn host_gfx_present() -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_present()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

pub fn host_gfx_reset() -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_reset()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

pub fn host_gfx_create_texture(w: u32, h: u32, levels: u32, format: u32) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_create_texture(w, h, levels, format)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (w, h, levels, format);
        1
    }
}

/// # Safety
/// `ptr` must point to `size` readable bytes of an encoded image (PNG/JPEG/BMP).
pub unsafe fn host_gfx_create_texture_from_image(ptr: *const u8, size: usize, format: u32, color_key: u32) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_create_texture_from_image(ptr, size, format, color_key)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (ptr, size, format, color_key);
        1
    }
}

/// # Safety
/// `ptr` must point to `size` readable bytes of an encoded image.
pub unsafe fn host_gfx_texture_set_alpha_from_image(tex: u32, ptr: *const u8, size: usize, color_key: u32) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_texture_set_alpha_from_image(tex, ptr, size, color_key)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (tex, ptr, size, color_key);
        0
    }
}

/// # Safety
/// The three pointers must be valid.
pub unsafe fn host_gfx_tex_get_desc(tex: u32, w: *mut i32, h: *mut i32, fmt: *mut u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_tex_get_desc(tex, w, h, fmt);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = tex;
        *w = 256;
        *h = 256;
        *fmt = 21; // D3DFMT_A8R8G8B8
    }
}

pub fn host_gfx_create_surface(w: u32, h: u32, format: u32, is_rt: u32) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_create_surface(w, h, format, is_rt)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (w, h, format, is_rt);
        2
    }
}

pub fn host_gfx_create_vertex_buffer(size: u32, fvf: u32) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_create_vertex_buffer(size, fvf)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (size, fvf);
        3
    }
}

/// # Safety
/// `src` must point to `size` readable bytes.
pub unsafe fn host_gfx_vb_upload(vb: u32, src: *const u8, size: usize) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_vb_upload(vb, src, size);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (vb, src, size);
    }
}

pub fn host_gfx_resource_release(id: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_resource_release(id);
}

/// # Safety
/// `data` must point to `size` readable bytes; `w` and `h` must be writable.
pub unsafe fn host_gfx_surface_load_image(surface: u32, data: *const u8, size: usize, w: *mut i32, h: *mut i32) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_surface_load_image(surface, data, size, w, h)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (surface, data, size);
        *w = 256;
        *h = 256;
        -1
    }
}

pub fn host_gfx_blit(dst: u32, dx: i32, dy: i32, src: u32, sx: i32, sy: i32, w: i32, h: i32) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_blit(dst, dx, dy, src, sx, sy, w, h)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (dst, dx, dy, src, sx, sy, w, h);
        0
    }
}

pub fn host_gfx_backbuffer_to_texture(tex: u32, x: i32, y: i32, w: i32, h: i32) -> i32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::gfx_backbuffer_to_texture(tex, x, y, w, h)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (tex, x, y, w, h);
        0
    }
}

/// Draws text onto a texture (Canvas 2D replacement for the GDI `TextHelper` path).
/// # Safety
/// `ptr` must point to `len` readable bytes of UTF-8 text.
pub unsafe fn host_gfx_text_render_to_texture(
    tex: u32,
    x_pos: i32,
    y_pos: i32,
    sprite_width: i32,
    sprite_height: i32,
    font_height: i32,
    font_width: i32,
    text_color: u32,
    shadow_color: u32,
    ptr: *const u8,
    len: usize,
) {
    #[cfg(target_arch = "wasm32")]
    raw::gfx_text_render_to_texture(
        tex, x_pos, y_pos, sprite_width, sprite_height, font_height, font_width, text_color, shadow_color, ptr, len,
    );
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (tex, x_pos, y_pos, sprite_width, sprite_height, font_height, font_width, text_color, shadow_color, ptr, len);
    }
}

// ---------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------

pub fn snd_init() {
    #[cfg(target_arch = "wasm32")]
    raw::snd_init();
}

/// # Safety
/// `ptr` must point to `len` readable bytes.
pub unsafe fn snd_wav_load(ptr: *const u8, len: usize) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::snd_wav_load(ptr, len)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (ptr, len);
        0
    }
}

pub fn snd_wav_play(id: u32, volume: f32, panning: f32) {
    #[cfg(target_arch = "wasm32")]
    raw::snd_wav_play(id, volume, panning);
}

pub fn snd_bgm_play(id: u32, loop_start: i32) -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        raw::snd_bgm_play(id, loop_start)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (id, loop_start);
        0
    }
}

pub fn snd_bgm_set_volume(voice: u32, volume: f32) {
    #[cfg(target_arch = "wasm32")]
    raw::snd_bgm_set_volume(voice, volume);
}

pub fn snd_bgm_stop(voice: u32, fade_seconds: f32) {
    #[cfg(target_arch = "wasm32")]
    raw::snd_bgm_stop(voice, fade_seconds);
}

pub fn snd_bgm_pause(voice: u32, pause: i32) {
    #[cfg(target_arch = "wasm32")]
    raw::snd_bgm_pause(voice, pause);
}

// ---- MIDI output (WinMM midiOut* and the multimedia timer) ----

/// `midiOutOpen`.
pub fn midi_open() {
    #[cfg(target_arch = "wasm32")]
    raw::midi_open();
}

/// `midiOutReset` followed by `midiOutClose`.
pub fn midi_close() {
    #[cfg(target_arch = "wasm32")]
    raw::midi_close();
}

/// `midiOutShortMsg`: status | data1 << 8 | data2 << 16.
pub fn midi_short_msg(msg: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::midi_short_msg(msg);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = msg;
    }
}

/// `midiOutLongMsg` (SysEx). The host copies the bytes before returning.
pub fn midi_long_msg(data: &[u8]) {
    #[cfg(target_arch = "wasm32")]
    raw::midi_long_msg(data.as_ptr(), data.len());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = data;
    }
}

/// Starts the periodic timer: the host calls `main_midi_timer` once per period.
pub fn midi_timer_start(period_ms: u32) {
    #[cfg(target_arch = "wasm32")]
    raw::midi_timer_start(period_ms);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = period_ms;
    }
}

pub fn midi_timer_stop() {
    #[cfg(target_arch = "wasm32")]
    raw::midi_timer_stop();
}
