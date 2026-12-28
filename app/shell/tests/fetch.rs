//! Fetching the mods from a server on this PC that plays GitHub. No network. Most tests use a small made-up pack;
//! the last one needs a real one, see common/mod.rs.
mod common;
use common::server::{Server, TREE_OVER, commit, gzip, head_of, temp};
use common::{need_pack, pack_files};
use dlpack_core::download::HttpDownloader;
use dlpack_core::vpk;
use dlpack_shell::Mods;
use dlpack_shell::fetch::{self, Fetch, NotReady};
use dlpack_shell::run;
use dlpack_shell::setup::{MARKER, Options, Session};
use dlpack_shell::update::{Redirect, Store};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A VPK holding `names`, each with `len` bytes.
fn vpk_bytes(names: &[&str], len: usize, fill: u8) -> Vec<u8> {
    let mut tree = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let (dir, file) = name.rsplit_once('/').unwrap();
        let (file, ext) = file.rsplit_once('.').unwrap();
        for part in [ext, dir, file] {
            tree.extend_from_slice(part.as_bytes());
            tree.push(0);
        }
        tree.extend((u32::from(fill) * 1000 + i as u32).to_le_bytes());
        tree.extend(0u16.to_le_bytes());
        tree.extend(0x7fffu16.to_le_bytes());
        tree.extend(((i * len) as u32).to_le_bytes());
        tree.extend((len as u32).to_le_bytes());
        tree.extend(0xffffu16.to_le_bytes());
        tree.extend([0, 0]);
    }
    tree.push(0);
    let mut out = Vec::new();
    for word in [0x55aa_1234u32, 2, tree.len() as u32, 0, 0, 0, 0] {
        out.extend(word.to_le_bytes());
    }
    out.extend(tree);
    // bytes that gzip does not shrink to nothing
    let mut x = u32::from(fill) + 1;
    for _ in 0..names.len() * len {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        out.push((x >> 16) as u8);
    }
    out
}

const BIG: &str = "addons/pak01_dir.vpk";
const SMALL: &str = "addons/pak02_dir.vpk";

fn pack(version: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = serde_json::json!({
        "title": "t", "version": format!("{version} (x)"),
        "mods": [
            {"file": "pak01_dir.vpk", "name": "Big", "default": true},
            {"file": "pak02_dir.vpk", "name": "Small", "default": true},
            {"file": "pak03_dir.vpk", "name": "Choice", "default": true, "widthVariants": {"2x": "width/two.vpk"}},
        ],
    });
    BTreeMap::from([
        ("manifest.json".into(), manifest.to_string().into_bytes()),
        ("CHANGELOG.txt".into(), b"1.0.0\n- Something.\n".to_vec()),
        ("gameinfo.gi".into(), b"\"GameInfo\"\n{\n}\n".to_vec()),
        (
            BIG.into(),
            vpk_bytes(&["models/a/x.vmdl_c", "models/a/y.vmdl_c"], 200_000, 1),
        ),
        (SMALL.into(), vpk_bytes(&["sounds/b/z.vsnd_c"], 100, 2)),
        (
            "addons/pak03_dir.vpk".into(),
            vpk_bytes(&["materials/c/w.vmat_c"], 100, 3),
        ),
        (
            "width/two.vpk".into(),
            vpk_bytes(&["materials/c/w.vmat_c"], 100, 4),
        ),
    ])
}

fn url(serial: u64, path: &str) -> String {
    format!("commit/{}/pack/{path}", commit(serial))
}

fn fetch_events(store: &Store, server: &Server) -> Vec<(Fetch, Option<PathBuf>)> {
    let mut seen = Vec::new();
    fetch::run(store, &server.net(), "7.0.0", Duration::ZERO, &mut |e, d| {
        seen.push((e, d))
    });
    seen
}

fn end(seen: &[(Fetch, Option<PathBuf>)]) -> &Fetch {
    &seen.last().unwrap().0
}

fn files_of(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else {
                let name = p.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(name, std::fs::read(p).unwrap());
            }
        }
    }
    out
}

