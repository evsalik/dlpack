//! Pressing and pulling at every place of the bar.

use std::cell::RefCell;
use std::rc::Rc;

use dlpack_kit::KitOptions;
use dlpack_kit::gpui::{
    self, Context, Modifiers, MouseButton, Pixels, Point, Render, TestAppContext, VisualTestContext, point,
};
use dlpack_model::flow::{Piece, TitleView};

use super::*;

struct Bar {
    title: Title,
    main: MainView,
    said: Rc<RefCell<Vec<Action>>>,
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let said = self.said.clone();
        let send: Send = Rc::new(move |action, _, _| said.borrow_mut().push(action));
        let bar = bar(&self.title, &self.main, &send, |_, _| (), window, cx);
        dlpack_kit::root(window, cx).size_full().child(bar)
    }
}

struct Hand {
    cx: VisualTestContext,
    said: Rc<RefCell<Vec<Action>>>,
}

impl Hand {
    fn new(line: Vec<Piece>, cx: &mut TestAppContext) -> Hand {
        cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
        let title = TitleView {
            version: "2.1.1 \u{b7} Practice".into(),
            line,
            ..TitleView::default()
        };
        let main = MainView {
            state: State::Ready,
            title,
            ..MainView::default()
        };
        let said = Rc::new(RefCell::new(Vec::new()));
        let bar = Bar {
            title: Title::default(),
            main,
            said: said.clone(),
        };
        let (_, cx) = cx.add_window_view(|_, _| bar);
        let mut hand = Hand { cx, said };
        hand.rest();
        hand
    }

    fn rest(&mut self) {
        for _ in 0..2 {
            self.cx.update(|window, _| window.refresh());
            self.cx.run_until_parked_with_frame();
        }
    }

    fn moved(&self) -> usize {
        self.cx.platform_window().window_move_count()
    }

    fn down(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        self.rest();
    }

    fn pulled(&mut self, to: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        self.rest();
    }

    fn up(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.rest();
    }
}

fn at(x: usize, y: f32) -> Point<Pixels> {
    point(px(x as f32), px(y))
}

fn latest() -> Vec<Piece> {
    vec![Piece::text("You have the latest pack, 6.10.1")]
}

fn ready() -> Vec<Piece> {
    vec![
        Piece::text("Pack 6.10.1 is "),
        Piece::link(Linked::Again, "ready"),
    ]
}

/// Everywhere but on the three buttons the window comes along, once for each press, and nothing is clicked.
fn everywhere(line: Vec<Piece>, cx: &mut TestAppContext) {
    let mut hand = Hand::new(line, cx);
    for y in [1.0, 15.0, 34.0] {
        for x in (1..CHECK as usize).step_by(9) {
            let before = hand.moved();
            hand.down(at(x, y));
            hand.pulled(at(x + 6, y + 6.0));
            hand.pulled(at(x + 40, y + 60.0));
            assert_eq!(hand.moved() - before, 1, "pulled at {x}, {y}");
            // as on Linux without a window manager: the button's way up is told after all
            if x % 2 == 0 {
                hand.up(at(x, y));
            }
        }
    }
    assert_eq!(*hand.said.borrow(), []);
}

#[gpui::test]
fn the_window_comes_along_everywhere(cx: &mut TestAppContext) {
    everywhere(Vec::new(), cx);
}

#[gpui::test]
fn the_window_comes_along_by_what_is_said_about_updates(cx: &mut TestAppContext) {
    everywhere(latest(), cx);
}

#[gpui::test]
fn the_window_comes_along_by_a_link(cx: &mut TestAppContext) {
    everywhere(ready(), cx);
}

#[gpui::test]
fn a_press_on_the_name_or_a_link_is_still_a_click(cx: &mut TestAppContext) {
    let mut hand = Hand::new(ready(), cx);
    for (x, act) in [(60, Linked::About), (415, Linked::Again)] {
        let before = hand.moved();
        hand.down(at(x, 15.0));
        // a hand is never quite still
        hand.pulled(at(x + 2, 16.0));
        hand.up(at(x + 2, 16.0));
        assert_eq!(hand.moved(), before);
        assert_eq!(hand.said.borrow_mut().pop(), Some(Action::Flow(Act::Link(act))));
    }
    // and after the window was pulled by the name, where nobody tells of the button's way up
    hand.down(at(60, 15.0));
    hand.pulled(at(80, 15.0));
    let key = about_key();
    assert!(!hand.cx.update(|_, cx| Kit::of(cx).pressed(key)));
    hand.down(at(60, 15.0));
    hand.up(at(60, 15.0));
    assert_eq!(*hand.said.borrow(), [Action::Flow(Act::Link(Linked::About))]);
}

/// A link is pressed a little around its words, and what it would take of the arrow beside it stays the arrow's.
#[gpui::test]
fn a_link_takes_nothing_from_the_button_beside_it(cx: &mut TestAppContext) {
    let mut hand = Hand::new(ready(), cx);
    for x in (CHECK as usize..MINIMISE as usize).step_by(3) {
        for y in [1.0, 15.0, 34.0] {
            hand.down(at(x, y));
            hand.up(at(x, y));
            assert_eq!(
                hand.said.borrow_mut().pop(),
                Some(Action::Flow(Act::Check)),
                "{x} {y}"
            );
        }
    }
}

#[gpui::test]
fn a_button_of_the_bar_never_moves_the_window(cx: &mut TestAppContext) {
    let mut hand = Hand::new(latest(), cx);
    for left in [CHECK, MINIMISE, CLOSE] {
        hand.down(at(left as usize + 20, 15.0));
        hand.pulled(at(left as usize - 40, 60.0));
        hand.up(at(left as usize - 40, 60.0));
    }
    // nor does a pull that began under the bar, or without the button
    hand.down(at(200, HEIGHT + 5.0));
    hand.pulled(at(200, 10.0));
    hand.up(at(200, 10.0));
    hand.cx
        .simulate_mouse_move(at(60, 15.0), None, Modifiers::default());
    hand.cx
        .simulate_mouse_move(at(90, 15.0), None, Modifiers::default());
    assert_eq!(hand.moved(), 0);
    assert_eq!(*hand.said.borrow(), []);
}
