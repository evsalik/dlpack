//! The gallery: one window with every part of the kit in it, for pictures and for trying the
//! parts by hand. It is also the shortest example of how a screen uses the kit.
//!
//! What it shows is the Mods page as the 1.3.x page drew it, with sample data, so that its
//! pictures can be laid over pictures of that page. `--extras` adds the parts that page did
//! not have: links inside wrapped text, a panel that opens gently, a group that dims. `--buttons` shows every
//! button in every state instead. `--fields`
//! shows sliders and number boxes in a window of their own instead, `--pictures` rows with an eye and the
//! picture it opens, drawn from made-up scenes.
//!
//! `--zoom 1.5` draws it larger, `--at 0,0` places the window (Linux), `--group 3` opens
//! another group, `--told` starts with the explanations open. `--virtual` stops the clock, so
//! that `--play` decides the moment: `--play "what,adv:120,flip:2,adv:60"`. Steps: `what`,
//! `flip:N`, `pick:ROW:N`, `group:N`, `all`, `picture`, `dim`, `eye:ROW` and
//! `late` (with `--pictures`; `late` = the pictures are still being read, once more = they have come), `adv:MS` (stopped clock), `wait:MS` (real time), `quit`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod buttons;
mod fields;
mod pictures;
mod sample;
mod scene;

use std::time::Duration;

use dlpack_kit::gpui::{
    self, App, Bounds, Context, ElementId, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    point, prelude::*, px, size,
};
use dlpack_kit::motion::{ARRIVE_MS, ARRIVE_SLIDE, arrived};
use dlpack_kit::{
    BASE, Brush, ChoiceRow, Column, Dot, FILL, Fade, FootLine, GOLD, GOLD_UP, GentlePanel, INK, Key, Kit,
    KitOptions, Link, LinkedText, MID, Mark, Note, ON_GOLD, PANEL, Plates, SwitchRow, Tab, Tabs, Touch, Type,
    WELL, col, mix, painted, press_share, ring, root, stop, text, thinned, z, zoom,
};
use sample::{GROUPS, MODS_TAB, TABS};

const WIDTH: f32 = 560.0;
const PAD: f32 = 28.0;
const ROW: f32 = 504.0;
const PICTURE: f32 = 150.0;

#[derive(Clone, Debug)]
enum Step {
    What,
    Flip(usize),
    Pick(usize, usize),
    Group(usize),
    All,
    Picture,
    Dim,
    Eye(usize),
    Late,
    Advance(f64),
    Wait(u64),
    Quit,
}

impl Step {
    fn parse(s: &str) -> Option<Step> {
        let mut it = s.trim().split(':');
        let name = it.next()?;
        let mut n = || it.next().and_then(|v| v.parse::<usize>().ok());
        Some(match name {
            "what" => Step::What,
            "flip" => Step::Flip(n()?),
            "pick" => Step::Pick(n()?, n()?),
            "group" => Step::Group(n()?),
            "all" => Step::All,
            "picture" => Step::Picture,
            "dim" => Step::Dim,
            "eye" => Step::Eye(n()?),
            "late" => Step::Late,
            "adv" => Step::Advance(n()? as f64),
            "wait" => Step::Wait(n()? as u64),
            "quit" => Step::Quit,
            _ => return None,
        })
    }
}

#[derive(Clone)]
struct Options {
    zoom: f32,
    at: Option<(i32, i32)>,
    group: usize,
    told: bool,
    extras: bool,
    buttons: bool,
    fields: bool,
    pictures: bool,
    stopped_clock: bool,
    play: Vec<Step>,
}

fn options() -> Options {
    let mut o = Options {
        zoom: 1.0,
        at: None,
        group: 0,
        told: false,
        extras: false,
        buttons: false,
        fields: false,
        pictures: false,
        stopped_clock: false,
        play: Vec::new(),
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let value = args.get(i + 1).map(String::as_str);
        let mut took = 2;
        match (args[i].as_str(), value) {
            ("--zoom", Some(v)) => o.zoom = v.parse().unwrap_or(1.0f32).clamp(0.5, 3.0),
            ("--at", Some(v)) => {
                let mut p = v.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
                o.at = p.next().zip(p.next());
            }
            ("--group", Some(v)) => o.group = v.parse().unwrap_or(1usize).clamp(1, GROUPS.len()) - 1,
            ("--play", Some(v)) => o.play = v.split(',').filter_map(Step::parse).collect(),
            (flag, _) => {
                took = 1;
                match flag {
                    "--told" => o.told = true,
                    "--extras" => o.extras = true,
                    "--buttons" => o.buttons = true,
                    "--fields" => o.fields = true,
                    "--pictures" => o.pictures = true,
                    "--virtual" => o.stopped_clock = true,
                    _ => {}
                }
            }
        }
        i += took;
    }
    o
}