/// tidy() steps aside while any set is being filled, and the other tests fill theirs at the same time.
fn tidy(store: &Store, in_use: &Path, gone: &Path) {
    for _ in 0..600 {
        fetch::tidy(store, Some(in_use));
        if !gone.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("{} is still there", gone.display());
}

/// The commit files asked for, without their commit.
fn downloads(server: &Server) -> Vec<String> {
    let mut out: Vec<String> = server
        .take_asked()
        .into_iter()
        .filter_map(|p| p.strip_prefix("commit/").map(str::to_string))
        .map(|p| p.split_once("/pack/").unwrap().1.to_string())
        .collect();
    out.sort();
    out
}

#[test]
fn the_first_fetch_gives_a_view_and_then_the_whole_set() {
    let server = Server::new();
    let files = pack("1.0.0");
    assert!(files[BIG].len() > TREE_OVER);
    server.publish(&files, 1, "");
    let store = Store::new(temp("first"));
    // hold the big file back until the view was looked at
    let mut seen = Vec::new();
    let mut view_read = false;
    fetch::run(&store, &server.net(), "7.0.0", Duration::ZERO, &mut |e, d| {
        if e == Fetch::View {
            let view = d.clone().unwrap();
            // the engine reads the head as it reads the whole file
            assert_eq!(
                std::fs::read(view.join(BIG)).unwrap(),
                head_of(&files[BIG]),
                "the stub"
            );
            let want: Vec<String> = ["models/a/x.vmdl_c", "models/a/y.vmdl_c"]
                .map(String::from)
                .to_vec();
            let got: Vec<String> = vpk::read(&view.join(BIG), None)
                .unwrap()
                .keys()
                .map(|k| k.to_string())
                .collect();
            assert_eq!(got, want);
            for small in [SMALL, "width/two.vpk", "manifest.json", "gameinfo.gi"] {
                assert_eq!(std::fs::read(view.join(small)).unwrap(), files[small], "{small}");
            }
            let session = Session::new(Options::default(), view.clone()).unwrap();
            assert_eq!((session.pack.serial, session.pack.version.as_str()), (1, "1.0.0"));
            assert_eq!(fetch::check_for_install(&view), Err(NotReady::Downloading));
            view_read = true;
        }
        seen.push((e, d));
    });
    assert!(view_read);
    let (_, set) = fetch::current(&store).expect("a set in use");
    assert_eq!(seen.last().unwrap(), &(Fetch::Ready, Some(set.join("pack"))));
    assert_eq!(files_of(&set.join("pack")), files);
    assert!(set.ends_with("1-00000001"));
    assert_eq!(fetch::check_for_install(&set.join("pack")), Ok(()));
    // every mod is pending at first, fewer as files arrive; the share goes up to 1
    let steps: Vec<(f64, Vec<String>)> = seen
        .iter()
        .filter_map(|(e, _)| match e {
            Fetch::Getting { share, pending, .. } => Some((*share, pending.clone())),
            _ => None,
        })
        .collect();
    assert!(steps.windows(2).all(|w| w[0].0 <= w[1].0), "{steps:?}");
    assert_eq!(steps.last().unwrap().0, 1.0);
    assert!(steps.iter().any(|s| s.1.contains(&"Big".to_string())));
    assert!(steps.last().unwrap().1.is_empty(), "{steps:?}");
    // the big file's head came as a file of its own (several are asked for at once, so in no fixed order)
    let asked = server.take_asked();
    for part in [".tree.gz", ".gz"] {
        let path = url(1, &format!("{BIG}{part}"));
        assert!(asked.contains(&path), "{path}: {asked:?}");
    }
    assert_eq!(asked[0], "raw/mods.json");
    // a second time there is nothing to do
    let again = fetch_events(&store, &server);
    assert_eq!(end(&again), &Fetch::Ready);
    assert_eq!(server.take_asked(), ["raw/mods.json"]);
}

#[test]
fn a_cut_download_is_taken_up_where_it_stopped() {
    let server = Server::new();
    let files = pack("1.0.0");
    server.publish(&files, 1, "");
    let big = url(1, &format!("{BIG}.gz"));
    // once: tried again within the same fetch
    server.cut(&url(1, "manifest.json"), 1);
    // every try: the fetch gives up
    server.cut(&big, 3);
    let store = Store::new(temp("cut"));
    let seen = fetch_events(&store, &server);
    assert!(
        matches!(end(&seen), Fetch::Failed { why } if why.contains("cut off")),
        "{seen:?}"
    );
    assert!(fetch::current(&store).is_none());
    let set = store.dir.join("sets/1-00000001");
    assert!(!set.join("done").exists() && !set.join("pack").join(BIG).exists());
    assert_eq!(std::fs::read(set.join("pack").join(SMALL)).unwrap(), files[SMALL]);
    assert_eq!(server.take_asked().iter().filter(|p| **p == big).count(), 3);
    // the next one asks for that file only
    let seen = fetch_events(&store, &server);
    assert_eq!(end(&seen), &Fetch::Ready, "{seen:?}");
    assert_eq!(downloads(&server), [format!("{BIG}.gz")]);
    assert_eq!(files_of(&set.join("pack")), files);
    assert!(
        !std::fs::read_dir(set.join("pack/addons"))
            .unwrap()
            .any(|e| e.unwrap().path().extension().unwrap() == "part")
    );
}

#[test]
fn a_damaged_download_is_thrown_away() {
    let server = Server::new();
    let files = pack("1.0.0");
    server.publish(&files, 1, "");
    let big = url(1, &format!("{BIG}.gz"));
    let good = server.get(&big).unwrap();
    let other = gzip(&vpk_bytes(
        &["models/a/x.vmdl_c", "models/a/y.vmdl_c"],
        200_000,
        9,
    ));
    let mut tail = good.clone();
    tail.extend(b"more");
    for (what, bytes) in [
        ("another file", other),
        ("not gzip", b"nothing like it".to_vec()),
        ("bytes after the end", tail),
        ("longer", gzip(&vec![0; files[BIG].len() * 2])),
    ] {
        server.put(&big, bytes);
        let store = Store::new(temp("damaged"));
        let seen = fetch_events(&store, &server);
        assert!(
            matches!(end(&seen), Fetch::Failed { why } if why.contains("damaged")),
            "{what}: {seen:?}"
        );
        assert!(fetch::current(&store).is_none(), "{what}");
        assert!(
            !store.dir.join("sets/1-00000001/pack").join(BIG).exists(),
            "{what}"
        );
    }
    server.remove(&big);
    let store = Store::new(temp("gone"));
    let seen = fetch_events(&store, &server);
    assert!(
        matches!(end(&seen), Fetch::Failed { why } if why.contains("404")),
        "{seen:?}"
    );
}

#[test]
fn only_what_changed_is_downloaded() {
    let server = Server::new();
    let mut files = pack("1.0.0");
    server.publish(&files, 1, "");
    let store = Store::new(temp("changed"));
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    server.take_asked();
    files.insert(SMALL.into(), vpk_bytes(&["sounds/b/z.vsnd_c"], 120, 7));
    server.publish(&files, 2, "");
    let index = fetch::read_index(&server.net()).unwrap();
    let set = fetch::download(&store, &server.net(), &index, Duration::ZERO, &mut |_| {}).unwrap();
    assert_eq!(downloads(&server), [format!("{SMALL}.gz")]);
    assert_eq!(files_of(&set.join("pack")), files);
    // not in use until it is taken into use
    assert_eq!(fetch::current(&store).unwrap().0.serial, 1);
    fetch::use_set(&store, &set).unwrap();
    assert_eq!(fetch::current(&store).unwrap().0.serial, 2);
    // tidying drops the old one, and keeps the one the window still reads and a newer half one
    let old = store.dir.join("sets/1-00000001");
    let newer = store.dir.join("sets/3-00000003");
    std::fs::create_dir_all(&newer).unwrap();
    std::fs::create_dir_all(store.dir.join("pack/abc")).unwrap();
    tidy(&store, &old.join("pack"), &store.dir.join("pack"));
    assert!(old.exists() && newer.exists());
    tidy(&store, &set.join("pack"), &old);
    assert!(newer.exists() && set.exists());
    assert!(!set.join("view").exists() && !set.join("trees").exists());
}

#[test]
fn an_older_or_equal_list_is_ignored() {
    let server = Server::new();
    let files = pack("2.0.0");
    server.publish(&files, 5, "");
    let store = Store::new(temp("stale"));
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    server.take_asked();
    // the CDN may give the list from before for some minutes, and the same number never means something new
    for serial in [4, 5] {
        server.publish(&pack("1.0.0"), serial, "");
        assert!(matches!(
            fetch::wanted(&store, &server.net(), "7.0.0"),
            Ok(fetch::Wanted::Nothing)
        ));
        assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
        assert!(downloads(&server).is_empty());
        assert_eq!(fetch::current(&store).unwrap().0.pack, "2.0.0");
    }
    // the saved set damaged: an older list must not replace it, the same one repairs it
    let (_, set) = fetch::current(&store).unwrap();
    std::fs::remove_file(set.join("pack").join(SMALL)).unwrap();
    assert!(fetch::current(&store).is_none());
    server.publish(&pack("1.0.0"), 4, "");
    let seen = fetch_events(&store, &server);
    assert!(
        matches!(end(&seen), Fetch::Failed { why } if why.contains("old list")),
        "{seen:?}"
    );
    server.publish(&files, 5, "");
    server.take_asked();
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    assert_eq!(downloads(&server), [format!("{SMALL}.gz")]);
}

#[test]
fn a_changed_file_stops_the_install_and_is_fetched_again() {
    let server = Server::new();
    let files = pack("1.0.0");
    server.publish(&files, 1, "");
    let store = Store::new(temp("repair"));
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    let (_, set) = fetch::current(&store).unwrap();
    let mut bytes = files[BIG].clone();
    *bytes.last_mut().unwrap() ^= 1;
    std::fs::write(set.join("pack").join(BIG), bytes).unwrap();
    // the size is right, so the app starts with it; the install looks closer
    assert!(fetch::current(&store).is_some());
    assert_eq!(
        fetch::check_for_install(&set.join("pack")),
        Err(NotReady::Damaged)
    );
    assert!(fetch::current(&store).is_none());
    server.take_asked();
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    assert_eq!(downloads(&server), [format!("{BIG}.gz")]);
    assert_eq!(files_of(&set.join("pack")), files);
}

#[test]
fn every_changed_file_is_found_and_the_others_stay() {
    let server = Server::new();
    let files = pack("1.0.0");
    server.publish(&files, 1, "");
    let store = Store::new(temp("repair-two"));
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    let pack = fetch::current(&store).unwrap().1.join("pack");
    for name in [BIG, SMALL] {
        let mut bytes = files[name].clone();
        bytes[0] ^= 1;
        std::fs::write(pack.join(name), bytes).unwrap();
    }
    assert_eq!(fetch::check_for_install(&pack), Err(NotReady::Damaged));
    let mut left = files.clone();
    left.retain(|name, _| ![BIG, SMALL].contains(&name.as_str()));
    assert_eq!(files_of(&pack), left);
}

#[test]
fn a_list_for_a_newer_app_waits_for_the_app() {
    let server = Server::new();
    server.publish(&pack("1.0.0"), 1, ",\"minApp\":\"7.1.0\"");
    let store = Store::new(temp("minapp"));
    let seen = fetch_events(&store, &server);
    assert!(
        matches!(end(&seen), Fetch::NeedsApp { why } if why.contains("7.1.0")),
        "{seen:?}"
    );
    assert!(downloads(&server).is_empty());
    server.publish(&pack("1.0.0"), 1, ",\"minApp\":\"7.0.0\"");
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    // with a set saved, it stays
    server.publish(&pack("2.0.0"), 2, ",\"minApp\":\"7.1.0\"");
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    assert_eq!(fetch::current(&store).unwrap().0.pack, "1.0.0");
}

#[test]
fn without_a_connection_the_saved_set_is_used() {
    let server = Server::new();
    server.publish(&pack("1.0.0"), 1, "");
    let store = Store::new(temp("offline"));
    // port 1, where nobody listens: a port that was free a moment ago may be another test's server by now
    let net = Redirect {
        inner: HttpDownloader,
        server: "http://127.0.0.1:1/".into(),
    };
    let offline = |store: &Store| {
        let mut seen = Vec::new();
        fetch::run(store, &net, "7.0.0", Duration::ZERO, &mut |e, d| {
            seen.push((e, d))
        });
        seen
    };
    assert_eq!(end(&offline(&store)), &Fetch::Offline);
    assert_eq!(end(&fetch_events(&store, &server)), &Fetch::Ready);
    assert_eq!(end(&offline(&store)), &Fetch::Ready);
    // no list published at all
    let none = Server::new();
    let seen = fetch_events(&Store::new(temp("none")), &none);
    assert!(matches!(end(&seen), Fetch::Failed { why } if why.contains("not published")));
}

#[test]
fn a_list_with_a_path_out_of_the_pack_is_refused() {
    let server = Server::new();
    let text = server.publish_files(&pack("1.0.0"), 1, "");
    for bad in [
        "../../evil.vpk",
        "/evil.vpk",
        "addons\\\\evil.vpk",
        "C:/evil.vpk",
        "addons/evil.exe",
    ] {
        server.put(
            "raw/mods.json",
            text.replace("\"width/two.vpk\"", &format!("\"{bad}\"")),
        );
        let store = Store::new(temp("path"));
        let seen = fetch_events(&store, &server);
        assert!(
            matches!(end(&seen), Fetch::Failed { why } if why.contains("damaged")),
            "{bad}: {seen:?}"
        );
        assert!(!store.dir.join("sets").exists(), "{bad}");
    }
}

#[test]
fn what_beta_3_unpacked_is_not_downloaded_again() {
    let server = Server::new();
    let mut files = pack("1.0.0");
    let store = Store::new(temp("beta3"));
    // as 7.0.0-beta.3 left it: pack\<hash>\<version>\CHANGELOG.txt and pack\<hash>\<version>\pack\...
    let old = store.dir.join("pack/0123456789abcdef/1.0.0");
    for (path, bytes) in &files {
        let target = match path.as_str() {
            "CHANGELOG.txt" => old.join(path),
            _ => old.join("pack").join(path),
        };
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes).unwrap();
    }
    files.insert(SMALL.into(), vpk_bytes(&["sounds/b/z.vsnd_c"], 130, 8));
    server.publish(&files, 1, "");
    let seen = fetch_events(&store, &server);
    assert_eq!(end(&seen), &Fetch::Ready, "{seen:?}");
    assert_eq!(downloads(&server), [format!("{SMALL}.gz")]);
    // the view is complete too: the big file's head is cut from the copy
    let (_, set) = fetch::current(&store).unwrap();
    assert_eq!(
        std::fs::read(set.join("view/pack").join(BIG)).unwrap(),
        head_of(&files[BIG])
    );
    assert_eq!(files_of(&set.join("pack")), files);
    // the old copy stays until the new set is complete, then goes
    assert!(store.dir.join("pack").exists());
    tidy(&store, &set.join("pack"), &store.dir.join("pack"));
}

