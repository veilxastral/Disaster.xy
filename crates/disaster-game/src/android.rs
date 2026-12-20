//! Android 7 (API 24) – Android 17 (API 37) NativeActivity entry point.
//!
//! Renders the 480x270 game framebuffer onto the full native display resolution via
//! **Native OpenGL ES 2.0/3.0 (EGL + GLESv2)** using an analytic **Sharp-Bilinear
//! Pixel-Perfect Shader + Adaptive Vibrance** (beating standard bilinear SurfaceFlinger
//! AND raw GL_NEAREST in both pixel sharpness and color clarity), with automatic fallback
//! to `ANativeWindow_lock` if EGL is unavailable.

use crate::assets::AssetIo;
use crate::audio_out;
use crate::game::{controls_from_touches_with_sens, Controls, Game, TextField};
use crate::gfx::{Frame, SCREEN_H, SCREEN_W};
use android_activity::input::{InputEvent, KeyAction, Keycode, MotionAction};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags};
use ndk::hardware_buffer_format::HardwareBufferFormat;
use ndk::native_window::NativeWindow;
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::io::Read;
use std::ptr;
use std::rc::Rc;
use std::time::{Duration, Instant};

// =========================================================================
// Native Android NDK EGL + OpenGL ES 2.0 FFI (zero external crates needed)
// =========================================================================

type EGLDisplay = *mut c_void;
type EGLConfig = *mut c_void;
type EGLContext = *mut c_void;
type EGLSurface = *mut c_void;
type EGLNativeWindowType = *mut c_void;
type EGLint = i32;
type EGLBoolean = u32;

const EGL_NO_DISPLAY: EGLDisplay = ptr::null_mut();
const EGL_NO_CONTEXT: EGLContext = ptr::null_mut();
const EGL_NO_SURFACE: EGLSurface = ptr::null_mut();
const EGL_DEFAULT_DISPLAY: *mut c_void = ptr::null_mut();
const EGL_NONE: EGLint = 0x3038;
const EGL_RED_SIZE: EGLint = 0x3024;
const EGL_GREEN_SIZE: EGLint = 0x3023;
const EGL_BLUE_SIZE: EGLint = 0x3022;
const EGL_ALPHA_SIZE: EGLint = 0x3021;
const EGL_SURFACE_TYPE: EGLint = 0x3033;
const EGL_WINDOW_BIT: EGLint = 0x0004;
const EGL_RENDERABLE_TYPE: EGLint = 0x3040;
const EGL_OPENGL_ES2_BIT: EGLint = 0x0004;
const EGL_CONTEXT_CLIENT_VERSION: EGLint = 0x3098;
const EGL_WIDTH: EGLint = 0x3057;
const EGL_HEIGHT: EGLint = 0x3056;

#[link(name = "EGL")]
extern "C" {
    fn eglGetDisplay(display_id: *mut c_void) -> EGLDisplay;
    fn eglInitialize(dpy: EGLDisplay, major: *mut EGLint, minor: *mut EGLint) -> EGLBoolean;
    fn eglChooseConfig(
        dpy: EGLDisplay,
        attrib_list: *const EGLint,
        configs: *mut EGLConfig,
        config_size: EGLint,
        num_config: *mut EGLint,
    ) -> EGLBoolean;
    fn eglCreateWindowSurface(
        dpy: EGLDisplay,
        config: EGLConfig,
        win: EGLNativeWindowType,
        attrib_list: *const EGLint,
    ) -> EGLSurface;
    fn eglCreateContext(
        dpy: EGLDisplay,
        config: EGLConfig,
        share_context: EGLContext,
        attrib_list: *const EGLint,
    ) -> EGLContext;
    fn eglMakeCurrent(
        dpy: EGLDisplay,
        draw: EGLSurface,
        read: EGLSurface,
        ctx: EGLContext,
    ) -> EGLBoolean;
    fn eglSwapBuffers(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
    fn eglSwapInterval(dpy: EGLDisplay, interval: EGLint) -> EGLBoolean;
    fn eglQuerySurface(dpy: EGLDisplay, surface: EGLSurface, attribute: EGLint, value: *mut EGLint) -> EGLBoolean;
    fn eglDestroySurface(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
    fn eglDestroyContext(dpy: EGLDisplay, ctx: EGLContext) -> EGLBoolean;
    fn eglTerminate(dpy: EGLDisplay) -> EGLBoolean;
}

const GL_VERTEX_SHADER: c_uint = 0x8B31;
const GL_FRAGMENT_SHADER: c_uint = 0x8B30;
const GL_COMPILE_STATUS: c_uint = 0x8B81;
const GL_LINK_STATUS: c_uint = 0x8B82;
const GL_TEXTURE_2D: c_uint = 0x0DE1;
const GL_TEXTURE0: c_uint = 0x84C0;
const GL_RGBA: c_uint = 0x1908;
const GL_UNSIGNED_BYTE: c_uint = 0x1401;
const GL_TEXTURE_MIN_FILTER: c_uint = 0x2801;
const GL_TEXTURE_MAG_FILTER: c_uint = 0x2800;
const GL_TEXTURE_WRAP_S: c_uint = 0x2802;
const GL_TEXTURE_WRAP_T: c_uint = 0x2803;
const GL_LINEAR: c_int = 0x2601;
const GL_CLAMP_TO_EDGE: c_int = 0x812F;
const GL_TRIANGLE_STRIP: c_uint = 0x0005;
const GL_FLOAT: c_uint = 0x1406;
const GL_FALSE: u8 = 0;
const GL_COLOR_BUFFER_BIT: c_uint = 0x0000_4000;
const GL_UNPACK_ALIGNMENT: c_uint = 0x0CF5;

#[link(name = "GLESv2")]
extern "C" {
    fn glCreateShader(shader_type: c_uint) -> c_uint;
    fn glShaderSource(shader: c_uint, count: c_int, string: *const *const c_char, length: *const c_int);
    fn glCompileShader(shader: c_uint);
    fn glGetShaderiv(shader: c_uint, pname: c_uint, params: *mut c_int);
    fn glDeleteShader(shader: c_uint);
    fn glCreateProgram() -> c_uint;
    fn glAttachShader(program: c_uint, shader: c_uint);
    fn glLinkProgram(program: c_uint);
    fn glGetProgramiv(program: c_uint, pname: c_uint, params: *mut c_int);
    fn glDeleteProgram(program: c_uint);
    fn glUseProgram(program: c_uint);
    fn glGetAttribLocation(program: c_uint, name: *const c_char) -> c_int;
    fn glGetUniformLocation(program: c_uint, name: *const c_char) -> c_int;
    fn glEnableVertexAttribArray(index: c_uint);
    fn glVertexAttribPointer(index: c_uint, size: c_int, ty: c_uint, norm: u8, stride: c_int, ptr: *const c_void);
    fn glUniform1i(location: c_int, v0: c_int);
    fn glUniform2f(location: c_int, v0: f32, v1: f32);
    fn glGenTextures(n: c_int, textures: *mut c_uint);
    fn glDeleteTextures(n: c_int, textures: *const c_uint);
    fn glActiveTexture(texture: c_uint);
    fn glBindTexture(target: c_uint, texture: c_uint);
    fn glTexParameteri(target: c_uint, pname: c_uint, param: c_int);
    fn glPixelStorei(pname: c_uint, param: c_int);
    fn glTexImage2D(
        target: c_uint,
        level: c_int,
        internalformat: c_int,
        width: c_int,
        height: c_int,
        border: c_int,
        format: c_uint,
        ty: c_uint,
        pixels: *const c_void,
    );
    fn glTexSubImage2D(
        target: c_uint,
        level: c_int,
        xoffset: c_int,
        yoffset: c_int,
        width: c_int,
        height: c_int,
        format: c_uint,
        ty: c_uint,
        pixels: *const c_void,
    );
    fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: c_uint);
    fn glDrawArrays(mode: c_uint, first: c_int, count: c_int);
}

const VERT_SRC: &[u8] = b"\
attribute vec2 a_pos;
attribute vec2 a_uv;
varying vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}\0";

