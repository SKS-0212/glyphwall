//! Draws a grid of characters with a single rectangle. The graphics card looks
//! up the right character for every pixel, so the processor has little to do.

use crate::font::{SHEET_COLS, SHEET_ROWS, Sheet};
use crate::grid::Grid;
use crate::palette::Palette;
use macroquad::prelude::*;

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying highp vec2 place;
uniform mat4 Model;
uniform mat4 Projection;

void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    place = texcoord;
}";

const FRAGMENT: &str = "#version 100
precision highp float;
varying highp vec2 place;
uniform sampler2D Sheet;
uniform sampler2D Cells;
uniform vec2 Pixels;
uniform vec2 CellSize;
uniform vec2 GridSize;
uniform vec2 SheetSize;
uniform vec3 Paper;

vec3 colorAt(vec2 cell) {
    return texture2D(Cells, (cell + 0.5) / GridSize).gba;
}

void main() {
    vec2 pixel = floor(place * Pixels) + 0.5;
    vec2 cell = floor(pixel / CellSize);
    vec2 inside = pixel - cell * CellSize;

    vec4 data = texture2D(Cells, (cell + 0.5) / GridSize);
    float slot = floor(data.r * 255.0 + 0.5) - 32.0;
    float row = floor(slot / SheetSize.x);
    vec2 corner = vec2(slot - row * SheetSize.x, row) * CellSize;
    float ink = texture2D(Sheet, (corner + inside) / (SheetSize * CellSize)).r;

    // A soft glow: the colors of the closest cells, blended smoothly.
    vec2 around = pixel / CellSize - 0.5;
    vec2 base = floor(around);
    vec2 part = around - base;
    vec3 glow = mix(
        mix(colorAt(base), colorAt(base + vec2(1.0, 0.0)), part.x),
        mix(colorAt(base + vec2(0.0, 1.0)), colorAt(base + vec2(1.0, 1.0)), part.x),
        part.y
    );

    gl_FragColor = vec4(mix(Paper + glow * 0.16, data.gba, ink), 1.0);
}";

pub struct Renderer {
    material: Material,
    /// The font size the sheet was made for.
    size: f32,
    cell: (usize, usize),
    sheet: Texture2D,
    cells: Texture2D,
}

impl Renderer {
    pub fn new() -> Self {
        let uniform = |name, kind| UniformDesc::new(name, kind);
        let material = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![
                    uniform("Pixels", UniformType::Float2),
                    uniform("CellSize", UniformType::Float2),
                    uniform("GridSize", UniformType::Float2),
                    uniform("SheetSize", UniformType::Float2),
                    uniform("Paper", UniformType::Float3),
                ],
                textures: vec!["Sheet".to_string(), "Cells".to_string()],
                ..Default::default()
            },
        )
        .expect("the built-in shader is valid");

        Self {
            material,
            size: 0.0,
            cell: (1, 1),
            sheet: Texture2D::empty(),
            cells: Texture2D::empty(),
        }
    }

    /// Prepares the font, and returns how many cells cover this many pixels.
    pub fn fit(&mut self, font_size: f32, width: f32, height: f32) -> (usize, usize) {
        if self.size != font_size {
            let sheet = Sheet::new(font_size);
            let pixels: Vec<u8> = sheet.coverage.iter().flat_map(|&ink| [ink; 4]).collect();
            self.size = font_size;
            self.cell = sheet.cell;
            self.sheet = sharp_texture(sheet.width(), sheet.height(), &pixels);
        }
        let count = |pixels: f32, cell: usize| (pixels / cell as f32).ceil().max(1.0) as usize;
        (count(width, self.cell.0), count(height, self.cell.1))
    }

    /// The size of one character in pixels.
    pub fn cell(&self) -> (f32, f32) {
        (self.cell.0 as f32, self.cell.1 as f32)
    }

    /// Fills the current camera's view. `pixels` is the real size of that view.
    pub fn draw(&mut self, grid: &Grid, palette: &Palette, view: Vec2, pixels: Vec2) {
        let same_size =
            self.cells.width() as usize == grid.cols && self.cells.height() as usize == grid.rows;
        if same_size {
            self.cells
                .update_from_bytes(grid.cols as u32, grid.rows as u32, grid.bytes());
        } else {
            self.cells = sharp_texture(grid.cols, grid.rows, grid.bytes());
        }

        let paper = palette.paper.map(|channel| f32::from(channel) / 255.0);
        self.material.set_texture("Sheet", self.sheet.clone());
        self.material.set_texture("Cells", self.cells.clone());
        self.material.set_uniform("Pixels", pixels);
        self.material
            .set_uniform("CellSize", vec2(self.cell.0 as f32, self.cell.1 as f32));
        self.material
            .set_uniform("GridSize", vec2(grid.cols as f32, grid.rows as f32));
        self.material
            .set_uniform("SheetSize", vec2(SHEET_COLS as f32, SHEET_ROWS as f32));
        self.material.set_uniform("Paper", Vec3::from_array(paper));

        gl_use_material(&self.material);
        draw_rectangle(0.0, 0.0, view.x, view.y, WHITE);
        gl_use_default_material();
    }
}

fn sharp_texture(width: usize, height: usize, bytes: &[u8]) -> Texture2D {
    let texture = Texture2D::from_rgba8(width as u16, height as u16, bytes);
    texture.set_filter(FilterMode::Nearest);
    texture
}
