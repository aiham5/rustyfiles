//! Outside Windows there is no Direct3D 11 presenter yet. `Presenter::new` fails (the preview then
//! shows no video surface), and `render_offscreen` scales on the CPU.

use crate::source::Frame;

pub struct Presenter {
    _private: (),
}

impl Presenter {
    pub fn new(_hwnd: isize) -> anyhow::Result<Presenter> {
        anyhow::bail!("video presentation is not available on this platform yet")
    }
    pub fn resize(&mut self, _w: u32, _h: u32) {}
    pub fn present(&mut self, _frame: &Frame) {}
    pub fn redraw(&mut self) {}
}

/// Draws the frame into a w×h RGBA picture on the CPU.
pub fn render_offscreen(frame: &Frame, w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
    let mut px = crate::convert::to_bgra(frame, w, h);
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Ok(px)
}