/// Analytic Sharp-Bilinear Pixel-Perfect + Adaptive Vibrance fragment shader.
/// - Quality 0 (Low): Pure GL_NEAREST texel-center snap (classic fast retro).
/// - Quality 1 (Medium): Analytic Sharp-Bilinear (razor-sharp pixel interiors, zero shimmer).
/// - Quality 2 (High): Sharp-Bilinear + Adaptive Crisp Vibrance (+11%) + clean contrast.
/// - Quality 3 (Ultra): Sharp-Bilinear + Rich Vibrance (+18%) + crisp OLED contrast pop.
const FRAG_SRC: &[u8] = b"\
precision highp float;
varying vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_tex_size;
uniform vec2 u_out_size;
uniform int u_quality;

void main() {
    vec3 col;
    if (u_quality <= 0) {
        vec2 pix = floor(v_uv * u_tex_size) + 0.5;
        col = texture2D(u_tex, pix / u_tex_size).rgb;
    } else {
        vec2 p = v_uv * u_tex_size - 0.5;
        vec2 i = floor(p);
        vec2 f = fract(p);
        vec2 scale = max(u_out_size / u_tex_size, vec2(1.0));
        vec2 sharp_f = clamp((f - 0.5) * scale + 0.5, 0.0, 1.0);
        vec2 sample_uv = (i + 0.5 + sharp_f) / u_tex_size;
        col = texture2D(u_tex, sample_uv).rgb;

        if (u_quality >= 2) {
            float mx = max(col.r, max(col.g, col.b));
            float mn = min(col.r, min(col.g, col.b));
            float sat = mx - mn;
            float luma = dot(col, vec3(0.299, 0.587, 0.114));
            float vib = (u_quality >= 3) ? 0.18 : 0.11;
            float protect = smoothstep(0.04, 0.18, mx);
            float boost = 1.0 + vib * (1.0 - sat) * protect;
            col = clamp(mix(vec3(luma), col, boost), 0.0, 1.0);
            float ctr = (u_quality >= 3) ? 1.06 : 1.03;
            col = clamp((col - 0.5) * ctr + 0.5, 0.0, 1.0);
        }
    }
    gl_FragColor = vec4(col, 1.0);
}\0";

struct GlPresenter {
    dpy: EGLDisplay,
    ctx: EGLContext,
    surf: EGLSurface,
    prog: c_uint,
    tex: c_uint,
    tex_w: c_int,
    tex_h: c_int,
    loc_pos: c_int,
    loc_uv: c_int,
    loc_tex: c_int,
    loc_tex_size: c_int,
    loc_out_size: c_int,
    loc_quality: c_int,
    out_w: i32,
    out_h: i32,
}

impl GlPresenter {
    unsafe fn compile_shader(ty: c_uint, src: &[u8]) -> Option<c_uint> {
        let sh = glCreateShader(ty);
        if sh == 0 {
            return None;
        }
        let ptr = src.as_ptr() as *const c_char;
        glShaderSource(sh, 1, &ptr, ptr::null());
        glCompileShader(sh);
        let mut ok: c_int = 0;
        glGetShaderiv(sh, GL_COMPILE_STATUS, &mut ok);
        if ok == 0 {
            glDeleteShader(sh);
            return None;
        }
        Some(sh)
    }

