use crate::{
    tree,
    types::{AppState, Pane},
};
use ratatui::{
    layout::Rect,
    style::{Color, Style},
};
use std::mem;

// The layout owns the visible terminal. Only the other terminals live here.
#[derive(Default)]
pub struct Tabs {
    other: Vec<Pane>,
    index: usize,
    next_number: usize,
}
impl Tabs {
    pub fn visible(&self) -> bool {
        !self.other.is_empty()
    }
    fn activate(mut self, p: &mut Pane, index: usize) {
        if self.index != index {
            // The list excludes the active tab. Each index must account for
            // the missing tab in the list it refers to.
            let target = index - usize::from(index > self.index);
            let previous = self.index - usize::from(self.index > index);
            let next = self.other.remove(target);
            self.other.insert(previous, mem::replace(p, next));
            self.index = index;
        }
        p.tabs = self;
    }
}
impl Drop for Tabs {
    fn drop(&mut self) {
        for p in self.other.drain(..) {
            tree::pane_kill::kill_in_background(p);
        }
    }
}
fn finished(p: &mut Pane) -> bool {
    matches!(p.child.try_wait(), Ok(Some(_)))
}
pub fn exited(p: &mut Pane) -> bool {
    p.tabs.other.iter_mut().any(finished)
}
pub fn reap(p: &mut Pane) {
    if !p.tabs.visible() {
        return;
    }
    let mut tabs = mem::take(&mut p.tabs);
    for i in (0..tabs.other.len()).rev() {
        if finished(&mut tabs.other[i]) {
            tabs.other.remove(i);
            if i < tabs.index {
                tabs.index -= 1;
            }
        }
    }
    if tabs.visible() && finished(p) {
        tabs.index = tabs.index.min(tabs.other.len() - 1);
        *p = tabs.other.remove(tabs.index);
    }
    p.tabs = tabs;
}

pub fn run(app: &mut AppState, action: &str) {
    let Some(win) = app.windows.get(app.active_idx) else {
        return;
    };
    let Some(current) = tree::active_pane(&win.root, &win.active_path) else {
        return;
    };
    let mut id = current.id;
    let mut new = None;
    let mut select = None;
    match action {
        "tab-new" => {
            let cwd = crate::format::expand_format("#{pane_current_path}", app);
            let dir = if std::path::Path::new(&cwd).is_dir() {
                Some(cwd.as_str())
            } else {
                crate::pane::editor_dir(win)
            };
            let dir = dir.map(str::to_owned);
            match crate::pane::spawn_tab(app, current.last_rows, current.last_cols, dir.as_deref())
            {
                Ok(p) => new = Some(p),
                Err(e) => {
                    app.status_message = Some((e.to_string(), std::time::Instant::now(), None));
                    return;
                }
            }
        }
        "tab-close" if !current.tabs.visible() => {
            let _ = crate::pane::kill_active_pane(app);
            return;
        }
        "tab-left" | "tab-right" => {
            // The active terminal stays in the layout. Move its insertion point.
            let win = &mut app.windows[app.active_idx];
            if let Some(p) = tree::active_pane_mut(&mut win.root, &win.active_path) {
                let tabs = &mut p.tabs;
                tabs.index = if action == "tab-left" {
                    tabs.index.saturating_sub(1)
                } else {
                    (tabs.index + 1).min(tabs.other.len())
                };
            }
            return;
        }
        "tab-next" | "tab-prev" if !current.tabs.visible() => return,
        "tab-next" | "tab-prev" | "tab-close" => {}
        _ => {
            let Some((target, index)) = action
                .strip_prefix("tab-select-")
                .and_then(|s| s.split_once('-'))
            else {
                return;
            };
            let (Ok(target), Ok(index)) = (target.parse::<usize>(), index.parse::<usize>()) else {
                return;
            };
            if tree::find_window_pos_of_pane_id(app, target) != Some(app.active_idx) {
                return;
            }
            id = target;
            select = Some(index);
        }
    }
    let prev = crate::copy_mode::active_pane_id(app);
    crate::copy_mode::park_mode_on_active_pane(app);
    if select.is_some() {
        tree::focus_pane_by_id(app, id);
    }
    let win = &mut app.windows[app.active_idx];
    let Some(p) = tree::active_pane_mut(&mut win.root, &win.active_path) else {
        return;
    };
    let mut tabs = mem::take(&mut p.tabs);
    let count = tabs.other.len() + 1;
    if let Some(mut next) = new {
        if !tabs.visible() {
            p.tab_number = 1;
            tabs.next_number = 2;
        }
        next.tab_number = tabs.next_number;
        tabs.next_number += 1;
        tabs.other.insert(tabs.index, mem::replace(p, next));
        tabs.index += 1;
        p.tabs = tabs;
    } else if action == "tab-close" && count > 1 {
        tabs.index = tabs.index.min(count - 2);
        let old = mem::replace(p, tabs.other.remove(tabs.index));
        tree::pane_kill::kill_in_background(old);
        p.tabs = tabs;
    } else {
        let index = select.unwrap_or_else(|| {
            (tabs.index + if action == "tab-next" { 1 } else { count - 1 }) % count
        });
        tabs.activate(p, index.min(count - 1));
    }
    let next = p.id;
    for entry in &mut win.pane_mru {
        if *entry == id {
            *entry = next;
        }
    }
    crate::copy_mode::retarget_mode_to_active_pane(app, prev);
    tree::resize_all_panes(app);
}

