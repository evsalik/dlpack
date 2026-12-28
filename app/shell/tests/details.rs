//! "Copy details" must not name anybody. Names and paths as Windows PCs really have them.
use dlpack_shell::details::{Names, last_run, windows_name};

/// The samples are made up, and none is written as a real folder of somebody: `A:\People` stands for the folder of
/// all users on drive C, and `B:` for drive D. This gives the place as Windows has it.
fn real(sample: &str) -> String {
    let mut text = sample.to_string();
    for (from, to) in [
        ("A:", "C:"),
        ("a:", "c:"),
        ("B:", "D:"),
        ("People", "Users"),
        ("people", "users"),
        ("PEOPLE", "USERS"),
    ] {
        text = text.replace(from, to);
    }
    text
}

fn names(profile: &str, user: &str, computer: &str) -> Names {
    Names {
        profile: real(profile),
        user: user.into(),
        computer: computer.into(),
    }
}

#[track_caller]
fn check(names: &Names, cases: &[(&str, &str)]) {
    for (text, clean) in cases {
        assert_eq!(names.scrub(&real(text)), real(clean), "{text}");
    }
}

#[test]
fn the_profile_folder_and_the_name_go_in_every_spelling() {
    check(
        &names(r"A:\People\msampleman", "msampleman", "DESKTOP-ABC1234"),
        &[
            (
                r"Access to the path 'A:\People\msampleman\Documents\DeadlockPack backup\2026-12-24_10-00-00' is denied.",
                r"Access to the path '%USERPROFILE%\Documents\DeadlockPack backup\2026-12-24_10-00-00' is denied.",
            ),
            (r"a:\people\MSAMPLEMAN\Documents", r"%USERPROFILE%\Documents"),
            ("A:/People/Msampleman/Documents", "%USERPROFILE%/Documents"),
            (r"A:\\People\\msampleman\\Documents", r"%USERPROFILE%\\Documents"),
            (r"\\?\A:\People\msampleman\x", r"\\?\%USERPROFILE%\x"),
            (r"A:\People\msampleman", "%USERPROFILE%"),
            (r"A:\People\msampleman is not there", "%USERPROFILE% is not there"),
            (r"A:\People\msampleman: x", "%USERPROFILE%: x"),
            (r"A:\People\msampleman.DESKTOP\x", r"A:\People\<user>\x"),
            (
                r"A:\People\MSAMPL~1\AppData\Local\Temp",
                r"A:\People\<user>\AppData\Local\Temp",
            ),
            (r"B:\old\MSAMPL~12\x", r"B:\old\<user>\x"),
            (
                r"B:\Games\Msampleman-stuff\Deadlock",
                r"B:\Games\<user>-stuff\Deadlock",
            ),
            (r"B:\msampleman2\msampleman", r"B:\<user>2\<user>"),
            ("signed in as MSAMPLEMAN.", "signed in as <user>."),
            (r"\\DESKTOP-abc1234\share\x", r"\\<computer>\share\x"),
            // what a helper needs stays
            (
                r"B:\SteamLibrary\steamapps\common\Deadlock\game\citadel\addons\pak06_dir.vpk",
                r"B:\SteamLibrary\steamapps\common\Deadlock\game\citadel\addons\pak06_dir.vpk",
            ),
            (r"A:\People\Public\Documents", r"A:\People\Public\Documents"),
        ],
    );
}

#[test]
fn other_people_on_the_pc_are_not_named_either() {
    check(
        &names(r"A:\People\msampleman", "msampleman", ""),
        &[
            (r"A:\People\Olga\x", r"A:\People\<user>\x"),
            (r"A:\People\Olga Sample\x", r"A:\People\<user>\x"),
            (
                r"The file 'A:\People\Olga Sample' is",
                r"The file 'A:\People\<user>' is",
            ),
            (r"A:\People\Olga is denied", r"A:\People\<user> is denied"),
            ("/home/al/x", "/home/<user>/x"),
            (r"B:\People\Olga", r"B:\People\<user>"),
        ],
    );
}

