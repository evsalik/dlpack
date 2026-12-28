//! What every link looks like: the plate that does something, the words with an arrow, and the few signs.

use dlpack_model::flow::{Link, LinkPiece, Look, Sign};

#[test]
fn a_sign_stands_only_on_copy_paste_folder_undo_and_bin() {
    use Link::*;
    let goes = [Plan, Changes, About];
    let signed = [
        (Copy, Sign::Copy),
        (Details, Sign::Copy),
        (UpdateDetails, Sign::Copy),
        (Paste, Sign::Paste),
        (Backup, Sign::Folder),
        (Back, Sign::Undo),
        (Reset, Sign::Undo),
        (Undo, Sign::Undo),
        (Mine, Sign::Undo),
        (Out, Sign::Bin),
        (Tidy, Sign::Bin),
    ];
    let plain = [
        Use, Leave, Shut, Check, Restart, Forget, Again, Hold, Stay, Own, Steam, Menu, Log, Folder,
    ];
    for link in goes {
        assert_eq!(link.look(), Look::Goes, "{link:?}");
    }
    assert_eq!(Older.look(), Look::Unfolds);
    for (link, sign) in signed {
        assert_eq!(link.look(), Look::Does(Some(sign)), "{link:?}");
    }
    for link in plain {
        assert_eq!(link.look(), Look::Does(None), "{link:?}");
    }
}

#[test]
fn try_again_after_a_paste_has_no_sign() {
    let piece = |label: &str| LinkPiece {
        label: label.into(),
        act: Link::Paste,
        expanded: None,
    };
    assert_eq!(piece("Paste setup").look(), Look::Does(Some(Sign::Paste)));
    assert_eq!(piece("Try again").look(), Look::Does(None));
}
