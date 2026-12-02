//! The database switcher in the title bar (child module of `app`): a search
//! box over the server's databases, then New Database (which opens a small
//! name popup). Same shape as the connection switcher; the kit's menu has no
//! search, and a server can hold hundreds of databases.

use gpui_kit::component::input::InputEvent;

use super::*;

const WIDTH: f32 = 280.;
/// Rows shown before the list scrolls.
const SHOWN: usize = 12;

/// The "New Database" popup: a name box, with the server's error under it.
pub struct NewDb {
    input: Entity<InputState>,
    error: Option<String>,
    busy: bool,
    _sub: Subscription,
}

pub struct DbPicker {
    names: Vec<String>,
    active: String,
    query: Entity<InputState>,
    /// Indexes into `names` that match the query.
    matches: Vec<usize>,
    pick: usize,
    scroll: UniformListScrollHandle,
    _sub: Subscription,
}

impl DbPicker {
    pub fn new(
        names: Vec<String>,
        active: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search databases…"));
        let _sub = cx.subscribe_in(
            &query,
            window,
            |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => this.refilter(cx),
                InputEvent::PressEnter { .. } => this.confirm(None, window, cx),
                _ => {}
            },
        );
        let pick = names.iter().position(|n| *n == active).unwrap_or(0);
        let scroll = UniformListScrollHandle::new();
        scroll.scroll_to_item(pick, ScrollStrategy::Center);
        Self {
            matches: (0..names.len()).collect(),
            names,
            active,
            query,
            pick,
            scroll,
            _sub,
        }
    }

    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.read(cx).focus_handle(cx)
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let q = self.query.read(cx).value().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        self.matches = (0..self.names.len())
            .filter(|&i| {
                let hay = self.names[i].to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .collect();
        self.pick = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.matches.len();
        if n == 0 {
            return;
        }
        self.pick = (self.pick as isize + delta).rem_euclid(n as isize) as usize;
        self.scroll
            .scroll_to_item(self.pick, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Switch to the highlighted database, or to the one at `row`.
    fn confirm(&mut self, row: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&m) = self.matches.get(row.unwrap_or(self.pick)) else {
            return;
        };
        let name = self.names[m].clone();
        let view = cx.global::<TuskHandle>().0.clone();
        view.update(cx, |app, cx| {
            app.db_picker = None;
            app.switch_database(name, window, cx);
            cx.notify();
        });
    }
}

impl DbPicker {
    /// Close the picker and drop the database at `row`, after a confirmation.
    fn drop_database(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&m) = self.matches.get(row) else {
            return;
        };
        let name = self.names[m].clone();
        let view = cx.global::<TuskHandle>().0.clone();
        view.update(cx, |app, cx| {
            app.db_picker = None;
            app.drop_database(name, window, cx);
            cx.notify();
        });
    }

    /// Close the picker and ask for the new database's name.
    fn new_database(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.global::<TuskHandle>().0.clone();
        view.update(cx, |app, cx| {
            app.db_picker = None;
            app.open_new_db(window, cx);
            cx.notify();
        });
    }
}

