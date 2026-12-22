use crate::tree;
use crate::types::{AppState, LayoutKind, Node as PaneNode, Window};
use ratatui::layout::Rect;

#[derive(Default)]
pub struct State {
    maximized: bool,
    height: Option<u16>,
    hidden: Option<usize>,
    // A pane above the terminal and the path of their shared split.
    dock: Option<(usize, Vec<usize>)>,
    sidebar: Option<Box<PaneNode>>,
    sidebar_id: Option<usize>,
    width: Option<u16>,
    last_focus: Option<usize>,
    group: Vec<usize>,
}

const STEP_X: i32 = 5;
const STEP_Y: i32 = 3;
// Minimum pane width and height in cells.
const MIN_WIDTH: i32 = 20;
const MIN_HEIGHT: i32 = 10;
struct Node {
    // Left, right, top, bottom. Right and bottom are outside of the node.
    edge: [i32; 4],
    parent: Option<usize>,
    children: Vec<usize>,
    // 0 for a horizontal split ({), 2 for a vertical split ([).
    axis: usize,
    minimum: [i32; 2],
}

struct Tree {
    nodes: Vec<Node>,
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Grow,
    Shrink,
    Reset,
    Maximize,
}

impl Tree {
    // Include the children and their dividers in each split's minimum.
    fn set_minimums(&mut self) {
        for i in (0..self.nodes.len()).rev() {
            let node = &self.nodes[i];
            if node.children.is_empty() {
                continue;
            }
            let axis = node.axis / 2;
            let across = 1 - axis;
            let mut minimum = [0; 2];
            minimum[axis] = node.children.len() as i32 - 1;
            for &child in &node.children {
                minimum[axis] += self.nodes[child].minimum[axis];
                minimum[across] = minimum[across].max(self.nodes[child].minimum[across]);
            }
            self.nodes[i].minimum = minimum;
        }
    }

    fn room(&self, node: usize, axis: usize) -> i32 {
        let n = &self.nodes[node];
        n.edge[axis + 1] - n.edge[axis] - n.minimum[axis / 2]
    }

    // Move an outside edge by one cell. The node must have room to shrink.
    fn move_edge(&mut self, node: usize, edge: usize, delta: i32) {
        self.nodes[node].edge[edge] += delta;
        let axis = edge & !1;
        let count = self.nodes[node].children.len();
        if count == 0 {
            return;
        }
        if self.nodes[node].axis != axis {
            for i in 0..count {
                let child = self.nodes[node].children[i];
                self.move_edge(child, edge, delta);
            }
            return;
        }
        let first = edge == axis;
        let child = self.nodes[node].children[if first { 0 } else { count - 1 }];
        if first == (delta > 0) && self.room(child, axis) == 0 {
            self.move_divider(node, if first { 0 } else { count - 2 }, delta, false);
        }
        self.move_edge(child, edge, delta);
    }

    // Find the next divider beyond the split in the direction of movement.
    fn move_outer_divider(&mut self, mut node: usize, axis: usize, delta: i32) -> bool {
        while let Some(parent) = self.nodes[node].parent {
            let split = &self.nodes[parent];
            if split.axis == axis {
                let index = split
                    .children
                    .iter()
                    .position(|&child| child == node)
                    .unwrap();
                if delta > 0 && index + 1 < split.children.len() {
                    return self.move_divider(parent, index, delta, true);
                }
                if delta < 0 && index > 0 {
                    return self.move_divider(parent, index - 1, delta, true);
                }
            }
            node = parent;
        }
        false
    }

    // If the next child is at its minimum, move its far divider first.
    fn move_divider(&mut self, group: usize, index: usize, delta: i32, outer: bool) -> bool {
        let axis = self.nodes[group].axis;
        let count = self.nodes[group].children.len();
        let left = self.nodes[group].children[index];
        let right = self.nodes[group].children[index + 1];
        let shrinking = if delta > 0 { right } else { left };
        if self.room(shrinking, axis) == 0 {
            let moved = if delta > 0 && index + 2 < count {
                self.move_divider(group, index + 1, delta, outer)
            } else if delta < 0 && index > 0 {
                self.move_divider(group, index - 1, delta, outer)
            } else {
                outer && self.move_outer_divider(group, axis, delta)
            };
            if !moved {
                return false;
            }
        }
        self.move_edge(left, axis + 1, delta);
        self.move_edge(right, axis, delta);
        true
    }