const STOCK_GI: &str = "\"GameInfo\"\r\n{\r\n\tgame\t\t\"citadel\"\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcore\r\n\t\t}\r\n\t}\r\n\tEngine2\r\n\t{\r\n\t\t\"UserSettingsPathID\"\t\t\"USRLOCAL\"\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"fps_max\"\t\t\"400\"\r\n\t}\r\n}\r\n";

/// A made-up game and Steam folder.
fn practice_pc(tag: &str) -> PathBuf {
    let root = temp(tag);
    let put = |path: &str, text: &str| {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    put(MARKER, "");
    put("game/game/citadel/gameinfo.gi", STOCK_GI);
    std::fs::create_dir_all(root.join("game/game/citadel/cfg")).unwrap();
    std::fs::create_dir_all(root.join("game/game/citadel/addons")).unwrap();
    put(
        "steam/userdata/1001/1422450/local/cfg/video.txt",
        "\"video.cfg\"\r\n{\r\n\t\"setting.knowndevice\"\t\t\"1\"\r\n\t\"setting.defaultres\"\t\t\"2560\"\r\n\t\"setting.defaultresheight\"\t\t\"1440\"\r\n}\r\n",
    );
    root
}

/// What the page is told, without what names the folder the pack was read from.
fn setup_of(sandbox: &Path, pack: PathBuf) -> serde_json::Value {
    let options = Options {
        sandbox: Some(sandbox.to_path_buf()),
        ..Options::default()
    };
    let session = Session::new(options, pack).unwrap();
    serde_json::to_value(session.setup("7.0.0")).unwrap()
}

#[test]
fn what_is_in_the_game_is_recognised_from_the_view_alone() {
    need_pack!();
    let server = Server::new();
    server.publish(&pack_files(), 1, "");
    let pc = practice_pc("real");
    let options = Options {
        sandbox: Some(pc.clone()),
        ..Options::default()
    };
    let mods = Mods::new(options, None);
    assert!(mods.nothing_to_read());
    assert!(mods.with(|_| ()).unwrap().is_none());
    let mut states = Vec::new();
    mods.fetch(&server.net(), "7.0.0", Duration::ZERO, &mut |e| states.push(e));
    assert_eq!(states.last(), Some(&Fetch::Ready), "{states:?}");
    assert!(states.contains(&Fetch::View));
    let (_, set) = fetch::current(mods.store.as_ref().unwrap()).unwrap();
    let (view, full) = (set.join("view/pack"), set.join("pack"));
    assert_eq!(setup_of(&pc, view.clone()), setup_of(&pc, full.clone()));

    // with the pack in the game, in choices that are told apart by the variant files
    let picks: [(&str, serde_json::Value); 4] = [
        ("flash", "classic".into()),
        ("thick", "2".into()),
        ("voice", 50.into()),
        ("snow", "off".into()),
    ];
    let installed = mods
        .with(|s| {
            let mut choices = s.setup("7.0.0").choices;
            for (key, value) in picks.clone() {
                choices[key] = value;
            }
            let choices = serde_json::from_value(choices).unwrap();
            run::install(s, &choices, &mut |_| {})
        })
        .unwrap()
        .unwrap();
    assert!(installed.ok, "{installed:?}");
    let (from_view, from_full) = (setup_of(&pc, view), setup_of(&pc, full));
    assert_eq!(from_view["choices"], from_full["choices"]);
    for (key, value) in picks {
        assert_eq!(from_view["choices"][key], value, "{key}");
    }
    assert_eq!(from_view["skins"], serde_json::json!([]));
    assert_eq!(from_view, from_full);
    let _ = std::fs::remove_dir_all(pc);
}

#[test]
fn a_sol_map_for_an_older_game_map_is_reported_and_stays() {
    let pc = practice_pc("sol");
    let valve = pc.join("game/game/citadel/maps/dl_midtown.vpk");
    let installed = pc.join("game/game/citadel/addons/maps/dl_midtown.vpk");
    for file in [&valve, &installed] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    std::fs::write(&valve, b"the game's map").unwrap();
    std::fs::write(&installed, b"Sol's map").unwrap();

    let mut files = pack("1.0.0");
    let mut manifest: serde_json::Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    manifest["sol"] = serde_json::json!({
        "version": "1.2", "build": "b", "zipName": "s.zip", "zipBytes": 0, "lowDetail": "maps/low.vpk",
        "maps": [{"id": "dl_midtown", "name": "Midtown", "zipPath": "m.vpk", "buildInfo": "i.json", "md5": "AA",
            "bytes": installed.metadata().unwrap().len(),
            "signature": dlpack_core::maps::map_signature(&valve).unwrap()}],
    });
    files.insert("manifest.json".into(), manifest.to_string().into_bytes());
    let dir = temp("sol pack");
    for (path, bytes) in &files {
        let target = dir.join("pack").join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes).unwrap();
    }

    let before = setup_of(&pc, dir.join("pack"));
    assert_eq!(before["found"], true, "{before}");
    assert_eq!(before["solStale"], false);
    assert_eq!(before["sol"], true);

    // Deadlock changes its map: the Sol one is for the old map now
    std::fs::write(&valve, b"the game's new map").unwrap();
    let after = setup_of(&pc, dir.join("pack"));
    assert_eq!(after["solStale"], true, "{after}");
    // still offered, because it is in the game, and nothing about the picks changes
    assert_eq!(after["sol"], true);
    assert_eq!(after["choices"], before["choices"]);
    assert_eq!(std::fs::read(&installed).unwrap(), b"Sol's map");

    // none in the game: nothing to report, and no new download is offered for the changed map
    std::fs::remove_file(&installed).unwrap();
    let none = setup_of(&pc, dir.join("pack"));
    assert_eq!((&none["solStale"], &none["sol"]), (&false.into(), &false.into()));
    let _ = std::fs::remove_dir_all(pc);
}

/// The list that is published must pass the app's own rules, not only the publishing tool's.
#[test]
fn the_repository_s_own_list_is_one_the_app_takes() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods.json");
    let Ok(bytes) = std::fs::read(file) else {
        return;
    };
    let index = dlpack_shell::fetch::Index::parse(&bytes).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(index.files.iter().any(|f| f.path == "manifest.json"));
}
