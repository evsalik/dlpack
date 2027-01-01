//! The parts every screen of the Deadlock Pack window is drawn with.
//!
//! `README.md` beside this crate lists them and shows how a screen uses them. In short: call
//! [`Kit::install`] once, make the window's outermost element with [`root`], call
//! [`Kit::frame`] first in its `render`, and write every length with [`z`].

mod areas;
mod boxes;
mod column;
mod coming;
mod edit;
mod eye;
mod foot;
mod link;
mod name;
mod number;
mod paint;
mod panel;
mod picture;
mod places;
mod plates;
mod reader;
mod root;
mod scale;
mod signs;
mod slider;
mod state;
mod switch;
mod tabs;
mod text;
mod theme;
mod tip;
mod unheard;

pub use dlpack_motion as motion;
pub use gpui;

pub use areas::around;
pub use boxes::{Spot, TextBox, watch_text};
pub use column::Column;
pub use coming::coming;
pub use eye::Eye;
pub use foot::{FootLine, Mark, mark};
pub use link::{Link, Look, Posed, press_share};
pub use name::NameBox;
pub use number::{NumberBox, NumberPair};
pub use paint::{Brush, foot_of_box, painted, rounded, stroke};
pub use panel::GentlePanel;
pub use picture::{GamePicture, Side};
pub use plates::{Choice, ChoiceRow, Plates};
pub use reader::{Move, Reader, Words, said, words};
pub use root::{Stop, Touch, ring, rings_watched, root, stop};
pub use scale::{Place, Placed, dots, screen, spot, tall, z, zoom};
pub use signs::Sign;
pub use slider::{Best, Label, Slider, SliderRow};
pub use state::{Key, Kit, KitOptions, wrap_words};
pub use switch::{Note, Switch, SwitchRow, explanation, row_light, row_light_strength};
pub use tabs::{Dot, Tab, Tabs, gap_in};
pub use text::{
    ARCHIVO_400, ARCHIVO_500, ARCHIVO_600, ARCHIVO_650, ARCHIVO_650_NARROW, Type, figure, text, wrapped,
};
pub use theme::*;
pub use tip::tip;
pub use unheard::Unheard;