    // Copy geometry only. The window owns the panes and their PTYs.
    fn collect(&mut self, node: &PaneNode, area: Rect, parent: Option<usize>) -> usize {
        let i = self.nodes.len();
        self.nodes.push(Node {
            edge: [
                area.x.into(),
                area.right().into(),
                area.y.into(),
                area.bottom().into(),
            ],
            parent,
            children: vec![],
            axis: 0,
            minimum: [
                MIN_WIDTH.min(area.width.into()),
                MIN_HEIGHT.min(area.height.into()),
            ],
        });
        if let PaneNode::Split {
            kind,
            sizes,
            children,
        } = node
        {
            let horizontal = *kind == LayoutKind::Horizontal;
            self.nodes[i].axis = if horizontal { 0 } else { 2 };
            for (child, r) in children
                .iter()
                .zip(tree::split_with_gaps(horizontal, sizes, area))
            {
                let index = self.collect(child, r, Some(i));
                self.nodes[i].children.push(index);
            }
        }
        i
    }

    fn apply(&self, i: usize, node: &mut PaneNode, reset: bool) {
        if let PaneNode::Split {
            sizes, children, ..
        } = node
        {
            let n = &self.nodes[i];
            for ((child, size), &j) in children.iter_mut().zip(sizes).zip(&n.children) {
                let edge = self.nodes[j].edge;
                *size = if reset {
                    1
                } else {
                    (edge[n.axis + 1] - edge[n.axis]).max(1) as u16
                };
                self.apply(j, child, reset);
            }
        }
    }
}

fn resize(win: &mut Window, action: Action) {
    let mut tree = Tree { nodes: vec![] };
    let window = tree.collect(&win.root, tree::tiled_area(win.area), None);
    let mut active = window;
    for &index in &win.active_path {
        let Some(&child) = tree.nodes[active].children.get(index) else {
            return;
        };
        active = child;
    }
    tree.set_minimums();
    let step_x = ((tree.nodes[window].edge[1] - tree.nodes[window].edge[0]) * STEP_X / 100).max(1);
    let step_y = ((tree.nodes[window].edge[3] - tree.nodes[window].edge[2]) * STEP_Y / 100).max(1);

    // Each side of the active pane has one nearest divider. It can be in any
    // parent split.
    let mut seen = [false; 4];
    let mut child = active;
    while action != Action::Reset {
        let group = match tree.nodes[child].parent {
            Some(p) => p,
            None => break,
        };
        let axis = tree.nodes[group].axis;
        let i = tree.nodes[group]
            .children
            .iter()
            .position(|&c| c == child)
            .unwrap_or(usize::MAX);
        let step = if axis == 0 { step_x } else { step_y };
        for side in 0..2 {
            let divider = i as i64 + side as i64 - 1;
            if seen[axis + side]
                || divider < 0
                || divider as usize >= tree.nodes[group].children.len() - 1
            {
                continue;
            }
            seen[axis + side] = true;
            let grow = (side == 1) == (action != Action::Shrink);
            let delta = if grow { 1 } else { -1 };
            let limit = if action == Action::Maximize {
                tree.nodes[window].edge[axis + 1] - tree.nodes[window].edge[axis]
            } else {
                step
            };
            for _ in 0..limit {
                if action == Action::Shrink && tree.room(child, axis) == 0 {
                    break;
                }
                if !tree.move_divider(group, divider as usize, delta, action != Action::Shrink) {
                    break;
                }
            }
        }
        child = group;
    }

    tree.apply(window, &mut win.root, action == Action::Reset);
    tree::normalize_window_sizes(win);
}

// A full-height sidebar can move the terminal split below the window root.
fn bottom<'a>(win: &'a Window, group: &[usize]) -> Option<(&'a PaneNode, u16, Vec<usize>)> {
    let path = group.iter().find_map(|&id| tree::find_path_by_id(&win.root, id))
        .unwrap_or_default();
    let mut node = &win.root;
    let mut area = tree::tiled_area(win.area);
    for depth in 0..=path.len() {
        let PaneNode::Split { kind, children, sizes } = node else { return None };
        let rects = tree::split_with_gaps(*kind == LayoutKind::Horizontal, sizes, area);
        let index = path.get(depth).copied();
        if *kind == LayoutKind::Vertical && children.len() > 1
            && (path.is_empty() || index == Some(children.len() - 1))
        {
            return Some((children.last()?, rects.last()?.height, path[..depth].to_vec()));
        }
        node = children.get(index?)?;
        area = *rects.get(index?)?;
    }
    None
}

