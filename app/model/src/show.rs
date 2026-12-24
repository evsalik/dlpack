//! The view of a model.

use crate::model::Model;
use crate::view::View;

pub(crate) fn view(_model: &Model) -> View {
    View::default()
}
