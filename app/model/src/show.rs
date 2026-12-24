//! The view of a model.

use crate::model::Model;
use crate::view::View;

pub(crate) fn view(model: &Model) -> View {
    View {
        main: crate::flow::view(model),
        ..View::default()
    }
}