fn restore_height(win: &mut Window, group: &[usize], height: u16) {
    let Some((_, _, path)) = bottom(win, group) else { return };
    tree::normalize_window_sizes(win);
    if let Some(PaneNode::Split {
        kind: LayoutKind::Vertical,
        sizes,
        ..
    }) = tree::node_at_mut(&mut win.root, &path)
    {
        let Some((last, above)) = sizes.split_last_mut() else {
            return;
        };
        if above.is_empty() {
            return;
        }
        let total = above.iter().sum::<u16>() + *last;
        if total <= above.len() as u16 {
            return;
        }
        let wanted = height.clamp(1, total - above.len() as u16);
        if wanted < *last {
            *above.last_mut().unwrap() += *last - wanted;
            *last = wanted;
        } else {
            for size in above.iter_mut().rev() {
                let take = (wanted - *last).min(size.saturating_sub(1));
                *size -= take;
                *last += take;
            }
        }
    }
}

// Restore the running terminal group below its previous work area.
fn restore_window(app: &mut AppState, pos: usize, state: &mut State) {
    let wi = app.active_idx;
    let parked = &app.windows[pos];
    if pos == wi
        || !parked.floating.is_empty()
        || parked.zoom_saved.is_some()
        || parked.linked_from.is_some()
    {
        app.status_message = Some((
            "Close floating panes and unzoom the parked window first".into(),
            std::time::Instant::now(),
            None,
        ));
        return;
    }
    let parked = app.windows.remove(pos);
    app.on_window_removed(pos);
    if pos < wi {
        app.active_idx -= 1;
    }
    let win = &mut app.windows[app.active_idx];
    win.pane_mru.extend(parked.pane_mru);
    state.group = tree::collect_pane_ids(&parked.root);
    let parent = state.dock.take().and_then(|(id, path)| {
        // The left columns may have changed while the terminal was hidden.
        if state.sidebar_id.is_some() {
            return None;
        }
        tree::find_path_by_id(&win.root, id)
            .filter(|current| current.starts_with(&path))
            .map(|_| path)
    }).unwrap_or_default();
    restore_split(win, parent, LayoutKind::Vertical, parked.root, parked.active_path, state.height);
}

fn restore_split(
    win: &mut Window,
    mut path: Vec<usize>,
    kind: LayoutKind,
    node: PaneNode,
    active: Vec<usize>,
    size: Option<u16>,
) {
    let area = tree::node_rect(&win.root, tree::tiled_area(win.area), &path)
        .unwrap_or_else(|| tree::tiled_area(win.area));
    let target = tree::node_at_mut(&mut win.root, &path).expect("validated dock path");
    path.extend(tree::split_full_in_area(
        target,
        area,
        kind,
        node,
        size.map(|cells| (cells, false)),
        false,
    ));
    path.extend(active);
    win.active_path = path;
    if let Some(pid) = tree::get_active_pane_id(&win.root, &win.active_path) {
        tree::touch_mru(&mut win.pane_mru, pid);
    }
}

fn browser_pane(app: &AppState) -> Option<(u16, usize, u16, Vec<usize>)> {
    let wi = app.active_idx;
    let win = &app.windows[wi];
    let area = tree::tiled_area(win.area);
    tree::pane_paths(&win.root)
        .into_iter()
        .enumerate()
        .filter_map(|(pos, path)| {
            let command =
                crate::format::expand_format_for_pane("#{pane_current_command}", app, wi, pos);
            if !command.eq_ignore_ascii_case("broot") && !command.eq_ignore_ascii_case("broot.exe")
            {
                return None;
            }
            let rect = tree::node_rect(&win.root, area, &path)?;
            let id = tree::get_active_pane_id(&win.root, &path)?;
            Some((rect.right(), id, rect.width, path))
        })
        .max()
}