    fn new(win: &NativeWindow) -> Option<Self> {
        unsafe {
            let dpy = eglGetDisplay(EGL_DEFAULT_DISPLAY);
            if dpy == EGL_NO_DISPLAY {
                return None;
            }
            let mut maj = 0;
            let mut min = 0;
            if eglInitialize(dpy, &mut maj, &mut min) == 0 {
                return None;
            }
            let attribs: [EGLint; 13] = [
                EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
                EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
                EGL_RED_SIZE, 8,
                EGL_GREEN_SIZE, 8,
                EGL_BLUE_SIZE, 8,
                EGL_ALPHA_SIZE, 8,
                EGL_NONE,
            ];
            let mut cfg: EGLConfig = ptr::null_mut();
            let mut num: EGLint = 0;
            if eglChooseConfig(dpy, attribs.as_ptr(), &mut cfg, 1, &mut num) == 0 || num == 0 {
                eglTerminate(dpy);
                return None;
            }
            let ctx_attribs: [EGLint; 3] = [EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE];
            let ctx = eglCreateContext(dpy, cfg, EGL_NO_CONTEXT, ctx_attribs.as_ptr());
            if ctx == EGL_NO_CONTEXT {
                eglTerminate(dpy);
                return None;
            }
            let surf = eglCreateWindowSurface(dpy, cfg, win.ptr().as_ptr() as EGLNativeWindowType, ptr::null());
            if surf == EGL_NO_SURFACE {
                eglDestroyContext(dpy, ctx);
                eglTerminate(dpy);
                return None;
            }
            if eglMakeCurrent(dpy, surf, surf, ctx) == 0 {
                eglDestroySurface(dpy, surf);
                eglDestroyContext(dpy, ctx);
                eglTerminate(dpy);
                return None;
            }
            let _ = eglSwapInterval(dpy, 1);

            let vs = Self::compile_shader(GL_VERTEX_SHADER, VERT_SRC)?;
            let fs = Self::compile_shader(GL_FRAGMENT_SHADER, FRAG_SRC)?;
            let prog = glCreateProgram();
            glAttachShader(prog, vs);
            glAttachShader(prog, fs);
            glLinkProgram(prog);
            glDeleteShader(vs);
            glDeleteShader(fs);
            let mut linked: c_int = 0;
            glGetProgramiv(prog, GL_LINK_STATUS, &mut linked);
            if linked == 0 {
                glDeleteProgram(prog);
                eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
                eglDestroySurface(dpy, surf);
                eglDestroyContext(dpy, ctx);
                eglTerminate(dpy);
                return None;
            }

            let mut tex: c_uint = 0;
            glGenTextures(1, &mut tex);
            glActiveTexture(GL_TEXTURE0);
            glBindTexture(GL_TEXTURE_2D, tex);
            // GL_LINEAR is required for analytic Sharp-Bilinear sub-texel blend (and Low snaps to exact texel center)
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
            let init_w = SCREEN_W as c_int;
            let init_h = SCREEN_H as c_int;
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA as c_int,
                init_w,
                init_h,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                ptr::null(),
            );

            let mut out_w: EGLint = win.width().max(1);
            let mut out_h: EGLint = win.height().max(1);
            let _ = eglQuerySurface(dpy, surf, EGL_WIDTH, &mut out_w);
            let _ = eglQuerySurface(dpy, surf, EGL_HEIGHT, &mut out_h);

            let loc_pos = glGetAttribLocation(prog, b"a_pos\0".as_ptr() as *const c_char);
            let loc_uv = glGetAttribLocation(prog, b"a_uv\0".as_ptr() as *const c_char);
            let loc_tex = glGetUniformLocation(prog, b"u_tex\0".as_ptr() as *const c_char);
            let loc_tex_size = glGetUniformLocation(prog, b"u_tex_size\0".as_ptr() as *const c_char);
            let loc_out_size = glGetUniformLocation(prog, b"u_out_size\0".as_ptr() as *const c_char);
            let loc_quality = glGetUniformLocation(prog, b"u_quality\0".as_ptr() as *const c_char);

            log::info!(
                "OpenGL ES Sharp-Bilinear GPU presenter initialized: native {}x{} (init virtual {}x{})",
                out_w, out_h, init_w, init_h
            );

            Some(Self {
                dpy,
                ctx,
                surf,
                prog,
                tex,
                tex_w: init_w,
                tex_h: init_h,
                loc_pos,
                loc_uv,
                loc_tex,
                loc_tex_size,
                loc_out_size,
                loc_quality,
                out_w: out_w.max(1),
                out_h: out_h.max(1),
            })
        }
    }

    fn present(&mut self, frame: &Frame, quality: u8) {
        unsafe {
            let mut qw: EGLint = self.out_w;
            let mut qh: EGLint = self.out_h;
            if eglQuerySurface(self.dpy, self.surf, EGL_WIDTH, &mut qw) != 0 && qw > 0 {
                self.out_w = qw;
            }
            if eglQuerySurface(self.dpy, self.surf, EGL_HEIGHT, &mut qh) != 0 && qh > 0 {
                self.out_h = qh;
            }
            // Keep the 16:9 frame undistorted: fit it inside the surface and
            // fill the rest with black bars. This also keeps the picture clear
            // of notches and camera holes on 19.5:9 / 20:9 phones.
            let (vx, vy, vw, vh) = fit_rect(self.out_w, self.out_h, frame.w as i32, frame.h as i32);
            glViewport(0, 0, self.out_w, self.out_h);
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glViewport(vx, vy, vw, vh);

            glUseProgram(self.prog);
            glActiveTexture(GL_TEXTURE0);
            glBindTexture(GL_TEXTURE_2D, self.tex);
            let fw = frame.w as c_int;
            let fh = frame.h as c_int;
            if fw != self.tex_w || fh != self.tex_h {
                self.tex_w = fw;
                self.tex_h = fh;
                glTexImage2D(
                    GL_TEXTURE_2D,
                    0,
                    GL_RGBA as c_int,
                    self.tex_w,
                    self.tex_h,
                    0,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    frame.px.as_ptr() as *const c_void,
                );
            } else {
                glTexSubImage2D(
                    GL_TEXTURE_2D,
                    0,
                    0,
                    0,
                    self.tex_w,
                    self.tex_h,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    frame.px.as_ptr() as *const c_void,
                );
            }

            glUniform1i(self.loc_tex, 0);
            glUniform2f(self.loc_tex_size, self.tex_w as f32, self.tex_h as f32);
            glUniform2f(self.loc_out_size, vw as f32, vh as f32);
            glUniform1i(self.loc_quality, quality as c_int);

            // Fullscreen quad: (x, y, u, v) with top-down V matching Frame layout
            const QUAD: [f32; 16] = [
                -1.0,  1.0, 0.0, 0.0,
                -1.0, -1.0, 0.0, 1.0,
                 1.0,  1.0, 1.0, 0.0,
                 1.0, -1.0, 1.0, 1.0,
            ];
            let stride = (4 * std::mem::size_of::<f32>()) as c_int;
            if self.loc_pos >= 0 {
                glEnableVertexAttribArray(self.loc_pos as c_uint);
                glVertexAttribPointer(self.loc_pos as c_uint, 2, GL_FLOAT, GL_FALSE, stride, QUAD.as_ptr() as *const c_void);
            }
            if self.loc_uv >= 0 {
                glEnableVertexAttribArray(self.loc_uv as c_uint);
                glVertexAttribPointer(self.loc_uv as c_uint, 2, GL_FLOAT, GL_FALSE, stride, QUAD.as_ptr().add(2) as *const c_void);
            }
            glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
            let _ = eglSwapBuffers(self.dpy, self.surf);
        }
    }
}

