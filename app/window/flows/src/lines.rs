//! Setting words and links into lines, as the page's text did it. Measuring is the caller's, so that all of this
//! can be tested without a window.

/// A word, or a link, which is never broken.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    /// What it belongs to: words of one part that stand on one line are drawn as one text.
    pub part: usize,
    pub text: String,
    /// A space stands before it.
    pub space: bool,
    /// Room before it besides the space, in px. Never at the beginning of a line.
    pub lead: f32,
    /// It stays on the line of the word before it.
    pub glued: bool,
    /// It takes at least this much room.
    pub room: f32,
    /// What a link takes besides: its plate, sign or arrow.
    pub extra: f32,
}

impl Word {
    pub fn new(part: usize, text: impl Into<String>) -> Self {
        Self {
            part,
            text: text.into(),
            space: false,
            lead: 0.0,
            glued: false,
            room: 0.0,
            extra: 0.0,
        }
    }
}

/// Words of one part on one line, and where they stand.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub part: usize,
    pub text: String,
    pub x: f32,
    pub w: f32,
}

/// Puts one more word at the end of a line.
fn put(line: &mut Vec<Run>, word: &Word, measure: &impl Fn(usize, &str) -> f32) {
    let end = line.last().map_or(0.0, |r| r.x + r.w);
    if let Some(run) = line.last_mut()
        && run.part == word.part
        && word.lead == 0.0
    {
        if word.space {
            run.text.push(' ');
        }
        run.text.push_str(&word.text);
        run.w = measure(run.part, &run.text);
        return;
    }
    let before = if line.is_empty() {
        0.0
    } else {
        word.lead + if word.space { measure(word.part, " ") } else { 0.0 }
    };
    line.push(Run {
        part: word.part,
        text: word.text.clone(),
        x: end + before,
        w: measure(word.part, &word.text).max(word.room) + word.extra,
    });
}

/// Sets the words into lines no wider than `width`. What is wider than a line stands on one of its own.
/// `measure` gives the width of a text of a part.
pub fn set(words: &[Word], width: f32, measure: impl Fn(usize, &str) -> f32) -> Vec<Vec<Run>> {
    let mut lines: Vec<Vec<Run>> = vec![Vec::new()];
    let mut i = 0;
    while i < words.len() {
        let mut end = i + 1;
        while end < words.len() && words[end].glued {
            end += 1;
        }
        let together = &words[i..end];
        let last = lines.last_mut().expect("there is always a line");
        let mut tried = last.clone();
        together.iter().for_each(|w| put(&mut tried, w, &measure));
        let fits = tried.last().is_none_or(|r| r.x + r.w <= width + 0.01);
        // a word that stands right behind another one, without a space, belongs to it
        if last.is_empty() || fits || !(words[i].space || words[i].lead > 0.0) {
            *last = tried;
        } else {
            let mut line = Vec::new();
            together.iter().for_each(|w| put(&mut line, w, &measure));
            lines.push(line);
        }
        i = end;
    }
    lines
}

/// How far each line stands below where lines of one height would put it, where plates are in some of them
/// (`plate` says whether a part is one): `one` px more between two lines when one of them holds a plate, `two`
/// when both do.
pub fn opened(lines: &[Vec<Run>], plate: impl Fn(usize) -> bool, one: f32, two: f32) -> Vec<f32> {
    let has: Vec<bool> = lines.iter().map(|l| l.iter().any(|r| plate(r.part))).collect();
    let mut down = vec![0.0; lines.len()];
    for n in 1..lines.len() {
        down[n] = down[n - 1]
            + match (has[n - 1], has[n]) {
                (true, true) => two,
                (true, false) | (false, true) => one,
                (false, false) => 0.0,
            };
    }
    down
}