fn split_equal(app: &mut AppState) -> Result<(), String> {
    let browser = browser_pane(app).map(|(_, id, _, _)| id);
    let win = &mut app.windows[app.active_idx];
    let original = win.active_path.clone();
    if browser.is_some() && tree::get_active_pane_id(&win.root, &original) == browser {
        let Some(path) = tree::pane_paths(&win.root).into_iter().find(|p| *p != original) else {
            return Err("Select a working pane first".into());
        };
        win.active_path = path;
    }
    if let Err(err) = crate::pane::split_active(app, LayoutKind::Horizontal) {
        app.windows[app.active_idx].active_path = original;
        return Err(err.to_string());
    }
    let win = &mut app.windows[app.active_idx];
    let Some((_, parent)) = win.active_path.split_last() else { return Ok(()) };
    if let Some(PaneNode::Split { kind: LayoutKind::Horizontal, children, sizes }) =
        tree::node_at_mut(&mut win.root, parent)
    {
        for child in children.iter_mut() {
            if let PaneNode::Leaf(pane) = child {
                if Some(pane.id) != browser {
                    pane.pane_options.insert("@equal-width".into(), "on".into());
                } else {
                    pane.pane_options.remove("@equal-width");
                }
            }
        }
        tree::equalize_columns(children, sizes);
    }
    Ok(())
}

fn toggle_broot(app: &mut AppState, state: &mut State) -> Result<(), String> {
    let wi = app.active_idx;
    if let Some(node) = state.sidebar.take() {
        state.sidebar_id = tree::get_active_pane_id(&node, &[]);
        restore_split(
            &mut app.windows[wi],
            vec![],
            LayoutKind::Horizontal,
            *node,
            vec![],
            state.width,
        );
        return Ok(());
    }
    if let Some((_, pane, width, path)) = browser_pane(app) {
        let win = &app.windows[wi];
        if matches!(win.root, PaneNode::Leaf(_)) {
            return Ok(());
        }
        // Keep the running pane outside the window list.
        let win = &mut app.windows[wi];
        let focus = tree::get_active_pane_id(&win.root, &win.active_path);
        tree::normalize_window_sizes(win);
        let root = std::mem::replace(
            &mut win.root,
            PaneNode::Split {
                kind: LayoutKind::Horizontal,
                sizes: vec![],
                children: vec![],
            },
        );
        let (remaining, extracted) = tree::extract_node(root, &path);
        let Some(root) = remaining else {
            if let Some(node) = extracted {
                win.root = node;
                win.active_path.clear();
            }
            return Ok(());
        };
        win.root = root;
        let Some(node) = extracted else {
            return Err("Cannot detach broot".into());
        };
        state.sidebar = Some(Box::new(node));
        state.sidebar_id = None;
        tree::remove_from_mru(&mut win.pane_mru, pane);
        win.active_path = focus
            .and_then(|id| tree::find_path_by_id(&win.root, id))
            .unwrap_or_else(|| tree::first_leaf_path(&win.root));
        state.width = Some(width);
        return Ok(());
    }
    let command = crate::format::expand_format("#{@broot-command}", app);
    let cwd = crate::format::expand_format("#{pane_current_path}", app);
    let placement = crate::pane::SplitPlacement {
        full: true,
        size: Some((25, true)),
        ..Default::default()
    };
    crate::pane::split_active_placed(
        app,
        LayoutKind::Horizontal,
        Some(if command.is_empty() {
            "broot.exe"
        } else {
            &command
        }),
        None,
        (!cwd.is_empty()).then_some(cwd.as_str()),
        &[],
        placement,
    )
    .map_err(|e| e.to_string())?;
    let win = &app.windows[wi];
    state.sidebar_id = tree::get_active_pane_id(&win.root, &win.active_path);
    Ok(())
}

// Move the rightmost sidebar outside the row above the new terminal.
// Keep the column widths and the active pane when the tree changes.
fn extend_sidebar(win: &mut Window, state: &mut State) {
    let Some(sidebar_id) = state.sidebar_id else { return };
    let area = tree::tiled_area(win.area);
    let PaneNode::Split { kind: LayoutKind::Vertical, children: rows, .. } = &mut win.root
    else { return };
    let [upper, terminal] = rows.as_mut_slice() else { return };
    let PaneNode::Split { kind: LayoutKind::Horizontal, children, sizes } = upper
    else { return };
    if children.len() < 2 || sizes.len() != children.len()
        || !matches!(children.last(), Some(PaneNode::Leaf(p)) if p.id == sidebar_id)
    {
        return;
    }

    state.group = tree::collect_pane_ids(terminal);
    let width = tree::split_with_gaps(true, sizes, area).last().unwrap().width;
    let sidebar = children.pop().unwrap();
    sizes.pop();
    if children.len() == 1 {
        *upper = children.pop().unwrap();
    }
    let left = area.width.saturating_sub(width).saturating_sub(1);
    let work = std::mem::replace(&mut win.root, PaneNode::Split {
        kind: LayoutKind::Horizontal,
        sizes: vec![left, width],
        children: Vec::with_capacity(2),
    });
    if let PaneNode::Split { children, .. } = &mut win.root {
        children.push(work);
        children.push(sidebar);
    }
    // The active pane belongs to the terminal row.
    win.active_path.insert(0, 0);
}