impl Drop for GlPresenter {
    fn drop(&mut self) {
        unsafe {
            let _ = eglMakeCurrent(self.dpy, self.surf, self.surf, self.ctx);
            if self.tex != 0 {
                glDeleteTextures(1, &self.tex);
            }
            if self.prog != 0 {
                glDeleteProgram(self.prog);
            }
            let _ = eglMakeCurrent(self.dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
            if self.surf != EGL_NO_SURFACE {
                let _ = eglDestroySurface(self.dpy, self.surf);
            }
            if self.ctx != EGL_NO_CONTEXT {
                let _ = eglDestroyContext(self.dpy, self.ctx);
            }
            if self.dpy != EGL_NO_DISPLAY {
                let _ = eglTerminate(self.dpy);
            }
        }
    }
}

// =========================================================================
// Asset IO, Touch Coordinate Mapping, and Fallback Software Presentation
// =========================================================================

struct ApkIo(ndk::asset::AssetManager);

impl AssetIo for ApkIo {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let c = CString::new(path).map_err(|e| e.to_string())?;
        let mut a = self.0.open(&c).ok_or_else(|| format!("asset not found: {}", path))?;
        let mut v = Vec::with_capacity(a.length());
        a.read_to_end(&mut v).map_err(|e| format!("{}: {}", path, e))?;
        Ok(v)
    }
}

/// Largest rectangle with the frame's aspect ratio that fits inside
/// `out_w` x `out_h`, centred. Returns (x, y, w, h) in surface pixels.
fn fit_rect(out_w: i32, out_h: i32, src_w: i32, src_h: i32) -> (i32, i32, i32, i32) {
    let ow = out_w.max(1) as f32;
    let oh = out_h.max(1) as f32;
    let sw = src_w.max(1) as f32;
    let sh = src_h.max(1) as f32;
    let s = (ow / sw).min(oh / sh);
    let w = ((sw * s).round() as i32).clamp(1, out_w.max(1));
    let h = ((sh * s).round() as i32).clamp(1, out_h.max(1));
    ((out_w.max(1) - w) / 2, (out_h.max(1) - h) / 2, w, h)
}

/// Maps raw window pixels to the virtual 480x270 screen.
///
/// The picture is letterboxed (see `fit_rect`), so touches are mapped through
/// the fitted rectangle, not the whole window. Touches on the black bars are
/// clamped to the nearest edge of the game area.
#[derive(Clone, Copy, Debug)]
struct View {
    win_w: f32,
    win_h: f32,
    buf_w: i32,
    buf_h: i32,
    off_x: i32,
    off_y: i32,
    fit_x: f32,
    fit_y: f32,
    fit_w: f32,
    fit_h: f32,
}

impl View {
    fn new(win_w: i32, win_h: i32) -> View {
        let ww = win_w.max(1);
        let wh = win_h.max(1);
        let (fx, fy, fw, fh) = fit_rect(ww, wh, SCREEN_W as i32, SCREEN_H as i32);
        // Software fallback: widen (or heighten) the buffer to the window's
        // aspect ratio and centre the 480x270 frame in it.
        let (buf_w, buf_h) = if ww * (SCREEN_H as i32) >= wh * (SCREEN_W as i32) {
            (((SCREEN_H as i64 * ww as i64) / wh as i64).max(SCREEN_W as i64) as i32, SCREEN_H as i32)
        } else {
            (SCREEN_W as i32, ((SCREEN_W as i64 * wh as i64) / ww as i64).max(SCREEN_H as i64) as i32)
        };
        View {
            win_w: ww as f32,
            win_h: wh as f32,
            buf_w,
            buf_h,
            off_x: (buf_w - SCREEN_W as i32) / 2,
            off_y: (buf_h - SCREEN_H as i32) / 2,
            fit_x: fx as f32,
            fit_y: fy as f32,
            fit_w: fw as f32,
            fit_h: fh as f32,
        }
    }

