//! Nơi vẽ khung hình. Android: ANativeWindow lấy từ Surface (Flutter Texture). Máy tính/test: giữ khung cuối.

use std::sync::{Arc, Mutex};

pub trait VideoSink: Send {
    /// rgba: width*height*4 byte, R,G,B,A.
    fn present(&mut self, rgba: &[u8], width: u32, height: u32);
}

/// Giữ khung hình cuối trong bộ nhớ: test, và nền tảng chưa có Surface riêng (iOS / máy tính) — giao diện
/// tự lấy khung bằng rk_frame_copy.
#[derive(Clone, Default)]
pub struct Headless(pub Arc<Mutex<(Vec<u8>, u32, u32)>>, pub Arc<std::sync::atomic::AtomicU64>);

impl VideoSink for Headless {
    fn present(&mut self, rgba: &[u8], w: u32, h: u32) {
        let mut g = self.0.lock().unwrap();
        g.0.clear();
        g.0.extend_from_slice(rgba);
        g.1 = w;
        g.2 = h;
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Khung hình dùng chung cho rk_frame_copy.
pub fn shared() -> &'static Headless {
    static S: std::sync::OnceLock<Headless> = std::sync::OnceLock::new();
    S.get_or_init(Headless::default)
}

#[cfg(target_os = "android")]
pub mod android {
    //! Vẽ bằng OpenGL ES 2 (EGL) lên Surface của Flutter (SurfaceProducer). Không dùng ANativeWindow_lock vì
    //! Surface của Flutter (ImageReader định dạng PRIVATE) không cho CPU ghi trực tiếp.
    use super::VideoSink;
    use glow::HasContext;
    use khronos_egl as egl;
    use ndk::native_window::NativeWindow;
    use std::sync::Mutex;

    /// Surface hiện tại do Kotlin gửi sang (JNI). None khi màn chơi đóng.
    pub static WINDOW: Mutex<Option<NativeWindow>> = Mutex::new(None);

    struct Gl {
        egl: egl::DynamicInstance<egl::EGL1_4>,
        display: egl::Display,
        context: egl::Context,
        config: egl::Config,
        surface: Option<(egl::Surface, NativeWindow)>,
        gl: glow::Context,
        /// chương trình shader, texture, buffer: tạo khi đã có surface đầu tiên
        res: Option<(glow::Program, glow::Texture, glow::Buffer)>,
        tex_size: (u32, u32),
    }

    pub struct WindowSink {
        gl: Option<Gl>,
        failed: bool,
    }
    // Chỉ dùng trên luồng giả lập (tạo ở luồng chuẩn bị rồi chuyển sang luồng giả lập trước khi gọi EGL lần đầu).
    unsafe impl Send for WindowSink {}

    impl WindowSink {
        pub fn new() -> Self { WindowSink { gl: None, failed: false } }
    }

    const VS: &str = "attribute vec2 pos; varying vec2 uv; void main(){ uv = vec2((pos.x+1.0)*0.5, (1.0-pos.y)*0.5); gl_Position = vec4(pos,0.0,1.0); }";
    const FS: &str = "precision mediump float; varying vec2 uv; uniform sampler2D tex; void main(){ gl_FragColor = texture2D(tex, uv); }";

    unsafe fn init() -> anyhow::Result<Gl> {
        let egl = egl::DynamicInstance::<egl::EGL1_4>::load_required_from_filename("libEGL.so")
            .map_err(|e| anyhow::anyhow!("không nạp được libEGL: {e}"))?;
        let display = egl.get_display(egl::DEFAULT_DISPLAY).ok_or_else(|| anyhow::anyhow!("không có EGL display"))?;
        egl.initialize(display)?;
        let attrs = [egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8,
            egl::RENDERABLE_TYPE, egl::OPENGL_ES2_BIT, egl::SURFACE_TYPE, egl::WINDOW_BIT, egl::NONE];
        let config = egl.choose_first_config(display, &attrs)?.ok_or_else(|| anyhow::anyhow!("không có cấu hình EGL"))?;
        let context = egl.create_context(display, config, None, &[egl::CONTEXT_CLIENT_VERSION, 2, egl::NONE])?;
        egl.make_current(display, None, None, Some(context)).ok();
        let gles = libloading::Library::new("libGLESv2.so").ok();
        let gl = glow::Context::from_loader_function(|name| {
            if let Some(lib) = &gles {
                let cname = std::ffi::CString::new(name).unwrap();
                if let Ok(f) = lib.get::<*const std::ffi::c_void>(cname.as_bytes_with_nul()) {
                    return *f;
                }
            }
            egl.get_proc_address(name).map(|f| f as *const std::ffi::c_void).unwrap_or(std::ptr::null())
        });
        std::mem::forget(gles); // giữ thư viện GLES trong suốt đời tiến trình
        Ok(Gl { egl, display, context, config, surface: None, gl, res: None, tex_size: (0, 0) })
    }

