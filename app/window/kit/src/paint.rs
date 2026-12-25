//! Shapes the kit paints by hand. Paths are not snapped to whole screen pixels as boxes are,
//! so what glides (a knob, a plate, a line under a tab) is a path.

use gpui::{
    App, Bounds, Canvas, LineCap, LineJoin, Path, PathBuilder, PathStyle, Rgba, StrokeOptions, Window,
    canvas, point, prelude::*, px,
};

use crate::scale::zoom;

/// A rounded rectangle in window pixels. `None` if it has no area.
pub fn rounded(x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> Option<Path> {
    if x1 - x0 <= 0.01 || y1 - y0 <= 0.01 {
        return None;
    }
    let r = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    // how far a corner's handles stand in from the corner, for a quarter circle
    let k = r * 0.447_715_25;
    let p = |x: f32, y: f32| point(px(x), px(y));
    let mut b = PathBuilder::fill();
    b.move_to(p(x0 + r, y0));
    b.line_to(p(x1 - r, y0));
    if r > 0.0 {
        b.cubic_bezier_to(p(x1, y0 + r), p(x1 - k, y0), p(x1, y0 + k));
    }
    b.line_to(p(x1, y1 - r));
    if r > 0.0 {
        b.cubic_bezier_to(p(x1 - r, y1), p(x1, y1 - k), p(x1 - k, y1));
    }
    b.line_to(p(x0 + r, y1));
    if r > 0.0 {
        b.cubic_bezier_to(p(x0, y1 - r), p(x0 + k, y1), p(x0, y1 - k));
    }
    b.line_to(p(x0, y0 + r));
    if r > 0.0 {
        b.cubic_bezier_to(p(x0 + r, y0), p(x0, y0 + k), p(x0 + k, y0));
    }
    b.close();
    b.build().ok()
}

/// The foot of a rounded box: the box less the same box moved up by `thick`. It curls up at
/// the corners. This is the mark of what the pack recommends.
pub fn foot_of_box(x0: f32, x1: f32, y1: f32, radius: f32, thick: f32) -> Option<Path> {
    if x1 - x0 <= 2.0 * radius {
        return None;
    }
    let (r, t) = (radius, thick);
    let k = r * 0.447_715_25;
    let p = |x: f32, y: f32| point(px(x), px(y));
    let mut b = PathBuilder::fill();
    b.move_to(p(x0, y1 - r - t));
    b.line_to(p(x0, y1 - r));
    b.cubic_bezier_to(p(x0 + r, y1), p(x0, y1 - k), p(x0 + k, y1));
    b.line_to(p(x1 - r, y1));
    b.cubic_bezier_to(p(x1, y1 - r), p(x1 - k, y1), p(x1, y1 - k));
    b.line_to(p(x1, y1 - r - t));
    b.cubic_bezier_to(p(x1 - r, y1 - t), p(x1, y1 - k - t), p(x1 - k, y1 - t));
    b.line_to(p(x0 + r, y1 - t));
    b.cubic_bezier_to(p(x0, y1 - r - t), p(x0 + k, y1 - t), p(x0, y1 - k - t));
    b.close();
    b.build().ok()
}

/// A line drawing with round ends and joins, `width` window pixels thick: the small icons.
pub fn stroke(width: f32) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    }))
}

/// What a painted shape is drawn with: where its box is, and the factor from px of the design
/// to window pixels.
pub struct Brush<'a> {
    pub window: &'a mut Window,
    /// Left and top of the element in window pixels.
    pub x: f32,
    pub y: f32,
    /// Size of the element in window pixels.
    pub w: f32,
    pub h: f32,
    /// Window pixels per px of the design.
    pub s: f32,
    /// Screen pixels per window pixel: the display's scaling.
    pub f: f32,
}

