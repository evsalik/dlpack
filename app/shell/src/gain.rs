//! What the setup in the game gains against the plain game, and what an install changed. All figures are the
//! pack's: none is measured on this PC, and what the pack has no figure for is named without one and counts
//! nothing. The figures multiply: each was measured against the same game without it. All of them are shares: 0.079
//! is 7.9%.
use dlpack_core::model::ModEntry;
use dlpack_core::ps::prop;
use serde::Serialize;
use serde_json::Value;

/// A mod's measured figure: `gain` in the manifest.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Figure {
    /// Percent.
    pub average: f64,
    pub low: Option<f64>,
    pub source: String,
    /// The game build it was tested on.
    pub build: Option<u64>,
}

impl Figure {
    /// None where the manifest has no figure that counts.
    pub fn of(m: &ModEntry) -> Option<Figure> {
        let gain = prop(&m.raw, "gain")?;
        let number = |key| {
            prop(gain, key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v > -100.0)
        };
        Some(Figure {
            average: number("average").filter(|v| *v != 0.0)?,
            low: number("low"),
            source: prop(gain, "source")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            build: prop(gain, "build").and_then(Value::as_u64),
        })
    }
}

/// Every mod with a figure and its average, percent, in the pack's order. The page makes the same sum of the ones
/// that are picked as `InGame::factor` makes of the ones in the game.
pub fn averages(manifest: &Value) -> Vec<(String, f64)> {
    ModEntry::all(manifest)
        .into_iter()
        .filter_map(|m| Figure::of(&m).map(|f| (m.name, f.average)))
        .collect()
}

/// A pack mod the game loads.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub name: String,
    pub version: u64,
    pub figure: Option<Figure>,
}

/// What of the pack is in the game.
#[derive(Debug, Clone, Default)]
pub struct InGame {
    /// The settings were measured by themselves (`tested.config` in the manifest): what their one row shows is the
    /// sum of `settings` times this. The mods' figures overlap, so the total is not made of that row. None: no such
    /// figure, the row is the sum.
    pub config_scale: Option<f64>,
    /// The settings with their figure, percent: "Settings" (the pack's own lines) first, then the draw distance,
    /// the switches that are on, the choices with a figure other than 0, and what the pack's config gained since
    /// (`configGains`) unless the old line is still in the game. Empty without the pack's lines.
    pub settings: Vec<(String, Option<f64>)>,
    /// What the pack's settings give the 1% lows, percent. None as well when a setting is not as the pack has it:
    /// that has only a figure for the average.
    pub settings_low: Option<f64>,
    /// What each row of values in "Detail" gains against the pack's value, percent. Their gains overlap.
    pub overlapping: Vec<f64>,
    /// How much of every further such gain counts, 0 to 1: the pack's `overlap`.
    pub overlap: f64,
    pub mods: Vec<Loaded>,
}

impl InGame {
    /// What the settings gain together, percent.
    fn settings_total(&self) -> f64 {
        let known = self.settings.iter().filter_map(|s| s.1);
        let product = known.fold(1.0, |f, x| f * (1.0 + x / 100.0));
        100.0 * (product * overlap_correction(&self.overlapping, self.overlap) - 1.0)
    }

    /// The same as the one row "Settings" shows it.
    fn settings_shown(&self) -> f64 {
        match self.config_scale {
            Some(scale) if !self.settings.is_empty() => {
                100.0 * ((1.0 + self.settings_total() / 100.0) * scale - 1.0)
            }
            _ => self.settings_total(),
        }
    }

    fn factor(&self) -> f64 {
        let mods = self.mods.iter().filter_map(|m| m.figure.as_ref());
        mods.fold(1.0 + self.settings_total() / 100.0, |f, x| {
            f * (1.0 + x.average / 100.0)
        })
    }

    /// What it gains against the plain game, not rounded: `between` measures the next install against this very
    /// figure. None when nothing of the pack is in the game.
    pub fn share(&self) -> Option<f64> {
        (!self.is_empty()).then(|| self.factor() - 1.0)
    }

    fn is_empty(&self) -> bool {
        self.settings.is_empty() && self.mods.is_empty()
    }

    /// The same for the 1% lows. A mod with no such figure counts with its average.
    fn low(&self) -> Option<f64> {
        let mods = self.mods.iter().filter_map(|m| m.figure.as_ref());
        Some(mods.fold(1.0 + self.settings_low? / 100.0, |f, x| {
            f * (1.0 + x.low.unwrap_or(x.average) / 100.0)
        }))
    }
}