fn toggle(app: &mut AppState, state: &mut State) {
    let wi = app.active_idx;
    let win = &app.windows[wi];
    if let Some(pos) = state
        .hidden
        .and_then(|id| app.windows.iter().position(|w| w.id == id))
    {
        restore_window(app, pos, state);
        if !app.windows.iter().any(|w| Some(w.id) == state.hidden) {
            state.hidden = None;
        }
        return;
    }
    state.hidden = None;
    let Some((_, _, path)) = bottom(win, &state.group) else {
        let placement = crate::pane::SplitPlacement {
            full: true,
            size: Some(state.height.map_or((33, true), |h| (h, false))),
            ..Default::default()
        };
        if let Err(e) = crate::pane::split_active_placed(
            app,
            LayoutKind::Vertical,
            None,
            None,
            None,
            &[],
            placement,
        ) {
            app.status_message = Some((e.to_string(), std::time::Instant::now(), None));
        }
        return;
    };
    let win = &mut app.windows[wi];
    tree::normalize_window_sizes(win);
    let current = tree::get_active_pane_id(&win.root, &win.active_path);
    let Some(split) = tree::node_at_mut(&mut win.root, &path) else { return };
    let PaneNode::Split {
        children, sizes, ..
    } = split
    else {
        return;
    };
    let index = children.len() - 1;
    let root = children.pop().unwrap();
    if !state.maximized || state.height.is_none() {
        state.height = sizes.last().copied();
    }
    tree::merge_freed_size(sizes, index);
    if children.len() == 1 {
        *split = children.pop().unwrap();
    }
    state.dock = tree::get_active_pane_id(split, &tree::first_leaf_path(split))
        .map(|id| (id, path));
    let ids = tree::collect_pane_ids(&root);
    let active_path = current
        .into_iter()
        .chain(win.pane_mru.iter().copied())
        .find_map(|id| tree::find_path_by_id(&root, id))
        .unwrap_or_else(|| tree::first_leaf_path(&root));
    win.pane_mru.retain(|id| !ids.contains(id));
    win.active_path = current
        .into_iter()
        .chain(win.pane_mru.iter().copied())
        .find_map(|id| tree::find_path_by_id(&win.root, id))
        .unwrap_or_else(|| tree::first_leaf_path(&win.root));
    if let Some(pid) = tree::get_active_pane_id(&win.root, &win.active_path) {
        tree::touch_mru(&mut win.pane_mru, pid);
    }
    let id = app.next_win_id;
    app.next_win_id += 1;
    let area = win.area;
    app.windows.push(Window {
        root,
        active_path,
        name: format!("terminal-{id}"),
        id,
        area,
        window_size: None,
        window_options: Default::default(),
        activity_flag: false,
        bell_flag: false,
        silence_flag: false,
        last_output_time: std::time::Instant::now(),
        last_seen_version: 0,
        manual_rename: true,
        layout_index: 0,
        pane_mru: ids,
        zoom_saved: None,
        linked_from: None,
        floating: vec![],
        floating_focus: None,
    });
    crate::resize_window::note_window_created(app, id);
    app.on_window_appended();
    tree::resize_window_panes(app, app.windows.len() - 1, area);
    state.hidden = Some(id);
}

// Only windows that used a pane action need focus and height tracking.
pub fn on_event(app: &mut AppState, event: &str) {
    let Some(win) = app.windows.get(app.active_idx) else {
        return;
    };
    if !app.pane_actions.contains_key(&win.id) {
        return;
    }
    let action = match event {
        "after-select-pane" => "follow-focus",
        "after-split-window" => "remember-focus",
        "after-resize-pane" => "remember-height",
        "after-kill-pane" | "pane-exited" => "pane-exited",
        _ => return,
    };
    update(app, action);
}