impl Brush<'_> {
    /// A rounded rectangle given in px of the design, from the element's left top.
    pub fn rounded(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, colour: Rgba) {
        let s = self.s;
        if let Some(path) = rounded(
            self.x + x0 * s,
            self.y + y0 * s,
            self.x + x1 * s,
            self.y + y1 * s,
            radius * s,
        ) {
            self.window.paint_path(path, colour);
        }
    }

    /// The line of a circle of radius `r` around `cx`, `cy`, `thick` wide, in px of the design. It
    /// glides, and lies half inside `r` and half outside.
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, thick: f32, colour: Rgba) {
        let s = self.s;
        let (cx, cy, r) = (self.x + cx * s, self.y + cy * s, r * s);
        // how far a quarter circle's handles stand out
        let k = r * 0.552_284_8;
        let p = |dx: f32, dy: f32| point(px(cx + dx), px(cy + dy));
        let mut b = stroke(thick * s);
        b.move_to(p(r, 0.0));
        b.cubic_bezier_to(p(0.0, r), p(r, k), p(k, r));
        b.cubic_bezier_to(p(-r, 0.0), p(-k, r), p(-r, k));
        b.cubic_bezier_to(p(0.0, -r), p(-r, -k), p(-k, -r));
        b.cubic_bezier_to(p(r, 0.0), p(k, -r), p(r, -k));
        b.close();
        if let Ok(path) = b.build() {
            self.window.paint_path(path, colour);
        }
    }

    /// A quarter of that circle's line. Its middle is `turn` of the way round from the top.
    pub fn quarter(&mut self, cx: f32, cy: f32, r: f32, thick: f32, turn: f32, colour: Rgba) {
        let s = self.s;
        let (cx, cy, r) = (self.x + cx * s, self.y + cy * s, r * s);
        let k = r * 0.552_284_8;
        let (sin, cos) = ((turn - 0.125) * std::f32::consts::TAU).sin_cos();
        let p = |dx: f32, dy: f32| point(px(cx + dx * cos - dy * sin), px(cy + dx * sin + dy * cos));
        let mut b = PathBuilder::stroke(px(thick * s));
        b.move_to(p(0.0, -r));
        b.cubic_bezier_to(p(r, 0.0), p(k, -r), p(r, -k));
        if let Ok(path) = b.build() {
            self.window.paint_path(path, colour);
        }
    }

    /// A rounded box that fills the element, `share` of the way pressed down to 97 % around
    /// its middle: a button under the pointer's press.
    pub fn pressed_box(&mut self, radius: f32, colour: Rgba, share: f32) {
        let k = 1.0 - 0.03 * share.clamp(0.0, 1.0);
        let (w, h) = (self.w / self.s, self.h / self.s);
        let (dx, dy) = (w * (1.0 - k) / 2.0, h * (1.0 - k) / 2.0);
        self.rounded(dx, dy, w - dx, h - dy, radius * k, colour);
    }

    /// The window pixel of the whole screen pixel nearest to `v`, a half going down or right,
    /// as a browser places the edges of its boxes.
    pub fn whole(&self, v: f32) -> f32 {
        (v * self.f + 0.5).floor() / self.f
    }

    fn whole_bounds(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Bounds<gpui::Pixels> {
        let s = self.s;
        let (l, t) = (self.whole(self.x + x0 * s), self.whole(self.y + y0 * s));
        let (r, b) = (self.whole(self.x + x1 * s), self.whole(self.y + y1 * s));
        Bounds::new(point(px(l), px(t)), gpui::size(px(r - l), px(b - t)))
    }

    /// A box with round corners whose edges sit on whole screen pixels, as boxes of the page
    /// did. For what stands still; what glides is [`Brush::rounded`].
    pub fn boxed(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, colour: Rgba) {
        let bounds = self.whole_bounds(x0, y0, x1, y1);
        self.window
            .paint_quad(gpui::fill(bounds, colour).corner_radii(px(radius * self.s)));
    }

    /// A level line whose ends glide: left and right are free, its rows are those of a box
    /// on whole screen pixels, cut where the line itself ends. At 187.5 % a 1 px line is one
    /// full row and a faint one, as the page's was.
    pub fn level_line(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, colour: Rgba) {
        let s = self.s;
        let (top, bottom) = (self.y + y0 * s, self.y + y1 * s);
        let (top, bottom) = (top.max(self.whole(top)), bottom.min(self.whole(bottom)));
        if let Some(path) = rounded(self.x + x0 * s, top, self.x + x1 * s, bottom, 0.0) {
            self.window.paint_path(path, colour);
        }
    }

    /// See [`foot_of_box`]; in px of the design.
    pub fn foot_of_box(&mut self, x0: f32, x1: f32, y1: f32, radius: f32, thick: f32, colour: Rgba) {
        let s = self.s;
        if let Some(path) = foot_of_box(
            self.x + x0 * s,
            self.x + x1 * s,
            self.y + y1 * s,
            radius * s,
            thick * s,
        ) {
            self.window.paint_path(path, colour);
        }
    }

    /// The outline of a rounded box on whole screen pixels, `thick` px of the design, inside
    /// the box.
    /// `at` is left, top, right, bottom.
    pub fn outline(&mut self, at: [f32; 4], radius: f32, thick: f32, colour: Rgba) {
        let bounds = self.whole_bounds(at[0], at[1], at[2], at[3]);
        self.window.paint_quad(gpui::quad(
            bounds,
            px(radius * self.s),
            gpui::transparent_black(),
            px(thick * self.s),
            colour,
            gpui::BorderStyle::Solid,
        ));
    }
}

/// An element that fills its parent and is painted by `draw`. Put it under or over the
/// parent's other children.
pub fn painted(draw: impl FnOnce(&mut Brush) + 'static) -> Canvas<()> {
    canvas(
        |_, _, _| (),
        move |bounds, _, window: &mut Window, _: &mut App| {
            let mut brush = Brush {
                x: f32::from(bounds.origin.x),
                y: f32::from(bounds.origin.y),
                w: f32::from(bounds.size.width),
                h: f32::from(bounds.size.height),
                s: zoom(),
                f: window.scale_factor(),
                window,
            };
            draw(&mut brush);
        },
    )
    .absolute()
    .size_full()
}
