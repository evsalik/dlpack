//! One program, so that the language it sets is nobody else's.

use dlpack_words::{Lang, fill, set, t, tc, tf};

#[test]
fn english_is_the_key_and_russian_is_looked_up() {
    assert_eq!(t("Install"), "Install");
    assert_eq!(tf!("{n} things", n = 3), "3 things");
    set(Lang::Ru);
    assert_eq!(t("A line that is in no table"), "A line that is in no table");
    assert_eq!(
        tc("nowhere", "A line that is in no table"),
        "A line that is in no table"
    );
    set(Lang::En);
}

#[test]
fn a_form_fits_its_number() {
    let line = "{n} {мод|мода|модов}";
    for (n, said) in [
        (1, "1 мод"),
        (2, "2 мода"),
        (5, "5 модов"),
        (11, "11 модов"),
        (21, "21 мод"),
        (112, "112 модов"),
    ] {
        assert_eq!(fill(line, &[("n", n.to_string())]), said);
    }
    assert_eq!(
        fill(
            "{name}: {count} {раз|раза|раз}",
            &[("name", "A".into()), ("count", "2".into())]
        ),
        "A: 2 раза"
    );
    assert_eq!(
        fill("a {left} b {unknown}", &[("left", "x".into())]),
        "a x b {unknown}"
    );
}