pub fn run(app: &mut AppState, action: &str) {
    match action {
        "grow" | "shrink" | "reset" | "toggle-maximize" | "toggle-terminal" | "toggle-broot" | "split-equal" => {
            update(app, action)
        }
        _ => {
            app.status_message = Some((
                format!("Unknown pane action: {action}"),
                std::time::Instant::now(),
                None,
            ))
        }
    }
}

fn update(app: &mut AppState, action: &str) {
    let Some(win) = app.windows.get(app.active_idx) else {
        return;
    };
    if win.zoom_saved.is_some()
        || win.floating_focus.is_some()
        || win.linked_from.is_some()
        || win.area.is_empty()
    {
        return;
    }
    let id = win.id;
    let previous = crate::copy_mode::active_pane_id(app);
    let mut state = app.pane_actions.remove(&id).unwrap_or_default();
    let win = &mut app.windows[app.active_idx];
    let mut changed = true;
    match action {
        "grow" => resize(win, Action::Grow),
        "shrink" => resize(win, Action::Shrink),
        "toggle-maximize" | "reset" => {
            state.maximized = action != "reset" && !state.maximized;
            if state.maximized {
                if state.hidden.is_none() {
                    state.height = bottom(win, &state.group).map(|(_, h, _)| h).or(state.height);
                }
                resize(win, Action::Maximize);
            } else {
                resize(win, Action::Reset);
                if state.hidden.is_none() {
                    if let Some(h) = state.height {
                        restore_height(win, &state.group, h);
                    }
                }
            }
        }
        "toggle-broot" | "split-equal" => {
            let result = if action == "split-equal" {
                split_equal(app)
            } else {
                toggle_broot(app, &mut state)
            };
            if let Err(message) = result {
                app.status_message = Some((message, std::time::Instant::now(), None));
            }
        }
        "toggle-terminal" => {
            if state.sidebar.is_none() {
                let win = &app.windows[app.active_idx];
                state.sidebar_id = state.sidebar_id
                    .filter(|&id| tree::find_path_by_id(&win.root, id).is_some())
                    .or_else(|| browser_pane(app).map(|(_, id, _, _)| id));
            }
            toggle(app, &mut state);
            if state.hidden.is_none() {
                extend_sidebar(&mut app.windows[app.active_idx], &mut state);
            }
            if state.maximized && state.hidden.is_some() {
                resize(&mut app.windows[app.active_idx], Action::Maximize);
            }
        }
        "follow-focus" if state.maximized => {
            let active = tree::get_active_pane_id(&win.root, &win.active_path);
            if active.is_some_and(|pid| state.group.contains(&pid)) {
                changed = false;
            } else {
                resize(win, Action::Maximize);
            }
        }
        "pane-exited" => {
            changed = false;
            if let Some(old) = state
                .last_focus
                .filter(|&pid| tree::find_path_by_id(&win.root, pid).is_none())
            {
                if let Some(i) = state.group.iter().position(|&p| p == old) {
                    if let Some(path) = state.group[i + 1..]
                        .iter()
                        .chain(state.group[..i].iter().rev())
                        .find_map(|&pid| tree::find_path_by_id(&win.root, pid))
                    {
                        win.active_path = path;
                        if let Some(h) = state.height {
                            restore_height(win, &state.group, h);
                        }
                        changed = true;
                    }
                }
            }
        }
        "remember-height" | "remember-focus" | "follow-focus" => changed = false,
        _ => {
            app.pane_actions.insert(id, state);
            return;
        }
    }
    let win = &app.windows[app.active_idx];
    state.last_focus = tree::get_active_pane_id(&win.root, &win.active_path);
    let visible = if state.hidden.is_none() {
        bottom(win, &state.group)
    } else {
        None
    };
    if let Some((node, h, _)) = visible {
        state.group = tree::collect_pane_ids(node);
        if !state.maximized || state.height.is_none() || action == "remember-height" {
            state.height = Some(h);
        }
    } else {
        state.group.clear();
    }
    app.pane_actions.insert(id, state);
    if changed {
        crate::copy_mode::retarget_mode_to_active_pane(app, previous);
        tree::resize_all_panes(app);
    }
}