/// What to multiply the plain product with, where `gains` overlap: the largest counts in full, every further one by
/// the share `overlap`. Costs stay as they are. The window's model keeps the same rule.
pub fn overlap_correction(gains: &[f64], overlap: f64) -> f64 {
    let mut up: Vec<f64> = gains
        .iter()
        .filter(|g| **g > 0.0)
        .map(|g| 1.0 + g / 100.0)
        .collect();
    up.sort_by(f64::total_cmp);
    let Some(largest) = up.pop() else { return 1.0 };
    let all: f64 = up.iter().product::<f64>();
    largest * all.powf(overlap.clamp(0.0, 1.0)) / (largest * all)
}

/// What the finished screen reads.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gain {
    /// Nothing of the pack was in the game before.
    pub first: bool,
    /// From before the install to now. Below 0 is a loss.
    pub change: f64,
    /// What is in the game now against the plain game.
    pub total: f64,
    /// The same two for the 1% lows. The change is never known: single settings have no such figure.
    pub change_low: Option<f64>,
    pub total_low: Option<f64>,
    /// What is different from before, the largest first, those without a figure last.
    pub rows: Vec<Row>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Row {
    pub name: String,
    /// "on", "off", "updated" or "settings".
    pub how: &'static str,
    /// This one's own part of the change. None: the pack has no figure for it.
    pub avg: Option<f64>,
}

fn round(v: f64) -> f64 {
    // + 0.0: no "-0.0"
    (v * 10_000.0).round() / 10_000.0 + 0.0
}

/// The share gained by going from `a` percent over the plain game to `b` percent.
fn step(a: f64, b: f64) -> f64 {
    (100.0 + b) / (100.0 + a) - 1.0
}

pub fn between(before: &InGame, after: &InGame) -> Gain {
    let mut rows = Vec::new();
    let mut row = |name: &str, how, avg: Option<f64>| {
        rows.push(Row {
            name: name.into(),
            how,
            avg: avg.map(round),
        });
    };

    if before.settings.is_empty() != after.settings.is_empty() {
        // all of them at once, as one row
        let known = before
            .settings
            .iter()
            .chain(&after.settings)
            .any(|s| s.1.is_some());
        let shown = step(before.settings_shown(), after.settings_shown());
        row("Settings", "settings", known.then_some(shown));
    } else {
        let find = |list: &InGame, name: &str| list.settings.iter().find(|s| s.0 == name).map(|s| s.1);
        for (name, share) in &after.settings {
            match find(before, name) {
                None => row(name, "settings", share.map(|b| step(0.0, b))),
                // another choice of the same row
                Some(old) if old != *share => {
                    let new = step(old.unwrap_or_default(), share.unwrap_or_default());
                    row(name, "settings", Some(new));
                }
                Some(_) => {}
            }
        }
        for (name, share) in &before.settings {
            if find(after, name).is_none() {
                row(name, "settings", share.map(|a| step(a, 0.0)));
            }
        }
    }

    let average = |m: &Loaded| m.figure.as_ref().map(|f| f.average);
    let find = |list: &InGame, name: &str| list.mods.iter().find(|m| m.name == name).cloned();
    for m in &after.mods {
        match find(before, &m.name) {
            None => row(&m.name, "on", average(m).map(|b| step(0.0, b))),
            Some(old) if old.version != m.version => {
                let (a, b) = (average(&old), average(m));
                let new = (a != b).then(|| step(a.unwrap_or_default(), b.unwrap_or_default()));
                row(&m.name, "updated", new);
            }
            Some(_) => {}
        }
    }
    for m in &before.mods {
        if find(after, &m.name).is_none() {
            row(&m.name, "off", average(m).map(|a| step(a, 0.0)));
        }
    }
    // stable: rows of one size keep the order above
    rows.sort_by(|a, b| {
        let size = |r: &Row| r.avg.map_or(-1.0, f64::abs);
        size(b).total_cmp(&size(a))
    });

    Gain {
        first: before.is_empty(),
        change: round(after.factor() / before.factor() - 1.0),
        total: round(after.factor() - 1.0),
        change_low: None,
        total_low: after.low().map(|f| round(f - 1.0)),
        rows,
    }
}
