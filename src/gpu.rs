//! Draws ink with OpenGL.
//!
//! Each page's strokes sit in buffers on the graphics card in page coordinates. Scrolling and
//! zooming change only two numbers, so they stay smooth however much is written.

use crate::ink::{Shape, Stroke, Vertex};
use eframe::egui;
use glow::HasContext;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const VERTEX_SHADER: &str = r#"#version 330
layout(location = 0) in vec2 pos;
layout(location = 1) in vec2 normal;
layout(location = 2) in float radius;
layout(location = 3) in vec2 edge;
layout(location = 4) in vec4 color;
uniform vec2 screen;
uniform vec2 offset;
uniform float scale;
out vec2 at;
out float half_width;
out vec4 ink;
void main() {
    half_width = radius * scale;
    float reach = half_width + 1.0;
    vec2 tangent = vec2(normal.y, -normal.x);
    vec2 p = offset + pos * scale + (normal * edge.x + tangent * edge.y) * reach;
    at = edge * reach;
    ink = color;
    gl_Position = vec4(p.x / screen.x * 2.0 - 1.0, 1.0 - p.y / screen.y * 2.0, 0.0, 1.0);
}"#;

// mode 0: ink. 1: highlighter on light paper (darkens, so black writing stays black).
// 2: highlighter on dark paper (lightens). Neither builds up where a stroke crosses itself.
const FRAGMENT_SHADER: &str = r#"#version 330
in vec2 at;
in float half_width;
in vec4 ink;
uniform int mode;
out vec4 result;
void main() {
    float d = length(at);
    float cover = clamp(min(d + 0.5, half_width) - max(d - 0.5, -half_width), 0.0, 1.0);
    if (mode == 0) result = vec4(ink.rgb, 1.0) * (ink.a * cover);
    else if (mode == 1) result = vec4(mix(vec3(1.0), ink.rgb, ink.a * cover), 1.0);
    else result = vec4(ink.rgb * (ink.a * cover), 1.0);
}"#;

/// One page (or a group of strokes) to draw this frame. Positions are in physical pixels.
#[derive(Clone)]
pub struct Batch {
    /// Names the buffers to reuse next frame: a page id, or e.g. "live".
    pub key: String,
    pub strokes: Vec<Arc<Stroke>>,
    /// Where the page's top left corner is on screen, and pixels per point.
    pub offset: [f32; 2],
    pub scale: f32,
    /// Nothing is drawn outside this rectangle: x0, y0, x1, y1.
    pub clip: [f32; 4],
    pub dark_paper: bool,
}

struct Buffers {
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    vertex_room: usize,
    index_room: usize,
    vertex_count: usize,
    index_count: usize,
}

impl Buffers {
    unsafe fn new(gl: &glow::Context) -> Buffers {
        unsafe {
            let vao = gl.create_vertex_array().unwrap();
            let vertices = gl.create_buffer().unwrap();
            let indices = gl.create_buffer().unwrap();
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
            let stride = size_of::<Vertex>() as i32;
            for (i, size, at) in [(0, 2, 0), (1, 2, 8), (2, 1, 16), (3, 2, 20)] {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, size, glow::FLOAT, false, stride, at);
            }
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 4, glow::UNSIGNED_BYTE, true, stride, 28);
            Buffers { vao, vertices, indices, vertex_room: 0, index_room: 0, vertex_count: 0, index_count: 0 }
        }
    }

    /// Adds shapes behind what is there. False: no room, start over with `fill`.
    unsafe fn append(&mut self, gl: &glow::Context, shapes: &[&Shape]) -> bool {
        let (v, i) = joined(shapes, self.vertex_count as u32);
        if self.vertex_count + v.len() > self.vertex_room || self.index_count + i.len() > self.index_room {
            return false;
        }
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, (self.vertex_count * size_of::<Vertex>()) as i32, bytes(&v));
            gl.buffer_sub_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, (self.index_count * 4) as i32, bytes(&i));
        }
        self.vertex_count += v.len();
        self.index_count += i.len();
        true
    }

    unsafe fn fill(&mut self, gl: &glow::Context, shapes: &[&Shape]) {
        let v: usize = shapes.iter().map(|s| s.vertices.len()).sum();
        let i: usize = shapes.iter().map(|s| s.indices.len()).sum();
        (self.vertex_count, self.index_count) = (0, 0);
        if v > self.vertex_room || i > self.index_room {
            // Half as much again, so writing on doesn't refill every time.
            (self.vertex_room, self.index_room) = (v + v / 2 + 4096, i + i / 2 + 8192);
            unsafe {
                gl.bind_vertex_array(Some(self.vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
                gl.buffer_data_size(glow::ARRAY_BUFFER, (self.vertex_room * size_of::<Vertex>()) as i32, glow::DYNAMIC_DRAW);
                gl.buffer_data_size(glow::ELEMENT_ARRAY_BUFFER, (self.index_room * 4) as i32, glow::DYNAMIC_DRAW);
            }
        }
        unsafe { self.append(gl, shapes) };
    }

    unsafe fn delete(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
            gl.delete_buffer(self.indices);
        }
    }
}

