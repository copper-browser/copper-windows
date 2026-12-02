//! Task Manager (Mac `Fork/TaskManager.swift`, copper-browser/Copper#227):
//! every tab with a page loaded, in any space, with what its page's process
//! holds and the CPU it used since the last look, the heaviest first. Sleep
//! puts a tab to sleep by the idle sweep's rules (a tab on screen, playing
//! sound or holding something typed says why it stays awake); End Process
//! stops the page's process, and the tab shows that its page went away.
//! Tabs that share a process show its numbers on each of their rows. Looked
//! at again every two seconds while it is open, never after.

use super::Panel;
use super::plate::{self, Plate};
use crate::chrome::glyph;
use crate::platform::Shell;
use copper_core::browser::TabId;
use copper_engine::PageView;
use copper_shell_core::tasks::{self, Row, Sampler};
use copper_win_ui::win::Ui;
use copper_win_ui::{Align, Insets, Node, NodeId, Role, Token, Trim, Weight};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub const ID: &str = "tasks";

#[derive(Clone, Debug)]
enum Hit {
    Sleep(TabId, String),
    End(TabId, u32),
    Show(TabId),
}

#[derive(Clone, Copy, Default)]
struct Nodes {
    list: Option<NodeId>,
    summary: Option<NodeId>,
}

/// The Task Manager panel.
#[derive(Default)]
pub struct Tasks {
    nodes: Cell<Nodes>,
    hits: RefCell<HashMap<NodeId, Hit>>,
    sampler: RefCell<Sampler>,
    /// What the last Sleep or End came to.
    said: RefCell<String>,
    /// Bumped by every open and close: an older look stops.
    epoch: Cell<u64>,
    /// A look is under way.
    looking: Cell<bool>,
}

thread_local! {
    /// The panel, for the looks that outlive a call.
    static ME: RefCell<Option<Rc<Tasks>>> = const { RefCell::new(None) };
}

fn me() -> Option<Rc<Tasks>> {
    ME.with(|m| m.borrow().clone())
}

/// Register the panel (`show-tasks`, "Task Manager" in Ctrl+K).
pub fn register(shell: &Shell) {
    let panel = Rc::new(Tasks::default());
    ME.with(|m| *m.borrow_mut() = Some(panel.clone()));
    shell.view().panels().add(shell, panel);
}

impl Tasks {
    /// Weigh the pages, sample the CPU, draw; then again in two seconds
    /// while the panel stays open.
    fn look(self: &Rc<Self>, shell: &Shell) {
        if self.looking.replace(true) {
            return;
        }
        let me = self.clone();
        let weak = shell.downgrade();
        let epoch = self.epoch.get();
        copper_win_rt::spawn_local(async move {
            let Some(shell) = weak.upgrade() else { return };
            let (weighed, asleep) = tasks::weigh(&shell).await;
            let processes: Vec<u32> = weighed.iter().map(|(_, _, _, w)| w.process).collect();
            let cpu = me.sampler.borrow_mut().sample(
                processes,
                copper_engine_webview2::process::cpu_seconds,
                std::time::Instant::now(),
            );
            let rows = tasks::rows(weighed, &cpu);
            me.looking.set(false);
            if me.epoch.get() != epoch || shell.view().panels().showing() != Some(ID) {
                return;
            }
            me.draw(&shell, rows, asleep);
            drop(shell);
            copper_win_rt::sleep(tasks::EVERY).await;
            if me.epoch.get() == epoch
                && let Some(shell) = weak.upgrade()
                && shell.view().panels().showing() == Some(ID)
            {
                me.look(&shell);
            }
        });
    }

    fn draw(&self, shell: &Shell, rows: Vec<Row>, asleep: usize) {
        let Nodes {
            list: Some(list),
            summary: Some(summary),
        } = self.nodes.get()
        else {
            return;
        };
        let mut head = tasks::summary(&rows, asleep);
        let said = self.said.borrow().clone();
        if !said.is_empty() {
            head = format!("{head} — {said}");
        }
        let made = shell.view().chrome().read(move |ui, _| {
            ui.tree.set_text(summary, &head);
            ui.tree.clear_children(list);
            let mut hits = Vec::new();
            let card = plate::card(ui, list);
            if rows.is_empty() {
                plate::nothing(ui, card, "No page is loaded.");
                return hits;
            }
            for (i, r) in rows.iter().enumerate() {
                if i > 0 {
                    plate::rule(ui, card);
                }
                hits.extend(row(ui, card, r));
            }
            hits
        });
        let Some(made) = made else { return };
        let mut hits = self.hits.borrow_mut();
        hits.clear();
        hits.extend(made);
    }
}

