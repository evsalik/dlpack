//! What a link looks like, as the kit draws it.

use dlpack_model::flow::{Look, Sign};

/// The kit's name for the model's look.
pub fn kit_look(look: Look) -> dlpack_kit::Look {
    let sign = |s| match s {
        Sign::Copy => dlpack_kit::Sign::Copy,
        Sign::Paste => dlpack_kit::Sign::Paste,
        Sign::Folder => dlpack_kit::Sign::Folder,
        Sign::Undo => dlpack_kit::Sign::Undo,
        Sign::Bin => dlpack_kit::Sign::Bin,
    };
    match look {
        Look::Goes => dlpack_kit::Look::Goes,
        Look::Unfolds => dlpack_kit::Look::Unfolds,
        Look::Does(s) => dlpack_kit::Look::Does(s.map(sign)),
    }
}