/// Breaks plain text into as many words on a line as fit.
fn greedy(text: &str, width: f32, measure: &impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("there is always a line");
        let tried = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || measure(&tried) <= width {
            *line = tried;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

/// Breaks a heading into lines of about the same length (`text-wrap: balance`): no more lines than it needs, and
/// each as narrow as that allows.
pub fn balance(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let needs = greedy(text, width, &measure).len();
    if needs < 2 {
        return greedy(text, width, &measure);
    }
    let (mut low, mut high) = (0, width.floor() as u32);
    while low < high {
        let mid = low.midpoint(high);
        if greedy(text, mid as f32, &measure).len() > needs {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    greedy(text, if high == 0 { width } else { high as f32 }, &measure)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter is 6 px wide.
    fn six(t: &str) -> f32 {
        t.chars().count() as f32 * 6.0
    }

    fn words(part: usize, text: &str) -> Vec<Word> {
        let word = |(i, t)| Word {
            space: i > 0,
            ..Word::new(part, t)
        };
        text.split(' ').enumerate().map(word).collect()
    }

    fn texts(lines: &[Vec<Run>]) -> Vec<Vec<&str>> {
        lines
            .iter()
            .map(|l| l.iter().map(|r| r.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn words_of_one_part_are_one_run() {
        let lines = set(&words(0, "one two three four"), 60.0, |_, t| six(t));
        assert_eq!(texts(&lines), [["one two"], ["three four"]]);
        assert_eq!((lines[1][0].x, lines[1][0].w), (0.0, 60.0));
    }

    #[test]
    fn a_link_goes_to_the_next_line_as_a_whole() {
        let mut l = words(0, "try again.");
        l.push(Word {
            space: true,
            ..Word::new(1, "Open log")
        });
        l.push(Word {
            lead: 18.0,
            glued: true,
            room: 90.0,
            ..Word::new(2, "Copy details")
        });
        // both links together are 48 + 18 + 90 wide: they stay together
        let lines = set(&l, 200.0, |_, t| six(t));
        assert_eq!(
            texts(&lines),
            [vec!["try again."], vec!["Open log", "Copy details"]]
        );
        assert_eq!((lines[1][1].x, lines[1][1].w), (66.0, 90.0));
        // with room for all of it, a space stands before the first
        let lines = set(&l, 400.0, |_, t| six(t));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0][1].x, 66.0);
    }

    #[test]
    fn no_room_before_what_begins_a_line() {
        let l = [
            Word::new(0, "What's new"),
            Word {
                lead: 18.0,
                ..Word::new(1, "3 changes")
            },
        ];
        let lines = set(&l, 80.0, |_, t| six(t));
        assert_eq!(lines[1][0].x, 0.0);
        assert_eq!(set(&l, 200.0, |_, t| six(t))[0][1].x, 78.0);
    }

    #[test]
    fn lines_with_a_plate_stand_further_apart() {
        let line = |part| {
            vec![Run {
                part,
                text: String::new(),
                x: 0.0,
                w: 0.0,
            }]
        };
        let lines = [line(0), line(1), line(1), line(0), line(0)];
        assert_eq!(opened(&lines, |p| p == 1, 6.0, 8.0), [0.0, 6.0, 14.0, 20.0, 20.0]);
        assert!(opened(&[], |_| true, 6.0, 8.0).is_empty());
    }

    #[test]
    fn a_link_takes_its_plate_beside_its_words() {
        let l = [Word {
            room: 90.0,
            extra: 38.0,
            ..Word::new(0, "Copy details")
        }];
        assert_eq!(set(&l, 400.0, |_, t| six(t))[0][0].w, 128.0);
    }

    #[test]
    fn nothing_is_one_empty_line() {
        assert_eq!(set(&[], 100.0, |_, t| six(t)), [Vec::<Run>::new()]);
    }

    #[test]
    fn a_full_stop_stays_with_its_link() {
        let l = [
            Word::new(0, "aaaaaaaa"),
            Word {
                space: true,
                ..Word::new(1, "bbbbbbbb")
            },
            Word::new(0, "."),
        ];
        let lines = set(&l, 102.0, |_, t| six(t));
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn a_heading_is_balanced() {
        let text = "Not all files were put back where they belong";
        assert_eq!(
            greedy(text, 240.0, &six),
            ["Not all files were put back where they", "belong"]
        );
        assert_eq!(
            balance(text, 240.0, six),
            ["Not all files were put", "back where they belong"]
        );
        assert_eq!(balance("Undone", 240.0, six), ["Undone"]);
        assert_eq!(balance("", 240.0, six), [""]);
        assert_eq!(balance("unbreakable words", 30.0, six), ["unbreakable", "words"]);
    }
}