#[test]
fn steam_accounts_go() {
    check(
        &names(r"A:\People\msampleman", "msampleman", ""),
        &[
            (
                r"C:\Program Files (x86)\Steam\userdata\12345678\1422450\local\cfg\video.txt",
                r"C:\Program Files (x86)\Steam\userdata\<id>\1422450\local\cfg\video.txt",
            ),
            ("steam/UserData/12345678", "steam/UserData/<id>"),
            (r"userdata\12345678\video.txt", r"userdata\<id>\video.txt"),
            (
                "76561190000000001 and 765611900000000010",
                "<id> and 765611900000000010",
            ),
            (r"userdata\anonymous\x", r"userdata\anonymous\x"),
        ],
    );
}

#[test]
fn a_very_short_name_does_not_shred_the_text() {
    check(
        &names(r"A:\People\Al", "Al", "PC"),
        &[
            (
                r"Also: the final install is all right at A:\People\Al\Documents, 'A:\People\AL' too",
                r"Also: the final install is all right at %USERPROFILE%\Documents, '%USERPROFILE%' too",
            ),
            (r"B:\al\Steam and B:\Alien\x", r"B:\<user>\Steam and B:\Alien\x"),
            (r"it is Al, on PC", r"it is Al, on PC"),
            (r"\\PC\share", r"\\<computer>\share"),
        ],
    );
    check(
        &names(r"A:\People\ann", "ann", "ANN-PC"),
        &[
            (
                r"Ann cannot open B:\ann_backup\channel",
                r"<user> cannot open B:\<user>_backup\channel",
            ),
            (r"B:\ann2\x", r"B:\<user>2\x"),
            (r"A:\People\anna\x", r"A:\People\<user>\x"),
            ("on ann-pc", "on <computer>"),
        ],
    );
}