/// A group's rows from top to bottom: choices, then switches, one or two to a row.
#[derive(Clone, Copy)]
enum Line {
    Choice(usize),
    Full(usize),
    Pair(usize, Option<usize>),
}

fn lines_of(group: usize) -> Vec<Line> {
    let g = &GROUPS[group];
    let mut lines: Vec<Line> = (0..g.choices.len()).map(Line::Choice).collect();
    if g.full {
        lines.extend((0..g.mods.len()).map(Line::Full));
    } else {
        lines.extend(
            (0..g.mods.len())
                .step_by(2)
                .map(|i| Line::Pair(i, (i + 1 < g.mods.len()).then_some(i + 1))),
        );
    }
    lines
}

struct Gallery {
    extras: bool,
    group: usize,
    /// +1 when the open group lies right of the one before, -1 when left: its rows come in
    /// from that side.
    from: f32,
    told: bool,
    on: Vec<Vec<bool>>,
    picked: Vec<usize>,
    picture: bool,
    dim: bool,
}

impl Gallery {
    fn new(options: &Options) -> Self {
        Self {
            extras: options.extras,
            group: options.group,
            from: 1.0,
            told: options.told,
            on: GROUPS
                .iter()
                .map(|g| g.mods.iter().map(|m| m.on).collect())
                .collect(),
            picked: GROUPS[2].choices.iter().map(|c| c.picked).collect(),
            picture: false,
            dim: false,
        }
    }

    fn open_group(&mut self, group: usize) {
        if group != self.group && group < GROUPS.len() {
            self.from = if group > self.group { 1.0 } else { -1.0 };
            self.group = group;
        }
    }

    fn switch_all(&mut self) {
        let all_on = self.on[self.group].iter().all(|on| *on);
        self.on[self.group].fill(!all_on);
    }
}

impl Plays for Gallery {
    fn play(&mut self, step: &Step) {
        match step {
            Step::What => self.told = !self.told,
            Step::Flip(n) => {
                if let Some(on) = self.on[self.group].get_mut(n.saturating_sub(1)) {
                    *on = !*on;
                }
            }
            Step::Pick(row, n) => {
                if let Some(picked) = self.picked.get_mut(row.saturating_sub(1)) {
                    *picked = n.saturating_sub(1);
                }
            }
            Step::Group(n) => self.open_group(n.saturating_sub(1)),
            Step::All => self.switch_all(),
            Step::Picture => self.picture = !self.picture,
            Step::Dim => self.dim = !self.dim,
            Step::Eye(_) | Step::Late | Step::Advance(_) | Step::Wait(_) | Step::Quit => {}
        }
    }
}

impl Gallery {
    /// The mustard button. A screen draws a button of its own like this: the kit gives the
    /// press, the ring and the colours.
    fn button(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let kit = Kit::of(cx);
        let key = Key::new(&ElementId::from("install"));
        let hover = kit.fade(key, if kit.hovered(key) { 1.0 } else { 0.0 });
        let press = press_share(&kit, key);
        let gold = mix(col(GOLD), col(GOLD_UP), hover);
        // the word shrinks with the box, around the same middle
        let ty = Type::BUTTON.pressed(press);
        let word = kit.width(window, "Install", ty);
        let top = 11.0 + (Type::BUTTON.size - ty.size) * 11.0 / 15.0;
        let focus = stop(key, window, cx);
        let mut button = div()
            .id("install")
            .relative()
            .w(z(128.0))
            .h(z(44.0))
            .track_focus(&focus.handle)
            .child(painted(move |b: &mut Brush| b.pressed_box(9.0, gold, press)))
            .child(
                text("Install", ty, col(ON_GOLD))
                    .absolute()
                    .left(z((128.0 - word) / 2.0))
                    .top(z(top)),
            );
        if focus.ring {
            button = button.child(ring(9.0, 2.0));
        }
        button.touch(key, cx)
    }