    fn to_virtual(&self, x: f32, y: f32) -> (f32, f32) {
        let bx = (x - self.fit_x) * SCREEN_W as f32 / self.fit_w;
        let by = (y - self.fit_y) * SCREEN_H as f32 / self.fit_h;
        (bx.clamp(0.0, SCREEN_W as f32 - 0.01), by.clamp(0.0, SCREEN_H as f32 - 0.01))
    }
}

fn present_software(win: &NativeWindow, view: &View, frame: &Frame) {
    let Ok(mut guard) = win.lock(None) else { return };
    let stride = guard.stride() as usize;
    let w = guard.width() as usize;
    let h = guard.height() as usize;
    let Some(bytes) = guard.bytes() else { return };
    let len = bytes.len() / 4;
    if len == 0 || stride == 0 || frame.w == 0 || frame.h == 0 {
        return;
    }
    let px: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(bytes.as_mut_ptr() as *mut u32, len) };
    let ox = (view.off_x.max(0) as usize).min(w);
    let oy = (view.off_y.max(0) as usize).min(h);
    let copy_w = SCREEN_W.min(w.saturating_sub(ox));
    let copy_h = SCREEN_H.min(h.saturating_sub(oy));
    if copy_w == 0 || copy_h == 0 {
        return;
    }

    // Black bars around the centred frame.
    for y in 0..h {
        let row = y * stride;
        if row + w > px.len() {
            break;
        }
        if y < oy || y >= oy + copy_h {
            px[row..row + w].fill(0xFF00_0000);
        } else {
            px[row..row + ox].fill(0xFF00_0000);
            px[row + ox + copy_w..row + w].fill(0xFF00_0000);
        }
    }

    if frame.w == copy_w && frame.h == copy_h {
        for vy in 0..copy_h {
            let dy = oy + vy;
            let row = dy * stride;
            if row + ox + copy_w > px.len() {
                break;
            }
            let src = &frame.px[vy * frame.w..vy * frame.w + copy_w];
            px[row + ox..row + ox + copy_w].copy_from_slice(src);
        }
    } else {
        for vy in 0..copy_h {
            let dy = oy + vy;
            let row = dy * stride;
            if row + ox + copy_w > px.len() {
                break;
            }
            let sy = (vy * frame.h / copy_h).min(frame.h - 1);
            let srow = sy * frame.w;
            for vx in 0..copy_w {
                let sx = (vx * frame.w / copy_w).min(frame.w - 1);
                px[row + ox + vx] = frame.px[srow + sx];
            }
        }
    }
}

fn configure_window(w: &NativeWindow) -> (View, Option<GlPresenter>) {
    let v = View::new(w.width(), w.height());
    // Prefer native-resolution OpenGL ES Sharp-Bilinear GPU presenter; fallback to software buffer only if EGL fails.
    if let Some(gl) = GlPresenter::new(w) {
        (v, Some(gl))
    } else {
        log::warn!("EGL init unavailable — falling back to ANativeWindow software presenter");
        let _ = w.set_buffers_geometry(v.buf_w, v.buf_h, Some(HardwareBufferFormat::R8G8B8A8_UNORM));
        (v, None)
    }
}

fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Disaster2D"),
    );
    std::panic::set_hook(Box::new(|info| log::error!("PANIC: {}", info)));
}

fn keycode_to_name(k: Keycode) -> Option<&'static str> {
    match k {
        Keycode::A => Some("A"),
        Keycode::B => Some("B"),
        Keycode::C => Some("C"),
        Keycode::D => Some("D"),
        Keycode::E => Some("E"),
        Keycode::F => Some("F"),
        Keycode::G => Some("G"),
        Keycode::H => Some("H"),
        Keycode::I => Some("I"),
        Keycode::J => Some("J"),
        Keycode::K => Some("K"),
        Keycode::L => Some("L"),
        Keycode::M => Some("M"),
        Keycode::N => Some("N"),
        Keycode::O => Some("O"),
        Keycode::P => Some("P"),
        Keycode::Q => Some("Q"),
        Keycode::R => Some("R"),
        Keycode::S => Some("S"),
        Keycode::T => Some("T"),
        Keycode::U => Some("U"),
        Keycode::V => Some("V"),
        Keycode::W => Some("W"),
        Keycode::X => Some("X"),
        Keycode::Y => Some("Y"),
        Keycode::Z => Some("Z"),
        Keycode::Keycode0 => Some("0"),
        Keycode::Keycode1 => Some("1"),
        Keycode::Keycode2 => Some("2"),
        Keycode::Keycode3 => Some("3"),
        Keycode::Keycode4 => Some("4"),
        Keycode::Keycode5 => Some("5"),
        Keycode::Keycode6 => Some("6"),
        Keycode::Keycode7 => Some("7"),
        Keycode::Keycode8 => Some("8"),
        Keycode::Keycode9 => Some("9"),
        Keycode::Space => Some("SPACE"),
        Keycode::ShiftLeft | Keycode::ShiftRight => Some("SHIFT"),
        Keycode::CtrlLeft | Keycode::CtrlRight => Some("CTRL"),
        Keycode::AltLeft | Keycode::AltRight => Some("ALT"),
        Keycode::Tab => Some("TAB"),
        Keycode::Enter | Keycode::NumpadEnter => Some("ENTER"),
        Keycode::Escape => Some("ESC"),
        Keycode::DpadUp => Some("UP"),
        Keycode::DpadDown => Some("DOWN"),
        Keycode::DpadLeft => Some("LEFT"),
        Keycode::DpadRight => Some("RIGHT"),
        _ => None,
    }
}


