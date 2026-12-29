//! The FPS of a number of one's own: the measured figure, or the straight line between the two measured values
//! around it. The engine keeps the same rule (core/src/exact.rs): the two must agree to the last digit.

use crate::pack::{Pack, Rec, Setting};
use crate::picks::Picks;

/// Two numbers closer than this are one.
const NEAR: f64 = 1e-6;

/// A measured value of a stretch: the number, percent against the recommended value, whether it was measured
/// itself.
type Point = (f64, f64, bool);

impl Pack {
    /// What the row multiplies the FPS with on its recommended value.
    pub(crate) fn rec_factor(&self, d: &Setting) -> f64 {
        if d.id == "farz" {
            return self.far();
        }
        let cost = match &d.rec {
            Rec::Is(r) => d.opts.iter().find(|o| o.id.same(r)).and_then(|o| o.cost),
            _ => None,
        };
        1.0 + cost.unwrap_or(0.0) / 100.0
    }

    /// The figure of the named choice `id` against the recommended value, and whether it was measured.
    fn against(&self, d: &Setting, id: &str) -> Option<(f64, bool)> {
        if matches!(&d.rec, Rec::Is(r) if r.is(id)) {
            return Some((0.0, true));
        }
        let option = d.opts.iter().find(|o| o.id.is(id));
        if d.id == "farz" {
            // the pack's 6000 is the two lines; the game's own is that turned round
            let far = self.far();
            if id == "default" {
                return (far != 1.0).then_some((100.0 * (1.0 / far - 1.0), true));
            }
            let o = option?;
            return Some((100.0 * ((1.0 + o.cost? / 100.0) / far - 1.0), o.measured));
        }
        let o = option?;
        Some((o.cost?, o.measured))
    }

    /// What was measured on the stretch of a row, from the left.
    fn points(&self, d: &Setting) -> Vec<Point> {
        let Some(exact) = &d.exact else {
            return Vec::new();
        };
        let mut points: Vec<Point> = exact
            .at
            .iter()
            .filter_map(|(id, n)| self.against(d, id).map(|f| (*n, f.0, f.1)))
            .collect();
        points.extend(exact.gains.iter().map(|&(n, fps)| (n, fps, true)));
        // the choice without a number stands for the right end where nothing was measured there
        if !points.iter().any(|p| (p.0 - exact.to).abs() < NEAR)
            && let Some(last) = &exact.last
            && let Some((fps, measured)) = self.against(d, last)
        {
            points.push((exact.to, fps, measured));
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        points
    }

    /// The figure at `n` against the recommended value, and whether `n` itself was measured. None outside what was
    /// measured.
    pub(crate) fn line(&self, d: &Setting, n: f64) -> Option<(f64, bool)> {
        let points = self.points(d);
        if let Some(p) = points.iter().find(|p| (p.0 - n).abs() < NEAR) {
            return Some((p.1, p.2));
        }
        let low = points.iter().rfind(|p| p.0 < n)?;
        let high = points.iter().find(|p| p.0 > n)?;
        Some((low.1 + (high.1 - low.1) * (n - low.0) / (high.0 - low.0), false))
    }

    /// The figure behind a number of one's own in its row, "~+5%". None where nothing was measured around it, and
    /// where it reads as nothing.
    pub(crate) fn own_gain(&self, s: &Picks, d: &Setting) -> Option<String> {
        let (_, n) = self.own_at(s, &d.id)?;
        let (fps, measured) = self.line(d, n)?;
        crate::read::label(fps, measured)
    }
}