    fn top(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let kit = Kit::of(cx);
        let name_w = kit.width(window, "Deadlock Pack ", Type::SMALL);
        let total = "about +49% FPS";
        let total_ty = Type {
            even_figures: true,
            ..Type::NOTE_TIGHT
        };
        let tabs = TABS.iter().map(|(name, dot)| match dot {
            0 => Tab::new(*name),
            1 => Tab::new(*name)
                .dot(Dot::Ink)
                .tip("Something here differs from what is recommended"),
            _ => Tab::new(*name).dot(Dot::Gold).tip("New since your last install"),
        });
        let place = |x: f32, y: f32| div().absolute().left(z(x)).top(z(y));
        div()
            .relative()
            .flex_none()
            .h(z(168.0))
            .child(place(PAD, 7.0).child(text("Deadlock Pack", Type::SMALL, col(MID))))
            .child(place(PAD + name_w + 4.0, 7.0).child(text("kit", Type::SMALL, thinned(col(MID), 0.75))))
            .child(place(PAD, 50.0).child(text("Your setup is ready", Type::HEADING, col(INK))))
            .child(
                place(PAD, 84.0).child(
                    Link::new("changes", "2 changes from recommended")
                        .ty(Type::BODY)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.on = GROUPS.iter().map(|g| vec![true; g.mods.len()]).collect();
                            cx.notify();
                        })),
                ),
            )
            .child(
                place(380.0 - kit.width(window, total, total_ty), 88.0).child(text(
                    total,
                    total_ty,
                    col(MID),
                )),
            )
            .child(place(404.0, 56.0).child(self.button(window, cx)))
            .child(place(PAD, 120.0).child(Tabs::thick("tabs").tabs(tabs).open(Some(MODS_TAB)).spread(ROW)))
    }

    /// The parts the 1.3.x page did not have.
    fn extras(&self, picture_id: ElementId, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let running = LinkedText::new("running", 300.0)
            .fade(Fade::new(1.0, BASE))
            .plain("Deadlock is running. Close it, or ")
            .link(
                "install now and restart the game later",
                cx.listener(|this, _, _, cx| {
                    this.dim = !this.dim;
                    cx.notify();
                }),
            )
            .plain(". Nothing is changed before you press Install.");
        let links = div()
            .flex()
            .flex_row()
            .flex_none()
            .gap(z(18.0))
            .h(z(22.0))
            .child(
                Link::new("eye", "Show a picture")
                    .lit(self.picture)
                    .quiet_line()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.picture = !this.picture;
                        cx.notify();
                    })),
            )
            .child(
                Link::new(
                    "dim",
                    if self.dim {
                        "Light the rows"
                    } else {
                        "Dim the rows"
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.dim = !this.dim;
                    cx.notify();
                })),
            );
        let picture = GentlePanel::new(picture_id, PICTURE)
            .open(self.picture)
            .behind(BASE)
            .content(|now| {
                let there = now.alpha as f32;
                div().size_full().pt(z(8.0)).child(
                    div()
                        .size_full()
                        .rounded(z(9.0))
                        .bg(thinned(col(WELL), there))
                        .border(z(1.0))
                        .border_color(thinned(col(FILL), there))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(text(
                            "The picture of a setting opens like this",
                            Type::NOTE,
                            thinned(col(MID), there),
                        )),
                )
            });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .px(z(PAD))
            .pt(z(16.0))
            .child(running)
            .child(div().flex_none().h(z(10.0)))
            .child(links)
            .child(picture)
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        kit.frame(window);
        let group = self.group;
        let g = &GROUPS[group];
        let lines = lines_of(group);

        // every explanation broken into lines, and from them the heights
        let full_w = SwitchRow::text_width(SwitchRow::FULL_WIDTH);
        let half_w = SwitchRow::text_width(SwitchRow::HALF_WIDTH);
        let said: Vec<_> = g
            .mods
            .iter()
            .map(|m| kit.wrap(window, m.what, Type::NOTE, if g.full { full_w } else { half_w }))
            .collect();
        let said_choice: Vec<_> = g
            .choices
            .iter()
            .map(|c| kit.wrap(window, c.what, Type::NOTE, ROW))
            .collect();
        let rooms: Vec<f64> = lines
            .iter()
            .map(|line| {
                let n = match *line {
                    Line::Choice(i) => said_choice[i].len(),
                    Line::Full(i) => said[i].len(),
                    Line::Pair(a, b) => said[a].len().max(b.map_or(0, |b| said[b].len())),
                };
                SwitchRow::room(n) as f64
            })
            .collect();
        let unroll = kit.unroll(Key::from("told").part(group as u64), self.told, lines.len());
        let bases: f32 = lines
            .iter()
            .map(|line| match line {
                Line::Pair(..) => SwitchRow::HALF_HEIGHT,
                _ => SwitchRow::FULL_HEIGHT,
            })
            .sum();
        let hints = g
            .mods
            .iter()
            .map(|m| m.about)
            .chain(g.choices.iter().map(|c| c.about));
        let foot = FootLine::room(&kit, window, hints, ROW);
        let picture_id = ElementId::from("picture");
        let extras = if self.extras {
            16.0 + 3.0 * Type::BODY.line
                + 10.0
                + 22.0
                + GentlePanel::room(&kit, &picture_id, self.picture, PICTURE)
                + 20.0
        } else {
            0.0
        };
        let height = 220.0 + bases + unroll.room(&rooms) as f32 + foot + extras;
        let wanted = size(px((WIDTH * zoom()).round()), px((height * zoom()).round()));
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }

        // rows of a newly opened group fade in and slide the last 10 px from its side
        let come = kit
            .since_change(Key::from("rows"), group as u64)
            .map_or(1.0, |ms| arrived(ms, 0.0, ARRIVE_MS));
        let slide = self.from * (ARRIVE_SLIDE * (1.0 - come)) as f32;
        let lit = kit.fade(Key::from("dim"), if self.dim { 0.35 } else { 1.0 });
        let fade = Fade::new(come as f32 * lit, PANEL);

        let all_on = self.on[group].iter().all(|on| *on);
        let all_w = Link::width(
            &kit,
            window,
            if all_on { "All off" } else { "All on" },
            Type::SMALL,
            0.0,
        );
        let what_w = Link::width(&kit, window, "What they do", Type::SMALL, 0.0);
        let head = div()
            .relative()
            .size_full()
            .child(
                div().absolute().left(z(PAD)).top(z(6.0)).child(
                    Tabs::thin("groups")
                        .tabs(
                            GROUPS
                                .iter()
                                .map(|g| Tab::new(g.title).dot(if g.fresh { Dot::Gold } else { Dot::None })),
                        )
                        .open(Some(group))
                        .rule(-PAD, WIDTH)
                        .on_pick(cx.listener(|this, i: &usize, _, cx| {
                            this.open_group(*i);
                            cx.notify();
                        })),
                ),
            )
            .child(
                div().absolute().left(z(476.0 - what_w)).top(z(14.0)).child(
                    Link::new("what", "What they do")
                        .lit(self.told)
                        .quiet_line()
                        .hint(if self.told {
                            "Hides the explanations."
                        } else {
                            "Explains every mod under its name."
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.told = !this.told;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div().absolute().left(z(532.0 - all_w)).top(z(14.0)).child(
                    Link::new("all", if all_on { "All off" } else { "All on" })
                        .hint("Switches this whole group.")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.switch_all();
                            cx.notify();
                        })),
                ),
            );

        let switch = |i: usize, cx: &mut Context<Self>| {
            let m = &g.mods[i];
            let mut row = SwitchRow::new(("mod", group * 32 + i), m.name)
                .on(self.on[group][i])
                .hint(m.about)
                .fade(fade)
                .on_flip(cx.listener(move |this, on: &bool, _, cx| {
                    this.on[group][i] = *on;
                    cx.notify();
                }));
            if !m.gain.is_empty() {
                row = row.gain(m.gain);
            }
            if !m.note.is_empty() {
                row = row.note(Note::plain(m.note));
            }
            if m.new {
                row = row.note(Note::strong("New"));
            }
            row
        };
        let mut rows = Column::new();
        for (n, line) in lines.iter().enumerate() {
            let p = unroll.p(n) as f32;
            match *line {
                Line::Choice(i) => {
                    let c = &g.choices[i];
                    let plates = Plates::new(("choice", i))
                        .choices(c.options.iter().copied())
                        .picked(self.picked[i])
                        .recommended(Some(c.recommended))
                        .in_game(Some(c.in_game))
                        .fade(fade)
                        .on_pick(cx.listener(move |this, n: &usize, _, cx| {
                            this.picked[i] = *n;
                            cx.notify();
                        }));
                    rows = rows.row(
                        ChoiceRow::HEIGHT + rooms[n] as f32 * p,
                        ChoiceRow::new(("choice-row", i), c.name, plates)
                            .hint(c.about)
                            .explanation(said_choice[i].clone(), p)
                            .fade(fade),
                    );
                }
                Line::Full(i) => {
                    let h = SwitchRow::FULL_HEIGHT + rooms[n] as f32 * p;
                    rows = rows.row(h, switch(i, cx).explanation(said[i].clone(), p));
                }
                Line::Pair(a, b) => {
                    let h = SwitchRow::HALF_HEIGHT + rooms[n] as f32 * p;
                    let mut pair = div().relative().size_full();
                    for (place, i) in [Some(a), b].into_iter().flatten().enumerate() {
                        let left = place as f32 * (SwitchRow::HALF_WIDTH + SwitchRow::HALF_GAP);
                        pair = pair.child(
                            div()
                                .absolute()
                                .left(z(left))
                                .top(z(0.0))
                                .child(switch(i, cx).half().height(h).explanation(said[i].clone(), p)),
                        );
                    }
                    rows = rows.row(h, pair);
                }
            }
        }

        let mut foot_line = FootLine::new(foot).fade(fade);
        if !g.choices.is_empty() {
            foot_line = foot_line.key(Mark::Bar, "Recommended");
            if g.choices
                .iter()
                .zip(&self.picked)
                .any(|(c, picked)| c.in_game != *picked)
            {
                foot_line = foot_line.key(Mark::Box, "In your game now");
            }
        }
        let panel = div()
            .id("panel")
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .bg(col(PANEL))
            .overflow_hidden()
            .on_hover({
                let kit = kit.clone();
                move |on: &bool, window, _| {
                    if !*on {
                        kit.clear_hint();
                        window.refresh();
                    }
                }
            })
            .child(
                Column::new()
                    .row(52.0, head)
                    .row(
                        rows.height(),
                        div()
                            .absolute()
                            .left(z(PAD + slide))
                            .top(z(0.0))
                            .w(z(ROW))
                            .child(rows),
                    )
                    .row(foot, div().absolute().left(z(PAD)).top(z(0.0)).child(foot_line)),
            );

        let mut all = root(window, cx)
            .size_full()
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(col(BASE))
            .child(self.top(window, cx))
            .child(panel);
        if self.extras {
            all = all.child(self.extras(picture_id, cx));
        }
        all
    }
}

