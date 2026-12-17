// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry and input shared by managed pages. Scrolling changes the visible
//! rows of a page, never the owner's navigation depth or physical transform.
use crate::{Scene, Widget, controls};
use unicode_linebreak::linebreaks;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub const PREV: &str = "page-prev";
pub const NEXT: &str = "page-next";
pub const SEEK: &str = "scroll-position";

#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub body: [f32; 4],
    pub footer: [f32; 4],
}

impl Page {
    pub fn new([w, h]: [f32; 2]) -> Self {
        Self {
            body: [24., 88., w - 48., h - 184.],
            footer: [24., h - 80., w - 48., 64.],
        }
    }

    /// The right end of the header remains available for app-specific actions.
    pub fn header(
        &self,
        s: &mut Scene,
        parent: &str,
        back: (&str, &str),
        title: (&str, &str),
        reserve: f32,
    ) {
        controls::back(s, parent, back.0, back.1, [24., 12.]);
        s.push(
            Widget::text(
                title.0,
                [104., 14., self.body[2] - 80. - reserve, 60.],
                title.1,
                "taskbar.heading",
            )
            .parent(parent),
        );
    }
}

/// The stable button IDs also let HyperSpace route stick/wheel events to the
/// nearest owning panel without interpreting application-specific actions.
pub fn pager(
    s: &mut Scene,
    parent: &str,
    rect: [f32; 4],
    index: usize,
    more: bool,
    active: bool,
    actions: [&str; 2],
) {
    let [x, y, w, h] = rect;
    for (id, pos, icon, action, enabled) in [
        (PREV, x, "go-previous-symbolic", actions[0], index > 0),
        (NEXT, x + w - h, "go-next-symbolic", actions[1], more),
    ] {
        controls::icon_button(
            s,
            parent,
            id,
            [pos, y, h, h],
            icon,
            action,
            active && enabled,
        );
    }
    s.push(
        Widget::text(
            "page-number",
            [x + h, y, w - 2. * h, h],
            &format!("第 {} 页", index + 1),
            "label.center",
        )
        .parent(parent),
    );
}

/// Break at Unicode line opportunities, splitting a long URL only between
/// grapheme clusters. Terminal columns approximate the 2:1 CJK/Latin budget.
pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let columns = columns.max(1);
    for paragraph in text.split('\n') {
        let paragraph = paragraph.strip_suffix('\r').unwrap_or(paragraph);
        let mut line = String::new();
        let mut used = 0;
        let mut start = 0;
        for (end, _) in linebreaks(paragraph) {
            let word = &paragraph[start..end];
            start = end;
            let width = UnicodeWidthStr::width(word);
            if used > 0 && used + width > columns {
                rows.push(std::mem::take(&mut line));
                used = 0;
            }
            if width <= columns {
                line.push_str(word);
                used += width;
            } else {
                for glyph in word.graphemes(true) {
                    let n = UnicodeWidthStr::width(glyph);
                    if used > 0 && used + n > columns {
                        rows.push(std::mem::take(&mut line));
                        used = 0;
                    }
                    line.push_str(glyph);
                    used += n;
                }
            }
        }
        rows.push(line);
    }
    rows
}

pub fn ellipsis(text: &str, columns: usize) -> String {
    let line = text.lines().next().unwrap_or("");
    if line.len() == text.len() && UnicodeWidthStr::width(line) <= columns {
        return line.to_owned();
    }
    let mut used = 0;
    let mut out = String::new();
    for glyph in line.graphemes(true) {
        used += UnicodeWidthStr::width(glyph);
        if used + 2 > columns {
            break;
        }
        out.push_str(glyph);
    }
    out.push('…');
    out
}

#[derive(Clone, Debug, Default)]
pub struct Reader {
    rows: Vec<String>,
    first: usize,
    visible: usize,
}

impl Reader {
    pub fn new(text: &str, columns: usize, visible: usize) -> Self {
        Self {
            rows: wrap(text, columns),
            first: 0,
            visible: visible.max(1),
        }
    }

    fn limit(&self) -> usize {
        self.rows.len().saturating_sub(self.visible)
    }

    pub fn scroll(&mut self, action: &str, value: Option<f32>) -> bool {
        let old = self.first;
        self.first = match action {
            PREV => old.saturating_sub(1),
            NEXT => old.saturating_add(1),
            SEEK => match value.filter(|v| v.is_finite()) {
                Some(v) => v.round() as usize,
                None => return false,
            },
            _ => return false,
        }
        .min(self.limit());
        old != self.first
    }

    pub fn draw(&self, s: &mut Scene, parent: &str, page: Page, card: &str, prefix: &str) {
        let [_, _, w, h] = page.body;
        s.push(Widget::card(card, page.body, "tile.surface").parent(parent));
        let step = (h - 20.) / self.visible.max(1) as f32;
        for (i, row) in self
            .rows
            .iter()
            .skip(self.first)
            .take(self.visible)
            .enumerate()
        {
            s.push(
                Widget::text(
                    &format!("{prefix}-{i}"),
                    [18., 10. + i as f32 * step, w - 36., step],
                    row,
                    "text.primary",
                )
                .parent(card),
            );
        }
        let last = self.limit();
        if last == 0 {
            return;
        }
        let [x, y, w, h] = page.footer;
        controls::icon_button(
            s,
            parent,
            PREV,
            [x, y, h, h],
            "go-previous-symbolic",
            PREV,
            self.first > 0,
        );
        controls::icon_button(
            s,
            parent,
            NEXT,
            [x + w - h, y, h, h],
            "go-next-symbolic",
            NEXT,
            self.first < last,
        );
        s.push(
            Widget::slider(
                SEEK,
                [x + h + 12., y, w - 2. * h - 170., h],
                self.first as f32,
                0.,
                last as f32,
                SEEK,
                "slider.capsule",
            )
            .parent(parent),
        );
        s.push(
            Widget::text(
                "scroll-range",
                [x + w - h - 150., y, 148., h],
                &format!(
                    "{}–{} / {}",
                    self.first + 1,
                    self.first + self.visible,
                    self.rows.len()
                ),
                "label.center",
            )
            .parent(parent),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_mixed_content_without_losing_graphemes_or_paragraphs() {
        assert_eq!(
            wrap("你好\r\n\nopenKylin", 5),
            ["你好", "", "openK", "ylin"]
        );
        assert_eq!(wrap("ab\u{301}c", 2), ["ab\u{301}", "c"]);
        assert_eq!(wrap("one two", 5), ["one ", "two"]);
        assert_eq!(ellipsis("空间文件", 6), "空间…");
    }
    #[test]
    fn reader_renders_only_visible_rows_and_reaches_the_last_character() {
        let mut reader = Reader::new(&("第一行\n".repeat(400) + "终"), 40, 5);
        assert!(!reader.scroll(PREV, None));
        assert!(reader.scroll(NEXT, None));
        assert!(!reader.scroll(SEEK, Some(f32::NAN)));
        assert!(reader.scroll(SEEK, Some(1000.)));
        assert!(!reader.scroll(NEXT, None));
        let mut scene = Scene::new([640., 360.], [0.79, 0.44], [0., 1.5, -1.65], "world_locked");
        reader.draw(&mut scene, "panel", Page::new([640., 360.]), "body", "row");
        let rows: Vec<_> = scene
            .widgets
            .iter()
            .filter(|w| w.id.starts_with("row-"))
            .collect();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[4].text, "终");
        assert!(reader.scroll(PREV, None));
    }
}