fn joined(shapes: &[&Shape], first: u32) -> (Vec<Vertex>, Vec<u32>) {
    let (mut v, mut i) = (vec![], vec![]);
    for s in shapes {
        let base = first + v.len() as u32;
        v.extend_from_slice(&s.vertices);
        i.extend(s.indices.iter().map(|k| k + base));
    }
    (v, i)
}

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    // Vertex is repr(C) of f32 and u8 without padding (checked in the tests), u32 is plain.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

struct Uploaded {
    /// What the buffers hold. Keeping the strokes alive makes comparing addresses safe.
    strokes: Vec<Arc<Stroke>>,
    highlighter: Buffers,
    ink: Buffers,
    last_used: u64,
}

#[derive(Default)]
struct State {
    program: Option<glow::Program>,
    pages: HashMap<String, Uploaded>,
    frame: u64,
}

/// Shared handle; cloning is cheap.
#[derive(Clone, Default)]
pub struct Renderer(Arc<Mutex<State>>);

impl Renderer {
    /// Queues the batches behind whatever `painter` has drawn so far.
    pub fn paint(&self, painter: &egui::Painter, rect: egui::Rect, batches: Vec<Batch>) {
        let state = self.0.clone();
        let callback = eframe::egui_glow::CallbackFn::new(move |info, painter| {
            let clip = info.clip_rect_in_pixels();
            let limit = [
                clip.left_px as f32,
                clip.top_px as f32,
                (clip.left_px + clip.width_px) as f32,
                (clip.top_px + clip.height_px) as f32,
            ];
            unsafe { state.lock().unwrap().draw(painter.gl(), info.screen_size_px, limit, &batches) };
        });
        painter.add(egui::PaintCallback { rect, callback: Arc::new(callback) });
    }
}