/// A window that `--play` can press.
trait Plays: Render + Sized {
    fn play(&mut self, step: &Step);
}

fn run_script<T: Plays>(steps: Vec<Step>, cx: &mut Context<T>) {
    cx.spawn(async move |this, cx| {
        let executor = cx.background_executor().clone();
        let pause = |ms: u64| executor.timer(Duration::from_millis(ms));
        pause(300).await;
        for step in steps {
            match step {
                Step::Wait(ms) => pause(ms).await,
                Step::Quit => {
                    cx.update(|cx| cx.quit());
                    return;
                }
                step => {
                    let done = this.update(cx, |this, cx| {
                        if let Step::Advance(ms) = step {
                            Kit::of(cx).advance(ms);
                        }
                        this.play(&step);
                        cx.notify();
                    });
                    if done.is_err() {
                        return;
                    }
                    // the kit sees a change when the window is drawn: let that happen before
                    // a stopped clock is moved on
                    if !matches!(step, Step::Advance(_)) {
                        pause(150).await;
                    }
                }
            }
        }
    })
    .detach();
}

fn application() -> gpui::Application {
    #[cfg(target_os = "linux")]
    return gpui_platform::application();
    #[cfg(windows)]
    return gpui::Application::with_platform(std::rc::Rc::new(
        gpui_platform_windows::WindowsPlatform::new(false).expect("the Windows platform"),
    ));
}