/// The phone's own keyboard, through a small dialog in MainActivity.
/// Raw JNI by function-table index (the indices are fixed by the JNI spec).
mod ime {
    use std::ffi::{c_char, c_void, CString};

    type Env = *mut *const *const c_void;
    type Vm = *mut *const *const c_void;

    const EXCEPTION_CLEAR: usize = 17;
    const DELETE_LOCAL_REF: usize = 23;
    const GET_OBJECT_CLASS: usize = 31;
    const GET_METHOD_ID: usize = 33;
    const CALL_OBJECT_METHOD_A: usize = 36;
    const CALL_VOID_METHOD_A: usize = 63;
    const NEW_STRING_UTF: usize = 167;
    const GET_STRING_UTF_CHARS: usize = 169;
    const RELEASE_STRING_UTF_CHARS: usize = 170;
    const EXCEPTION_CHECK: usize = 228;
    const VM_ATTACH_CURRENT_THREAD: usize = 4;
    const VM_GET_ENV: usize = 6;
    const JNI_VERSION_1_6: i32 = 0x0001_0006;

    #[repr(C)]
    #[derive(Clone, Copy)]
    union JValue {
        l: *mut c_void,
        i: i32,
        z: u8,
    }

    unsafe fn f(env: Env, idx: usize) -> *const c_void {
        *(*env).add(idx)
    }

    unsafe fn env_for(vm: *mut c_void) -> Option<Env> {
        if vm.is_null() {
            return None;
        }
        let vm = vm as Vm;
        let get_env: unsafe extern "system" fn(Vm, *mut Env, i32) -> i32 =
            std::mem::transmute(*(*vm).add(VM_GET_ENV));
        let mut env: Env = std::ptr::null_mut();
        if get_env(vm, &mut env, JNI_VERSION_1_6) == 0 && !env.is_null() {
            return Some(env);
        }
        let attach: unsafe extern "system" fn(Vm, *mut Env, *mut c_void) -> i32 =
            std::mem::transmute(*(*vm).add(VM_ATTACH_CURRENT_THREAD));
        if attach(vm, &mut env, std::ptr::null_mut()) == 0 && !env.is_null() {
            Some(env)
        } else {
            None
        }
    }

    unsafe fn clear_exception(env: Env) -> bool {
        let check: unsafe extern "system" fn(Env) -> u8 = std::mem::transmute(f(env, EXCEPTION_CHECK));
        if check(env) != 0 {
            let clear: unsafe extern "system" fn(Env) = std::mem::transmute(f(env, EXCEPTION_CLEAR));
            clear(env);
            true
        } else {
            false
        }
    }

    unsafe fn method(env: Env, obj: *mut c_void, name: &str, sig: &str) -> Option<*mut c_void> {
        let get_class: unsafe extern "system" fn(Env, *mut c_void) -> *mut c_void =
            std::mem::transmute(f(env, GET_OBJECT_CLASS));
        let get_mid: unsafe extern "system" fn(Env, *mut c_void, *const c_char, *const c_char) -> *mut c_void =
            std::mem::transmute(f(env, GET_METHOD_ID));
        let del: unsafe extern "system" fn(Env, *mut c_void) = std::mem::transmute(f(env, DELETE_LOCAL_REF));
        let cls = get_class(env, obj);
        if cls.is_null() {
            clear_exception(env);
            return None;
        }
        let n = CString::new(name).ok()?;
        let sg = CString::new(sig).ok()?;
        let mid = get_mid(env, cls, n.as_ptr(), sg.as_ptr());
        del(env, cls);
        if mid.is_null() || clear_exception(env) {
            return None;
        }
        Some(mid)
    }

    unsafe fn new_string(env: Env, s: &str) -> *mut c_void {
        let new_str: unsafe extern "system" fn(Env, *const c_char) -> *mut c_void =
            std::mem::transmute(f(env, NEW_STRING_UTF));
        let clean: String = s.chars().filter(|c| *c != '\0').collect();
        match CString::new(clean) {
            Ok(c) => new_str(env, c.as_ptr()),
            Err(_) => std::ptr::null_mut(),
        }
    }

    /// Opens the dialog. False when the Java side is missing or failed.
    pub fn show(
        vm: *mut c_void,
        activity: *mut c_void,
        title: &str,
        initial: &str,
        max_len: usize,
        password: bool,
        ok: &str,
        cancel: &str,
    ) -> bool {
        unsafe {
            if activity.is_null() {
                return false;
            }
            let env = match env_for(vm) {
                Some(e) => e,
                None => return false,
            };
            let mid = match method(env, activity, "showTextInput", "(Ljava/lang/String;Ljava/lang/String;IZLjava/lang/String;Ljava/lang/String;)V") {
                Some(m) => m,
                None => return false,
            };
            let jt = new_string(env, title);
            let ji = new_string(env, initial);
            let jo = new_string(env, ok);
            let jc = new_string(env, cancel);
            let args = [
                JValue { l: jt },
                JValue { l: ji },
                JValue { i: max_len as i32 },
                JValue { z: password as u8 },
                JValue { l: jo },
                JValue { l: jc },
            ];
            let call: unsafe extern "system" fn(Env, *mut c_void, *mut c_void, *const JValue) =
                std::mem::transmute(f(env, CALL_VOID_METHOD_A));
            call(env, activity, mid, args.as_ptr());
            let failed = clear_exception(env);
            let del: unsafe extern "system" fn(Env, *mut c_void) = std::mem::transmute(f(env, DELETE_LOCAL_REF));
            if !jt.is_null() { del(env, jt); }
            if !ji.is_null() { del(env, ji); }
            if !jo.is_null() { del(env, jo); }
            if !jc.is_null() { del(env, jc); }
            !failed
        }
    }