impl State {
    unsafe fn draw(&mut self, gl: &glow::Context, screen: [u32; 2], limit: [f32; 4], batches: &[Batch]) {
        unsafe {
            let program = *self.program.get_or_insert_with(|| compile(gl));
            self.frame += 1;
            gl.use_program(Some(program));
            gl.viewport(0, 0, screen[0] as i32, screen[1] as i32);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);
            gl.enable(glow::BLEND);
            gl.enable(glow::SCISSOR_TEST);
            let place = |name: &str| gl.get_uniform_location(program, name);
            gl.uniform_2_f32(place("screen").as_ref(), screen[0] as f32, screen[1] as f32);
            for b in batches {
                self.upload(gl, b);
                let page = &self.pages[&b.key];
                let x0 = b.clip[0].max(limit[0]).round() as i32;
                let y0 = b.clip[1].max(limit[1]).round() as i32;
                let x1 = b.clip[2].min(limit[2]).round() as i32;
                let y1 = b.clip[3].min(limit[3]).round() as i32;
                if x1 <= x0 || y1 <= y0 {
                    continue;
                }
                gl.scissor(x0, screen[1] as i32 - y1, x1 - x0, y1 - y0);
                gl.uniform_2_f32(place("offset").as_ref(), b.offset[0], b.offset[1]);
                gl.uniform_1_f32(place("scale").as_ref(), b.scale);
                for (buffers, highlighter) in [(&page.highlighter, true), (&page.ink, false)] {
                    if buffers.index_count == 0 {
                        continue;
                    }
                    let mode = match (highlighter, b.dark_paper) {
                        (false, _) => 0,
                        (true, false) => 1,
                        (true, true) => 2,
                    };
                    gl.uniform_1_i32(place("mode").as_ref(), mode);
                    gl.blend_equation([glow::FUNC_ADD, glow::MIN, glow::MAX][mode as usize]);
                    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    gl.bind_vertex_array(Some(buffers.vao));
                    gl.draw_elements(glow::TRIANGLES, buffers.index_count as i32, glow::UNSIGNED_INT, 0);
                }
            }
            gl.blend_equation(glow::FUNC_ADD);
            gl.bind_vertex_array(None);
            // Pages that haven't been on screen for a while give their memory back.
            let frame = self.frame;
            self.pages.retain(|_, p| {
                let keep = frame - p.last_used < 600;
                if !keep {
                    p.highlighter.delete(gl);
                    p.ink.delete(gl);
                }
                keep
            });
        }
    }

    unsafe fn upload(&mut self, gl: &glow::Context, b: &Batch) {
        let page = self.pages.entry(b.key.clone()).or_insert_with(|| unsafe {
            Uploaded { strokes: vec![], highlighter: Buffers::new(gl), ink: Buffers::new(gl), last_used: 0 }
        });
        page.last_used = self.frame;
        let same = page.strokes.iter().zip(&b.strokes).take_while(|(a, b)| Arc::ptr_eq(a, b)).count();
        let only_added = same == page.strokes.len();
        if only_added && b.strokes.len() == same {
            return;
        }
        let new = &b.strokes[if only_added { same } else { 0 }..];
        for (buffers, highlighter) in [(&mut page.highlighter, true), (&mut page.ink, false)] {
            let pick = |from: &[Arc<Stroke>]| -> Vec<Arc<Stroke>> {
                from.iter().filter(|s| s.is_highlighter() == highlighter).cloned().collect()
            };
            let added = pick(new);
            let shapes: Vec<&Shape> = added.iter().map(|s| &s.shape).collect();
            unsafe {
                if only_added && (shapes.is_empty() || buffers.append(gl, &shapes)) {
                    continue;
                }
                let all = pick(&b.strokes);
                buffers.fill(gl, &all.iter().map(|s| &s.shape).collect::<Vec<_>>());
            }
        }
        page.strokes = b.strokes.clone();
    }
}

unsafe fn compile(gl: &glow::Context) -> glow::Program {
    unsafe {
        let program = gl.create_program().unwrap();
        for (kind, source) in [(glow::VERTEX_SHADER, VERTEX_SHADER), (glow::FRAGMENT_SHADER, FRAGMENT_SHADER)] {
            let shader = gl.create_shader(kind).unwrap();
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            assert!(gl.get_shader_compile_status(shader), "{}", gl.get_shader_info_log(shader));
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        assert!(gl.get_program_link_status(program), "{}", gl.get_program_info_log(program));
        program
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn vertex_layout_matches_the_shader() {
        use crate::ink::Vertex;
        assert_eq!(size_of::<Vertex>(), 32);
        assert_eq!(std::mem::offset_of!(Vertex, radius), 16);
        assert_eq!(std::mem::offset_of!(Vertex, side), 20);
        assert_eq!(std::mem::offset_of!(Vertex, color), 28);
    }
}