/// One tab's line: its title and site (a click shows it), then memory,
/// CPU and process, then Sleep and End Process.
fn row(ui: &mut Ui, card: NodeId, r: &Row) -> Vec<(NodeId, Hit)> {
    let line = ui.tree.add(
        card,
        Node::row()
            .gap(12.0)
            .padding(Insets::hv(14.0, 8.0))
            .align(Align::Center)
            .role(Role::Group)
            .name(&r.title),
    );
    let words = ui.tree.add(
        line,
        Node::column()
            .gap(2.0)
            .grow(1.0)
            .shrink(1.0)
            .hover_fill(Token::Hover)
            .radius(6.0)
            .button(&r.title),
    );
    ui.tree.add(
        words,
        Node::text(&r.title, 13.0)
            .ink(Token::Ink)
            .trim(Trim::End)
            .role(Role::None),
    );
    let shared = if r.sharing > 1 {
        format!(" · shares its process with {}", r.sharing - 1)
    } else {
        String::new()
    };
    ui.tree.add(
        words,
        Node::text(&format!("{}{shared}", r.host), 11.5)
            .ink(Token::Muted)
            .trim(Trim::End)
            .role(Role::None),
    );
    for (text, width) in [
        (tasks::size(r.bytes), 70.0),
        (tasks::cpu_text(r.cpu), 46.0),
        (r.process.to_string(), 52.0),
    ] {
        ui.tree.add(
            line,
            Node::text(&text, 12.0)
                .weight(Weight::Medium)
                .ink(Token::Muted)
                .width(width)
                .shrink(0.0)
                .text_align(copper_win_ui::TextAlign::Trailing),
        );
    }
    let sleep = plate::quick(ui, line, "Sleep", Token::Ink.into(), false);
    let end = plate::quick(ui, line, "End Process", plate::RED, false);
    vec![
        (words, Hit::Show(r.id.clone())),
        (sleep, Hit::Sleep(r.id.clone(), r.title.clone())),
        (end, Hit::End(r.id.clone(), r.process)),
    ]
}

impl Panel for Tasks {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> String {
        "Task Manager".into()
    }

    fn glyph(&self) -> char {
        glyph::GAUGE
    }

    fn width(&self) -> f32 {
        640.0
    }

    fn build(&self, ui: &mut Ui, p: &Plate) {
        let summary = ui.tree.add(
            p.body,
            Node::text("Weighing the pages…", 12.0)
                .ink(Token::Muted)
                .trim(Trim::Wrap)
                .padding(Insets::new(2.0, 0.0, 0.0, 8.0)),
        );
        let scroll = ui
            .tree
            .add(p.body, Node::scroll().max_height(420.0).shrink(1.0));
        let list = ui.tree.add(scroll, Node::column());
        self.hits.borrow_mut().clear();
        self.nodes.set(Nodes {
            list: Some(list),
            summary: Some(summary),
        });
    }

    fn refresh(&self, shell: &Shell) {
        if let Some(me) = me() {
            me.look(shell);
        }
    }

    fn click(&self, shell: &Shell, id: NodeId) -> bool {
        let Some(hit) = self.hits.borrow().get(&id).cloned() else {
            return false;
        };
        match hit {
            Hit::Show(tab) => {
                shell.view().panels().hide(shell);
                crate::palette::live::switch_to(shell, &tab);
            }
            Hit::Sleep(tab, title) => {
                let weak = shell.downgrade();
                let me = me();
                copper_win_rt::spawn_local(async move {
                    let outcome = copper_shell_core::shell::put_to_sleep(&weak, tab).await;
                    if let (Some(me), Some(s)) = (me, weak.upgrade()) {
                        *me.said.borrow_mut() = tasks::slept_words(&title, outcome);
                        me.look(&s);
                    }
                });
            }
            Hit::End(tab, pid) => {
                // The engine's own way: the page says it went away
                // (`PageEvent::Crashed(TerminatedByApi)`).
                if let Some(page) = shell.page(&tab) {
                    page.terminate_web_process();
                }
                *self.said.borrow_mut() = tasks::ended_words(&[pid]);
                let weak = shell.downgrade();
                copper_win_rt::spawn_local(async move {
                    copper_win_rt::sleep(std::time::Duration::from_millis(500)).await;
                    if let Some(s) = weak.upgrade() {
                        super::refresh_soon(&s, ID);
                    }
                });
            }
        }
        true
    }

    fn closed(&self) {
        self.epoch.set(self.epoch.get() + 1);
        self.nodes.set(Nodes::default());
        self.hits.borrow_mut().clear();
        self.sampler.borrow_mut().forget();
        self.said.borrow_mut().clear();
    }
}