    pub enum Poll {
        Pending,
        Done(Option<String>),
        Broken,
    }

    pub fn poll(vm: *mut c_void, activity: *mut c_void) -> Poll {
        unsafe {
            let env = match env_for(vm) {
                Some(e) => e,
                None => return Poll::Broken,
            };
            let mid = match method(env, activity, "pollTextInput", "()Ljava/lang/String;") {
                Some(m) => m,
                None => return Poll::Broken,
            };
            let call: unsafe extern "system" fn(Env, *mut c_void, *mut c_void, *const JValue) -> *mut c_void =
                std::mem::transmute(f(env, CALL_OBJECT_METHOD_A));
            let js = call(env, activity, mid, std::ptr::null());
            if clear_exception(env) {
                return Poll::Broken;
            }
            if js.is_null() {
                return Poll::Pending;
            }
            let get_chars: unsafe extern "system" fn(Env, *mut c_void, *mut u8) -> *const c_char =
                std::mem::transmute(f(env, GET_STRING_UTF_CHARS));
            let rel_chars: unsafe extern "system" fn(Env, *mut c_void, *const c_char) =
                std::mem::transmute(f(env, RELEASE_STRING_UTF_CHARS));
            let del: unsafe extern "system" fn(Env, *mut c_void) = std::mem::transmute(f(env, DELETE_LOCAL_REF));
            let p = get_chars(env, js, std::ptr::null_mut());
            let text = if p.is_null() {
                clear_exception(env);
                String::new()
            } else {
                let t = String::from_utf8_lossy(std::ffi::CStr::from_ptr(p).to_bytes()).into_owned();
                rel_chars(env, js, p);
                t
            };
            del(env, js);
            match text.strip_prefix('1') {
                Some(rest) => Poll::Done(Some(rest.to_string())),
                None => Poll::Done(None),
            }
        }
    }
}

