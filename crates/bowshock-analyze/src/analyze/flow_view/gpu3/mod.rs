//! The GPU side of the 3D flow scene: the wall mesh and cut sheets of a [`Prepared3`] drawn with depth into a 4x MSAA offscreen texture, composited over the widget.
//! The wall mesh goes up once per picture and each sheet when built; camera, scalars, ranges and symmetry tiles are one uniform block, and a tile is an instance.

mod pipeline;
#[cfg(test)]
mod tests;

use super::map::{self, LUT};
use super::scene3::{Prepared3, Scalar3, SheetDraw, WallScalar, Window};
use bowshock_ui::camera::Camera;
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Rectangle, Size};
use pipeline::Pipeline;
use std::sync::Arc;

/// Most tiles one draw takes (the uniform block holds this many).
pub const MAX_TILES: usize = 256;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms {
    pub view_proj: [[f32; 4]; 4],
    /// World position of the eye.
    pub eye: [f32; 4],
    /// Wall colour range `lo`, `hi`; the wall scalar's index; unused.
    pub wall: [f32; 4],
    /// Sheet colour range `lo`, `hi`; the sheet scalar's index; unused.
    pub sheet: [f32; 4],
    /// The window the sheets are clipped to: axial range `lo`, `hi`, largest radius, unused.
    pub window: [f32; 4],
    pub wall_lut: [[f32; 4]; LUT],
    pub sheet_lut: [[f32; 4]; LUT],
    /// The rows of each tile's matrix.
    pub tiles: [[[f32; 4]; 3]; MAX_TILES],
}

/// What one frame of the scene shows.
#[derive(Debug, Clone)]
pub struct View3 {
    pub camera: Camera,
    pub scalar: Scalar3,
    pub wall_scalar: WallScalar,
    /// The cut sheets drawn, already built, each with the tiles it is drawn in.
    pub sheets: Vec<SheetDraw>,
    /// What the sheets are clipped to.
    pub window: Window,
    /// The colour range of the sheet scalar and of the wall scalar in use.
    pub sheet_range: (f32, f32),
    pub wall_range: (f32, f32),
    /// Draw the wall surface in every tile, not only in the solved domain.
    pub tile_walls: bool,
    /// Draw the wall surface.
    pub walls: bool,
    pub dark: bool,
}

/// The uniform block of `view` of `picture` in a viewport of `size` logical pixels.
pub fn uniforms(picture: &Prepared3, view: &View3, size: Size) -> Uniforms {
    let (wlo, whi) = view.wall_range;
    let (slo, shi) = view.sheet_range;
    let eye = view.camera.eye(size);
    let mut tiles = [[[0.0; 4]; 3]; MAX_TILES];
    for (slot, t) in tiles.iter_mut().zip(&picture.tiles) {
        *slot = t.m.map(|row| [row[0], row[1], row[2], 0.0]);
    }
    Uniforms {
        view_proj: view.camera.view_proj(size).to_cols_array_2d(),
        eye: [eye.x, eye.y, eye.z, 1.0],
        wall: [wlo, whi, view.wall_scalar.index() as f32, 0.0],
        sheet: [slo, shi, view.scalar.index() as f32, 0.0],
        window: [view.window.x.0, view.window.x.1, view.window.r_max, 0.0],
        wall_lut: map::lut(view.wall_scalar.stops()),
        sheet_lut: map::lut(view.scalar.stops(view.dark)),
        tiles,
    }
}

/// What one frame of the scene needs: the picture and the view.
#[derive(Debug, Clone)]
pub struct Draw3 {
    pub picture: Arc<Prepared3>,
    pub view: View3,
}

impl shader::Program<super::Msg> for Draw3 {
    type State = ();
    type Primitive = Primitive;

    fn draw(&self, _: &(), _: iced::mouse::Cursor, bounds: Rectangle) -> Primitive {
        Primitive { picture: self.picture.clone(), view: self.view.clone(), uniforms: uniforms(&self.picture, &self.view, bounds.size()) }
    }
}

#[derive(Debug)]
pub struct Primitive {
    picture: Arc<Prepared3>,
    view: View3,
    uniforms: Uniforms,
}

impl shader::Primitive for Primitive {
    type Pipeline = Pipeline;

    fn prepare(&self, pipeline: &mut Pipeline, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, viewport: &Viewport) {
        pipeline.prepare(device, queue, &self.picture, &self.view, &self.uniforms, bounds, viewport);
    }

    fn render(&self, pipeline: &Pipeline, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, clip_bounds: &Rectangle<u32>) {
        pipeline.render(encoder, target, clip_bounds);
    }
}