fn main() {
    let options = options();
    application().run(move |cx: &mut App| {
        Kit::install(
            cx,
            KitOptions {
                zoom: options.zoom,
                stopped_clock: options.stopped_clock,
            },
        )
        .expect("the kit's fonts");
        let mut bounds = Bounds::centered(None, size(px(WIDTH * options.zoom), px(456.0 * options.zoom)), cx);
        if let Some((x, y)) = options.at {
            bounds.origin = point(px(x as f32), px(y as f32));
        }
        let options = options.clone();
        let window = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Deadlock Pack kit".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            is_resizable: false,
            ..Default::default()
        };
        if options.pictures {
            cx.open_window(window, move |_, cx| {
                cx.new(|cx| {
                    run_script(options.play.clone(), cx);
                    pictures::Pictures::new()
                })
            })
            .detach();
        } else if options.buttons {
            cx.open_window(window, |_, cx| cx.new(|_| buttons::Buttons))
                .detach();
        } else if options.fields {
            cx.open_window(window, |_, cx| cx.new(|_| fields::Fields::new()))
                .detach();
        } else {
            cx.open_window(window, move |_, cx| {
                cx.new(|cx| {
                    if !options.play.is_empty() {
                        run_script(options.play.clone(), cx);
                    }
                    Gallery::new(&options)
                })
            })
            .detach();
        }
        cx.activate(true);
    });
}
