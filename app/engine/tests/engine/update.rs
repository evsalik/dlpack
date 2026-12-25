use crate::common::server::Server;
use crate::mods::pack;
use crate::pc::Pc;
use dlpack_core::download::HttpDownloader;
use dlpack_engine::{Engine, Start};
use dlpack_model::Picks;
use dlpack_model::flow::{Fetch, Update};
use dlpack_shell::update::Redirect;

/// The app on `pc`, with `server` for GitHub.
pub fn app(pc: &Pc, server: &Server) -> Engine {
    Engine::new(pc.start()).with_net(server.net()).with_game(|| false)
}

fn fetch(engine: &Engine) -> Vec<Fetch> {
    let mut news = Vec::new();
    engine.fetch(&mut |n| news.push(n)).unwrap();
    news
}

pub fn check(engine: &Engine) -> Vec<Update> {
    let mut news = Vec::new();
    engine.check(true, &mut |n| news.push(n)).unwrap();
    news
}

#[test]
fn the_first_mods_come_and_can_be_read_before_they_are_all_here() {
    let (pc, server) = (Pc::new("fetch"), Server::new());
    server.publish(&pack("1.0.0"), 1, "");
    let engine = app(&pc, &server);
    let mut read = Vec::new();
    let mut shares = Vec::new();
    let mut each = |news: Fetch| match news.state.as_str() {
        "getting" => shares.push(news.share),
        state => read.push((state.to_string(), engine.setup().unwrap().unwrap().pack)),
    };
    engine.fetch(&mut each).unwrap();
    let there = |state: &str| (state.to_string(), "1.0.0".to_string());
    assert_eq!(read, [there("view"), there("ready")]);
    assert!(shares.windows(2).all(|w| w[0] <= w[1]) && shares.last() == Some(&1.0));
}

#[test]
fn without_a_server_the_first_fetch_and_a_look_say_so() {
    let pc = Pc::new("offline");
    // nothing listens on port 9 of this PC
    let nowhere = Redirect {
        inner: HttpDownloader,
        server: "http://127.0.0.1:9/".into(),
    };
    let engine = Engine::new(pc.start()).with_net(nowhere);
    assert_eq!(fetch(&engine).last().unwrap().state, "offline");
    assert_eq!(check(&engine).last().unwrap().state, "offline");
    // with a pack of one's own nothing is looked for
    assert!(
        check(&Engine::new(Start {
            pack: Some(pc.root.clone()),
            ..pc.start()
        }))
        .is_empty()
    );
}

#[test]
fn a_new_pack_is_downloaded_by_a_look_and_used_when_asked() {
    let (pc, server) = (Pc::new("newer"), Server::new());
    server.publish(&pack("1.0.0"), 1, "");
    let engine = app(&pc, &server);
    fetch(&engine);
    server.publish(&pack("1.1.0"), 2, "");
    let news = check(&engine);
    assert_eq!(news[0].state, "checking");
    let last = news.last().unwrap();
    assert_eq!(
        (last.state.as_str(), last.version.as_deref()),
        ("pack", Some("1.1.0"))
    );
    let shown = || engine.setup().unwrap().unwrap().pack;
    assert_eq!(shown(), "1.0.0");
    engine.use_pack().unwrap();
    assert_eq!(shown(), "1.1.0");
    assert_eq!(check(&engine).last().unwrap().state, "current");
}

#[test]
fn an_app_that_does_not_update_itself_does_not_restart() {
    let pc = Pc::new("review");
    let why = Engine::new(Start {
        pack: Some(pc.root.clone()),
        ..pc.start()
    })
    .restart(&Picks::default(), None)
    .unwrap_err();
    assert_eq!(why, "This build does not replace itself.");
}