    unsafe fn setup_gl(g: &mut Gl) -> anyhow::Result<()> {
        let gl = &g.gl;
        let compile = |kind, src: &str| -> anyhow::Result<glow::Shader> {
            let s = gl.create_shader(kind).map_err(anyhow::Error::msg)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) { anyhow::bail!("shader: {}", gl.get_shader_info_log(s)); }
            Ok(s)
        };
        let p = gl.create_program().map_err(anyhow::Error::msg)?;
        gl.attach_shader(p, compile(glow::VERTEX_SHADER, VS)?);
        gl.attach_shader(p, compile(glow::FRAGMENT_SHADER, FS)?);
        gl.bind_attrib_location(p, 0, "pos");
        gl.link_program(p);
        if !gl.get_program_link_status(p) { anyhow::bail!("link: {}", gl.get_program_info_log(p)); }
        let vbo = gl.create_buffer().map_err(anyhow::Error::msg)?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let quad: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, std::slice::from_raw_parts(quad.as_ptr() as *const u8, 32), glow::STATIC_DRAW);
        let tex = gl.create_texture().map_err(anyhow::Error::msg)?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        // NEAREST: điểm ảnh sắc nét kiểu máy cũ
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        g.res = Some((p, tex, vbo));
        g.tex_size = (0, 0);
        Ok(())
    }

    impl Drop for WindowSink {
        fn drop(&mut self) {
            if let Some(g) = self.gl.take() {
                unsafe {
                    let _ = g.egl.make_current(g.display, None, None, None);
                    if let Some((s, _)) = g.surface { let _ = g.egl.destroy_surface(g.display, s); }
                    let _ = g.egl.destroy_context(g.display, g.context);
                }
            }
        }
    }

    impl VideoSink for WindowSink {
        fn present(&mut self, rgba: &[u8], w: u32, h: u32) {
            if self.failed { return; }
            let win = WINDOW.lock().unwrap().clone();
            if self.gl.is_none() {
                match unsafe { init() } {
                    Ok(g) => self.gl = Some(g),
                    Err(e) => { log::error!("EGL: {e:#}"); self.failed = true; return; }
                }
            }
            let g = self.gl.as_mut().unwrap();
            unsafe {
                // Surface đổi (đổi kích thước / mở lại màn chơi): tạo lại EGL surface.
                let same = match (&g.surface, &win) { (Some((_, a)), Some(b)) => a.ptr() == b.ptr(), (None, None) => true, _ => false };
                if !same {
                    let _ = g.egl.make_current(g.display, None, None, Some(g.context));
                    if let Some((s, _)) = g.surface.take() { let _ = g.egl.destroy_surface(g.display, s); }
                    if let Some(nw) = win {
                        match g.egl.create_window_surface(g.display, g.config, nw.ptr().as_ptr() as egl::NativeWindowType, None) {
                            Ok(s) => {
                                let first = g.res.is_none();
                                g.surface = Some((s, nw));
                                let _ = g.egl.make_current(g.display, Some(s), Some(s), Some(g.context));
                                let _ = g.egl.swap_interval(g.display, 0);
                                if first {
                                    if let Err(e) = setup_gl(g) { log::error!("GL: {e:#}"); self.failed = true; return; }
                                }
                            }
                            Err(e) => { log::warn!("EGL surface: {e}"); return; }
                        }
                    }
                }
                let Some((surf, _)) = g.surface.as_ref().map(|(s, w)| (*s, w.clone())) else { return };
                let Some((program, texture, vbo)) = g.res else { return };
                let sw = g.egl.query_surface(g.display, surf, egl::WIDTH).unwrap_or(w as i32);
                let sh = g.egl.query_surface(g.display, surf, egl::HEIGHT).unwrap_or(h as i32);
                let gl = &g.gl;
                gl.viewport(0, 0, sw, sh);
                gl.clear_color(0.0, 0.0, 0.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.use_program(Some(program));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                if g.tex_size != (w, h) {
                    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, w as i32, h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, Some(rgba));
                    g.tex_size = (w, h);
                } else {
                    gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(rgba));
                }
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                gl.enable_vertex_attrib_array(0);
                gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                let _ = g.egl.swap_buffers(g.display, surf);
            }
        }
    }
}