pub fn labels(p: &Pane) -> Option<(usize, Vec<String>)> {
    if !p.tabs.visible() {
        return None;
    }
    fn name(p: &Pane) -> String {
        format!("tab {}", p.tab_number)
    }
    let mut names: Vec<_> = p.tabs.other.iter().map(name).collect();
    names.insert(p.tabs.index, name(p));
    Some((p.tabs.index, names))
}
pub fn write_json(p: &Pane, out: &mut String) {
    if let Some(data) = labels(p) {
        out.push_str(",\"tabs\":");
        out.push_str(&serde_json::to_string(&data).unwrap());
    }
}

struct Bar {
    outer: Rect,
    row: Rect,
    id: usize,
    ends: Vec<(u16, usize)>,
}
thread_local! {static BARS:std::cell::RefCell<Vec<Bar>>=const{std::cell::RefCell::new(Vec::new())};}
pub fn clear() {
    BARS.with(|b| b.borrow_mut().clear());
}
pub fn content(outer: Rect, mut inner: Rect) -> Rect {
    if inner.height > 1 && BARS.with(|b| b.borrow().iter().any(|bar| bar.outer == outer)) {
        inner.y += 1;
        inner.height -= 1;
    }
    inner
}
pub fn hit(x: u16, y: u16) -> Option<(usize, usize)> {
    BARS.with(|b| {
        let bars = b.borrow();
        let bar = bars
            .iter()
            .find(|bar| bar.row.y == y && x >= bar.row.x && x < bar.row.right())?;
        Some((
            bar.id,
            bar.ends
                .iter()
                .find(|(end, _)| x < *end)
                .map_or(usize::MAX, |(_, i)| *i),
        ))
    })
}
pub fn draw(
    f: &mut ratatui::Frame,
    outer: Rect,
    mut row: Rect,
    id: usize,
    index: usize,
    names: &[String],
) {
    if row.height < 2 || row.width == 0 || index >= names.len() {
        return;
    }
    row.height = 1;
    let idle = Style::default()
        .fg(Color::Rgb(184, 184, 184))
        .bg(Color::Rgb(24, 24, 24));
    let selected = Style::default().fg(Color::White).bg(Color::Rgb(53, 70, 92));
    let buf = f.buffer_mut();
    buf.set_string(row.x, row.y, " ".repeat(row.width as usize), idle);
    let count = names.len().min((row.width as usize / 8).max(1));
    let first = (index + 1).saturating_sub(count);
    let mut x = row.x;
    let mut ends = Vec::new();
    for (i, name) in names.iter().enumerate().skip(first).take(count) {
        let limit = (row.right() - x) as usize / (first + count - i);
        let text = format!(" {name} ");
        x = buf
            .set_stringn(
                x,
                row.y,
                text,
                limit,
                if i == index { selected } else { idle },
            )
            .0;
        ends.push((x, i));
    }
    BARS.with(|b| {
        b.borrow_mut().push(Bar {
            outer,
            row,
            id,
            ends,
        })
    });
}