impl Render for DbPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let (fg, muted) = (t.foreground, t.muted_foreground);
        let row_h = crate::settings::row_h();
        let n = self.matches.len();
        let this = cx.entity();
        let list = uniform_list("db-picker-list", n, move |range, _, cx| {
            let p = this.read(cx);
            range
                .map(|r| {
                    let name = &p.names[p.matches[r]];
                    let selected = *name == p.active;
                    let this = this.clone();
                    let drop_this = this.clone();
                    div()
                        .id(("db-picker-row", r))
                        .group("db-picker-row")
                        .w_full()
                        .h(px(row_h))
                        .px_2()
                        .mx_1()
                        .rounded(crate::theme::RADIUS_SM)
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(crate::settings::ui_text()))
                        .when(r == p.pick, |d| d.bg(t.tokens.table_active))
                        .hover(|d| d.bg(muted.opacity(0.12)))
                        .child(div().w(px(12.)).flex_none().when(selected, |d| {
                            d.child(Icon::new(IconName::Check).size(px(12.)).text_color(fg))
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(fg)
                                .child(name.clone()),
                        )
                        // The open database can't be dropped.
                        .when(!selected, |d| {
                            d.child(
                                div()
                                    .id(("db-picker-drop", r))
                                    .flex_none()
                                    .size(px(20.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(crate::theme::RADIUS_SM)
                                    .text_color(muted)
                                    .invisible()
                                    .group_hover("db-picker-row", |d| d.visible())
                                    .hover(|d| d.text_color(fg).bg(muted.opacity(0.12)))
                                    .child(Icon::new(IconName::Trash).size(px(12.)))
                                    .tooltip(|window, cx| {
                                        gpui_kit::component::tooltip::Tooltip::new(
                                            "Drop Database…",
                                        )
                                        .build(window, cx)
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                        cx.stop_propagation();
                                        drop_this.update(cx, |p, cx| p.drop_database(r, window, cx));
                                    }),
                            )
                        })
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            this.update(cx, |p, cx| p.confirm(Some(r), window, cx));
                        })
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .h(px(n.clamp(1, SHOWN) as f32 * row_h));

        let new_row = div()
            .id("db-picker-new")
            .w_full()
            .h(px(row_h))
            .px_2()
            .mx_1()
            .rounded(crate::theme::RADIUS_SM)
            .flex()
            .items_center()
            .text_size(px(crate::settings::ui_text()))
            .text_color(fg)
            .hover(|d| d.bg(muted.opacity(0.12)))
            .child("New Database…")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.new_database(window, cx)),
            );

        div()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .gap_1()
            .key_context("DbPicker")
            .on_action(cx.listener(|this, _: &DbPickUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &DbPickDown, _, cx| this.step(1, cx)))
            .child(Input::new(&self.query).small())
            .child(if n == 0 {
                div()
                    .p_2()
                    .text_caption()
                    .text_color(muted)
                    .child("No match")
                    .into_any_element()
            } else {
                list.into_any_element()
            })
            .child(div().h(px(1.)).mx_1().bg(t.border))
            .child(new_row)
    }
}

impl TuskApp {
    /// Open the database switcher and focus its search box.
    pub(super) fn open_db_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names = self.databases.clone();
        let active = self.current_database();
        let picker = cx.new(|cx| DbPicker::new(names, active, window, cx));
        let focus = picker.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        self.db_picker = Some(picker);
        cx.notify();
    }

    /// Open the "New Database" popup and focus its name box.
    pub(super) fn open_new_db(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pool.is_none() {
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Database name"));
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _, cx| match ev {
            InputEvent::PressEnter { .. } => this.create_database(cx),
            InputEvent::Change => {
                if let Some(n) = this.new_db.as_mut() {
                    n.error = None;
                    cx.notify();
                }
            }
            _ => {}
        });
        // After the current dispatch: the popover closing hands focus back.
        let focus = input.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        self.new_db = Some(NewDb {
            input,
            error: None,
            busy: false,
            _sub: sub,
        });
        cx.notify();
    }

    /// `DROP DATABASE`, after a confirmation that Return can't accept. The
    /// open database is refused; the list is refreshed afterwards.
    fn drop_database(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if name == self.current_database() {
            self.toast_info("Switch to another database before dropping this one.");
            return;
        }
        let answer = crate::dialog_keys::confirm(
            window,
            PromptLevel::Critical,
            &format!("Drop database “{name}”?"),
            Some("All of its tables and data are deleted. This can't be undone."),
            "Drop",
            cx,
        );
        cx.spawn(async move |weak, cx: &mut AsyncApp| {
            if !answer.await {
                return;
            }
            let sql = format!("DROP DATABASE {}", db::quote_ident(&name));
            let result = db::run_exec(&pool, &sql).await;
            let dbs = db::fetch_databases(&pool).await.ok();
            let _ = weak.update(cx, |this: &mut TuskApp, cx| {
                if let Some(dbs) = dbs {
                    this.databases = dbs;
                }
                match result {
                    Ok(_) => this.toast(true, format!("Dropped database {name}")),
                    Err(e) => this.toast(false, format!("Can't drop {name}: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// `CREATE DATABASE` with the typed name. The popup closes on success and
    /// the list is refreshed so the database shows up in the picker; the
    /// current database stays open. An error stays in the popup.
    fn create_database(&mut self, cx: &mut Context<Self>) {
        let (Some(pool), Some(n)) = (self.pool.clone(), self.new_db.as_mut()) else {
            return;
        };
        if n.busy {
            return;
        }
        let name = n.input.read(cx).value().trim().to_string();
        if name.is_empty() {
            n.error = Some("Enter a name.".into());
        } else if self.databases.contains(&name) {
            n.error = Some(format!("“{name}” already exists."));
        } else {
            n.busy = true;
            n.error = None;
            cx.spawn(async move |weak, cx: &mut AsyncApp| {
                let sql = format!("CREATE DATABASE {}", db::quote_ident(&name));
                let result = db::run_exec(&pool, &sql).await;
                let dbs = match &result {
                    Ok(_) => db::fetch_databases(&pool).await.ok(),
                    Err(_) => None,
                };
                let _ = weak.update(cx, |this: &mut TuskApp, cx| {
                    match result {
                        Ok(_) => {
                            this.new_db = None;
                            if let Some(dbs) = dbs {
                                this.databases = dbs;
                            }
                            this.toast(true, format!("Created database {name}"));
                        }
                        Err(e) => {
                            if let Some(n) = this.new_db.as_mut() {
                                n.busy = false;
                                n.error = Some(e);
                            }
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub(super) fn render_new_db(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(n) = &self.new_db else {
            return div().into_any_element();
        };
        let t = cx.theme();
        let (border, bg, fg, muted) = (t.border, t.popover, t.foreground, t.muted_foreground);
        let danger = t.danger;
        let backdrop = crate::theme::backdrop(t);
        let (busy, error) = (n.busy, n.error.clone());
        div()
            .id("new-db-backdrop")
            .absolute()
            .inset_0()
            .bg(backdrop)
            .flex()
            .items_start()
            .justify_center()
            .pt(px(96.))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.new_db = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("new-db-card")
                    .key_context("NewDbSheet")
                    .w(px(380.))
                    .flex()
                    .flex_col()
                    .rounded(crate::theme::RADIUS_LG)
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(40.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px_4()
                            .border_b_1()
                            .border_color(border)
                            .text_sm()
                            .text_color(fg)
                            .child("New Database"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .child(Input::new(&n.input).small())
                            .when_some(error, |d, e| {
                                d.child(div().text_caption().text_color(danger).child(e))
                            })
                            .when(busy, |d| {
                                d.child(div().text_caption().text_color(muted).child("Creating…"))
                            }),
                    )
                    .child(
                        div()
                            .h(px(48.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .px_4()
                            .border_t_1()
                            .border_color(border)
                            .child(
                                Button::new("new-db-cancel")
                                    .label("Cancel")
                                    .small()
                                    .outline()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.new_db = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("new-db-create")
                                    .label("Create")
                                    .small()
                                    .primary()
                                    .disabled(busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.create_database(cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