#[test]
fn odd_names() {
    // letters that are no ASCII, in either case
    check(
        &names(r"A:\People\Образец", "Образец", ""),
        &[
            (r"a:\people\ОБРАЗЕЦ\Documents", r"%USERPROFILE%\Documents"),
            ("образец", "<user>"),
        ],
    );
    // the folder is not named as the account, and there is a space and an apostrophe in it
    check(
        &names(r"A:\People\Ann O'Sample", "annie", ""),
        &[
            (
                r"Access to the path 'A:\People\Ann O'Sample' is denied.",
                "Access to the path '%USERPROFILE%' is denied.",
            ),
            (r"'A:\People\Ann O'Sample\x' Annie", r"'%USERPROFILE%\x' <user>"),
            (r"A:\People\ANNO'S~1\x", r"A:\People\<user>\x"),
            (r"B:\Ann O'Sample\x", r"B:\<user>\x"),
        ],
    );
    check(
        &names(r"A:\People\Ann", "Ann", ""),
        &[
            (r"A:\People\Ann Lee\x", r"A:\People\<user>\x"),
            (r"A:\People\Ann and B:\x", r"%USERPROFILE% and B:\x"),
        ],
    );
    // a name that is a word in a stand-in must not be replaced there again
    for name in ["user", "User", "id", "name", "computer", "PROFILE", "userprofile"] {
        let who = names(&format!(r"A:\People\{name}"), name, name);
        assert_eq!(
            who.scrub(&real(&format!(
                r"A:\People\{name}\x A:\People\Bob\ userdata\77\ B:\{name}\"
            ))),
            real(r"%USERPROFILE%\x A:\People\<user>\ userdata\<id>\ B:\<computer>\"),
            "{name}"
        );
    }
    // the profile on another drive, and a company's OneDrive
    check(
        &names(r"B:\Profiles\msampleman\", "msampleman", ""),
        &[(
            r"B:\Profiles\msampleman\OneDrive - Some Company Ltd\Documents\DeadlockPack backup",
            r"%USERPROFILE%\OneDrive - <name>\Documents\DeadlockPack backup",
        )],
    );
    // nothing known, nothing done
    check(&names("", "", ""), &[(r"B:\x\y", r"B:\x\y"), ("", "")]);
    check(&names("/", " ", ""), &[("/a b/c", "/a b/c")]);
}

/// Whatever the case, the slashes and what stands around it, no name of four letters or more is left.
#[test]
fn no_name_is_left_anywhere() {
    let who = names(r"A:\People\Marten Sampleman", "msample", "DESKTOP-ABC1234");
    let around = [
        ("", ""),
        (" ", " "),
        ("'", "'"),
        ("\\", "\\"),
        ("/", "/x"),
        ("(", ")"),
        ("_", "_"),
        ("1", "2"),
        ("-", "."),
        ("\"", "\""),
        ("=", ";"),
        ("ж", "ж"),
        ("<", ">"),
        (r"A:\People\", r"\x"),
        (r"A:/PEOPLE/", "/x"),
        (r"B:\Backup of ", " old"),
        ("A:\\\\people\\\\", "\\\\x"),
    ];
    for name in [
        "msample",
        "Marten Sampleman",
        "DESKTOP-ABC1234",
        "A:\\People\\Marten Sampleman",
        "MARTEN~1",
    ] {
        for (a, b) in around {
            for name in [
                name.to_string(),
                name.to_lowercase(),
                name.to_uppercase(),
                name.replace('\\', "/"),
            ] {
                let clean = who
                    .scrub(&real(&format!("x{a}{name}{b}y {a}{name}{b}")))
                    .to_lowercase();
                for left in ["msample", "marten", "sampleman", "abc1234"] {
                    assert!(!clean.contains(left), "{a}{name}{b} gave {clean}");
                }
            }
        }
    }
}

#[test]
fn windows_11_is_not_called_10() {
    for (given, name) in [
        (
            ("Windows 10 Pro", "23H2", "22631", Some(4460)),
            "Windows 11 Pro 23H2, build 22631.4460",
        ),
        (
            ("Windows 10 Home", "22H2", "19045", Some(5131)),
            "Windows 10 Home 22H2, build 19045.5131",
        ),
        (
            ("Windows 11 Pro", "", "26100", None),
            "Windows 11 Pro, build 26100",
        ),
        (("", "", "", None), "Windows, build unknown"),
    ] {
        assert_eq!(windows_name(given.0, given.1, given.2, given.3), name);
    }
}

#[test]
fn the_last_run_starts_at_its_own_line() {
    let log =
        "1  old\r\n2  Install started. App 1\r\n3  a\r\n4  Install started. App 2\r\n5  b\r\n\r\n6  c\r\n";
    assert_eq!(
        last_run(log, 25),
        ("Install", vec!["4  Install started. App 2", "5  b", "6  c"])
    );
    assert_eq!(last_run(log, 2), ("Install", vec!["5  b", "6  c"]));
    assert_eq!(last_run("1  a\n2  b", 25), ("Install", vec!["1  a", "2  b"]));
    assert!(last_run("", 25).1.is_empty());
    for what in ["Undo", "Removal"] {
        let line = format!("7  {what} started. App 2");
        assert_eq!(
            last_run(&format!("{log}{line}\r\n8  d"), 25),
            (what, vec![line.as_str(), "8  d"])
        );
    }
}

#[test]
fn the_name_in_the_list_of_an_undo_goes_too() {
    // also a name too short to look for anywhere, and another PC's
    let who = Names {
        profile: real(r"A:\People\Ann"),
        user: "Ann".into(),
        computer: "PC".into(),
    };
    for (raw, clean) in [
        (
            r"B:\backup\unfinished PC.json can't be read.",
            r"B:\backup\unfinished <computer>.json can't be read.",
        ),
        (
            r"What it was doing is in B:\backup\installing PC.2026-12-25_10-00-00.json.",
            r"What it was doing is in B:\backup\installing <computer>.json.",
        ),
        (
            r"Access to the path 'B:\b\unfinished Ben's laptop.json.dlp_new' is denied.",
            r"Access to the path 'B:\b\unfinished <computer>.json.dlp_new' is denied.",
        ),
        (
            r"A:\People\Ann\Documents\DeadlockPack backup\unfinished ANN-PC.json: x (os error 5)",
            r"%USERPROFILE%\Documents\DeadlockPack backup\unfinished <computer>.json: x (os error 5)",
        ),
        ("It was unfinished then.", "It was unfinished then."),
    ] {
        assert_eq!(who.scrub(&real(raw)), real(clean));
    }
}