#[no_mangle]
fn android_main(app: AndroidApp) {
    init_logging();
    log::info!("Disaster 2D (Rust + GLES Sharp-Bilinear) starting (Android 7-17)");

    let io: Rc<dyn AssetIo> = Rc::new(ApkIo(app.asset_manager()));
    let mut game = match Game::new(io) {
        Ok(g) => g,
        Err(e) => {
            log::error!("game init failed: {}", e);
            return;
        }
    };
    if let Some(dir) = app.internal_data_path() {
        game.enable_persistence(dir.join("disaster_settings.json"));
    }
    game.system_ime = true;
    let mut ime_waiting: Option<TextField> = None;
    let audio_stream = if game.sound.enabled {
        audio_out::start(game.sound.queue.clone())
    } else {
        None
    };

    let mut frame = Frame::new();
    let mut window: Option<NativeWindow> = None;
    let mut gl: Option<GlPresenter> = None;
    let mut view: Option<View> = None;
    let mut touches: HashMap<i32, (f32, f32)> = HashMap::new();
    let mut pending_tap: Option<(f32, f32)> = None;
    let mut held_keys: HashSet<&'static str> = HashSet::new();
    let mut pending_key_down: Option<&'static str> = None;
    let mut back_pressed = false;
    let mut quit = false;
    let mut resumed = true;
    let step = Duration::from_micros(16_667);
    const MAX_CATCH_UP: u32 = 5;
    let mut next = Instant::now();

    let fs_flags = WindowManagerFlags::FULLSCREEN | WindowManagerFlags::KEEP_SCREEN_ON;
    app.set_window_flags(fs_flags, WindowManagerFlags::empty());

    while !quit {
        let timeout = if window.is_some() && resumed {
            Some(Duration::from_millis(0))
        } else {
            Some(Duration::from_millis(50))
        };
        app.poll_events(timeout, |ev| {
            if let PollEvent::Main(m) = ev {
                match m {
                    MainEvent::InitWindow { .. } => {
                        resumed = true;
                        gl = None;
                        if let Some(w) = app.native_window() {
                            let (v, mut g) = configure_window(&w);
                            game.render(&mut frame);
                            if let Some(ref mut gp) = g {
                                gp.present(&frame, game.graphics_quality.as_u8());
                            } else {
                                present_software(&w, &v, &frame);
                            }
                            view = Some(v);
                            gl = g;
                            window = Some(w);
                            next = Instant::now();
                        }
                    }
                    MainEvent::TerminateWindow { .. } => {
                        gl = None;
                        window = None;
                        view = None;
                        touches.clear();
                        held_keys.clear();
                    }
                    MainEvent::WindowResized { .. } => {
                        if let Some(w) = app.native_window() {
                            view = Some(View::new(w.width(), w.height()));
                            if gl.is_none() {
                                let (v, g) = configure_window(&w);
                                view = Some(v);
                                gl = g;
                            }
                            window = Some(w);
                        }
                    }
                    MainEvent::GainedFocus | MainEvent::Resume { .. } => {
                        resumed = true;
                        if let Some(a) = &audio_stream {
                            a.set_paused(false);
                        }
                        next = Instant::now();
                    }
                    MainEvent::LostFocus => {
                        touches.clear();
                        held_keys.clear();
                    }
                    MainEvent::Pause => {
                        resumed = false;
                        touches.clear();
                        held_keys.clear();
                        if let Some(a) = &audio_stream {
                            a.set_paused(true);
                        }
                    }
                    MainEvent::LowMemory => {
                        log::warn!("LowMemory callback: evicting cached textures");
                        game.bank.evict_except(&[]);
                    }
                    MainEvent::Destroy => quit = true,
                    _ => {}
                }
            }
        });

        if let Ok(mut it) = app.input_events_iter() {
            while it.next(|ev| match ev {
                InputEvent::MotionEvent(m) => {
                    let Some(v) = view else { return InputStatus::Handled };
                    match m.action() {
                        MotionAction::Down | MotionAction::PointerDown => {
                            let p = m.pointer_at_index(m.pointer_index());
                            let pos = v.to_virtual(p.x(), p.y());
                            touches.insert(p.pointer_id(), pos);
                            pending_tap = Some(pos);
                        }
                        MotionAction::Move => {
                            for p in m.pointers() {
                                touches.insert(p.pointer_id(), v.to_virtual(p.x(), p.y()));
                            }
                        }
                        MotionAction::Up | MotionAction::PointerUp => {
                            let p = m.pointer_at_index(m.pointer_index());
                            touches.remove(&p.pointer_id());
                        }
                        MotionAction::Cancel => touches.clear(),
                        _ => {}
                    }
                    InputStatus::Handled
                }
                InputEvent::KeyEvent(k) => {
                    if k.key_code() == Keycode::Back {
                        if k.action() == KeyAction::Down {
                            back_pressed = true;
                        }
                        InputStatus::Handled
                    } else if let Some(name) = keycode_to_name(k.key_code()) {
                        match k.action() {
                            KeyAction::Down => {
                                if held_keys.insert(name) {
                                    pending_key_down = Some(name);
                                }
                            }
                            KeyAction::Up => {
                                held_keys.remove(name);
                            }
                            _ => {}
                        }
                        InputStatus::Handled
                    } else {
                        InputStatus::Unhandled
                    }
                }
                _ => InputStatus::Unhandled,
            }) {}
        }

        if window.is_none() || !resumed {
            continue;
        }

        let now = Instant::now();
        let mut ticks = 0;
        // Catch up to MAX_CATCH_UP ticks per drawn frame, so a slow frame
        // lowers the frame rate but never slows the game itself down.
        while now >= next && ticks < MAX_CATCH_UP {
            let held: Vec<(f32, f32)> = touches.values().copied().collect();
            let mut c: Controls = controls_from_touches_with_sens(&held, pending_tap.take(), &game.layout, game.sensitivity_pct);
            if back_pressed {
                back_pressed = false;
                c.back = true;
            }
            if !held_keys.is_empty() {
                let kb = &game.key_bindings;
                if held_keys.contains(kb.move_left.as_str()) { c.left = true; }
                if held_keys.contains(kb.move_right.as_str()) { c.right = true; }
                if held_keys.contains(kb.move_up.as_str()) { c.up = true; }
                if held_keys.contains(kb.move_down.as_str()) { c.down = true; }
                if held_keys.contains(kb.jump.as_str()) { c.a = true; }
                if held_keys.contains(kb.ability_1.as_str()) { c.b = true; }
                if held_keys.contains(kb.ability_2.as_str()) { c.c = true; }
                if held_keys.contains(kb.transform_xx.as_str()) { c.transform_xx = true; }
                if held_keys.contains(kb.emoji.as_str()) { c.emoji_key = true; }
                if held_keys.contains(kb.pause.as_str()) { c.pause_key = true; }
            }
            c.raw_key_pressed = pending_key_down.take();
            game.tick(&c);
            if game.should_exit {
                quit = true;
                break;
            }
            next += step;
            ticks += 1;
        }
        if ticks == MAX_CATCH_UP {
            next = Instant::now();
        }
        if ticks > 0 {
            let vm = app.vm_as_ptr();
            let act = app.activity_as_ptr();
            match ime_waiting {
                None => {
                    if let Some(req) = game.take_text_request() {
                        if ime::show(vm, act, &req.title, &req.initial, req.max_len, req.password, &req.ok, &req.cancel) {
                            ime_waiting = Some(req.field);
                        } else {
                            log::warn!("system keyboard could not open");
                            game.text_input_unavailable(req.field);
                        }
                    }
                }
                Some(field) => match ime::poll(vm, act) {
                    ime::Poll::Pending => {}
                    ime::Poll::Done(value) => {
                        ime_waiting = None;
                        game.finish_text_input(field, value);
                    }
                    ime::Poll::Broken => {
                        ime_waiting = None;
                        game.text_input_unavailable(field);
                    }
                },
            }
        }
        if ticks > 0 {
            game.render(&mut frame);
            if let Some(ref mut gp) = gl {
                gp.present(&frame, game.graphics_quality.as_u8());
            } else if let (Some(w), Some(v)) = (&window, &view) {
                present_software(w, v, &frame);
            }
        } else {
            let wait = next.saturating_duration_since(Instant::now());
            if wait > Duration::from_millis(2) {
                std::thread::sleep(wait - Duration::from_millis(1));
            }
        }
    }
    drop(gl);
    drop(audio_stream);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_mapping_roundtrip() {
        let v = View::new(2400, 1080);
        assert_eq!(v.buf_h, 270);
        let (x, y) = v.to_virtual(1200.0, 540.0);
        assert!((x - 240.0).abs() < 1.5 && (y - 135.0).abs() < 1.5, "{} {}", x, y);
    }
}
