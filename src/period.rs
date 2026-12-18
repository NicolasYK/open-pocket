use super::*;
use chrono::Months;
use finance::brl;

impl Pocket {
    pub(super) fn select_month(&mut self, month: NaiveDate, cx: &mut Context<Self>) {
        self.date = finance::month_end(month, self.clock);
        self.form = None;
        self.sum = self.store.summary(self.date);
        self.shown = 50;
        cx.notify()
    }
    pub(super) fn period_picker(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let month = self.date.with_day(1).unwrap();
        let mut picker = row()
            .bg(rgb(c.card))
            .border_1()
            .border_color(rgb(c.line))
            .rounded(px(9.));
        for (i, next) in [month - Months::new(1), month, month + Months::new(1)]
            .into_iter()
            .enumerate()
        {
            if i == 1 {
                picker = picker.child(
                    button(
                        "calendar",
                        format!("{} {}", MONTHS[month.month0() as usize], month.year()),
                        false,
                        c,
                        cx,
                        move |s, w, cx| s.edit(Form::Calendar(month.year()), w, cx),
                    )
                    .bg(rgb(c.card))
                    .border_0()
                    .gap_2()
                    .child(icon("calendar", 17., c.accent)),
                );
            } else {
                let symbol = if i == 0 { "left" } else { "right" };
                picker = if next <= self.clock && next.year() > 0 {
                    picker.child(
                        button(symbol, "", false, c, cx, move |s, _, cx| {
                            s.select_month(next, cx)
                        })
                        .px_0()
                        .w(px(38.))
                        .bg(rgb(c.card))
                        .border_0()
                        .child(icon(symbol, 18., c.ink)),
                    )
                } else {
                    picker.child(
                        row()
                            .w(px(38.))
                            .justify_center()
                            .child(icon(symbol, 18., c.control)),
                    )
                };
            }
        }
        picker
    }
    pub(super) fn calendar_grid(&self, year: i32, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut header = row().justify_between();
        for (target, id, symbol) in [(year - 1, "earlier", "left"), (year + 1, "later", "right")] {
            if target > year {
                header = header.child(c.title(year.to_string()));
            }
            header = if (1..=self.clock.year()).contains(&target) {
                header.child(
                    button(id, "", false, c, cx, move |s, _, cx| {
                        s.form = Some(Form::Calendar(target));
                        cx.notify()
                    })
                    .size(px(40.))
                    .px_0()
                    .bg(rgb(c.card))
                    .border_color(rgb(c.control))
                    .child(icon(symbol, 18., c.ink)),
                )
            } else {
                header.child(
                    row()
                        .border_1()
                        .border_color(rgb(c.line))
                        .rounded(px(9.))
                        .bg(rgb(c.bg))
                        .size(px(40.))
                        .justify_center()
                        .child(icon(symbol, 18., c.control)),
                )
            };
        }
        let mut grid = col().gap(px(8.)).child(header);
        for j in 0..4 {
            let mut line = row().gap(px(8.));
            for i in 0..3 {
                let index = 3 * j + i;
                let month = NaiveDate::from_ymd_opt(year, index as u32 + 1, 1).unwrap();
                let name = MONTHS[index];
                let selected = Some(month) == self.date.with_day(1);
                line = if month <= self.clock {
                    line.child(
                        button(("month", index), name, selected, c, cx, move |s, _, cx| {
                            s.select_month(month, cx)
                        })
                        .flex_1()
                        .h(px(44.))
                        .px_0()
                        .when(Some(month) == self.clock.with_day(1), |b| b.underline())
                        .when(!selected, |b| {
                            b.bg(rgb(c.card))
                                .text_color(rgb(c.ink))
                                .border_color(rgb(c.control))
                                .when(Some(month) == self.clock.with_day(1), |b| {
                                    b.border_2()
                                        .border_color(rgb(c.accent))
                                        .text_color(rgb(c.accent))
                                })
                        }),
                    )
                } else {
                    line.child(
                        row()
                            .flex_1()
                            .h(px(44.))
                            .justify_center()
                            .rounded(px(8.))
                            .bg(rgb(c.bg))
                            .child(label(name, 14., c.control)),
                    )
                };
            }
            grid = grid.child(line);
        }
        grid
    }
    pub(super) fn year_picker(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let year = self.report_year;
        let mut line = row()
            .bg(rgb(c.card))
            .border_1()
            .border_color(rgb(c.line))
            .rounded(px(9.));
        for (step, id) in [(-1, "left"), (0, "year"), (1, "right")] {
            let target = year + step;
            if step == 0 {
                line = line.child(
                    button(id, year.to_string(), false, c, cx, |s, _, cx| {
                        s.report_year = s.clock.year();
                        cx.notify()
                    })
                    .border_0()
                    .bg(rgb(c.card))
                    .w(px(112.))
                    .text_size(px(16.)),
                );
            } else if (1..=self.clock.year()).contains(&target) {
                line = line.child(
                    button(id, "", false, c, cx, move |s, _, cx| {
                        s.report_year = target;
                        cx.notify()
                    })
                    .px_0()
                    .w(px(40.))
                    .bg(rgb(c.card))
                    .border_0()
                    .child(icon(id, 18., c.ink)),
                )
            } else {
                line = line.child(div().w(px(40.)))
            }
        }
        line
    }
    pub(super) fn calendar_page(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let year = self.report_year;
        let mut panel = c.panel().child(c.title(format!("Meses de {year}")));
        for j in 0..4 {
            let mut line = row().gap_4();
            for i in 0..3 {
                let index = j * 3 + i;
                let month = NaiveDate::from_ymd_opt(year, index as u32 + 1, 1).unwrap();
                let selected = Some(month) == self.date.with_day(1);
                let offset =
                    (self.clock.year() - year) * 12 + self.clock.month0() as i32 - index as i32;
                let amount = self
                    .reports
                    .monthly
                    .get(offset as usize)
                    .map_or(0, |r| r.expenses);
                let card = col()
                    .gap_4()
                    .flex_1()
                    .rounded(px(9.))
                    .p_4()
                    .border_1()
                    .border_color(rgb(if selected { c.accent } else { c.line }))
                    .when(selected, |v| v.bg(rgb(c.wash)))
                    .child(
                        row()
                            .justify_between()
                            .child(
                                label(MONTHS[index], 16., if selected { c.accent } else { c.ink })
                                    .font_weight(FontWeight::BOLD),
                            )
                            .when(month <= self.clock, |v| v.child(icon("right", 16., c.sub))),
                    )
                    .child(
                        row()
                            .justify_between()
                            .flex_wrap()
                            .child(c.note("Despesas"))
                            .child(
                                label(
                                    if month > self.clock {
                                        "—".into()
                                    } else {
                                        brl(amount)
                                    },
                                    16.,
                                    c.ink,
                                )
                                .font_weight(FontWeight::BOLD),
                            ),
                    );
                line = if month <= self.clock {
                    line.child(
                        card.id(("month-card", index))
                            .tab_index(0)
                            .tab_stop(c.interactive)
                            .cursor_pointer()
                            .hover(|v| v.bg(rgb(c.wash)))
                            .focus(|v| v.border_color(rgb(c.balance)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.select_month(month, cx);
                                s.go(Page::Home, cx)
                            }))
                            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                                if e.keystroke.key == "enter" {
                                    s.select_month(month, cx);
                                    s.go(Page::Home, cx)
                                }
                            })),
                    )
                } else {
                    line.child(card)
                }
            }
            panel = panel.child(line)
        }
        panel
    }
    pub(super) fn report_list(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let year = self.report_year;
        let tabs = row()
            .gap_2()
            .child(button(
                "monthly",
                "Mensal",
                !self.annual,
                c,
                cx,
                |s, _, cx| {
                    s.annual = false;
                    cx.notify()
                },
            ))
            .child(button("annual", "Anual", self.annual, c, cx, |s, _, cx| {
                s.annual = true;
                cx.notify()
            }))
            .child(div().flex_1());
        let title = if self.annual {
            "Resumo anual".to_string()
        } else {
            format!("Resumo de {year}")
        };
        let mut block=c.panel().gap_1().child(tabs.child(c.title(title))).child(c.note("Economia é a diferença entre receitas e despesas. O saldo inclui períodos anteriores. O período atual é parcial.").py_2());
        let cell = |text: String, color| label(text, 15., color).flex_1().text_right();
        let mut head = row().child(c.note("Período").w(px(118.)));
        for h in ["Receitas", "Despesas", "Economia", "Saldo final"] {
            head = head.child(cell(h.into(), c.sub))
        }
        block = block.child(head);
        let reports = if self.annual {
            &self.reports.yearly
        } else {
            &self.reports.monthly
        };
        let mut count = 0;
        for r in reports
            .iter()
            .filter(|r| self.annual || r.start.year() == year)
            .take(self.shown + 1)
        {
            if count == self.shown {
                return block.child(button(
                    "more-years",
                    "Mostrar mais",
                    false,
                    c,
                    cx,
                    |s, _, cx| {
                        s.shown += 50;
                        cx.notify()
                    },
                ));
            }
            count += 1;
            let date = r.start;
            let name = if self.annual {
                date.year().to_string()
            } else {
                MONTHS[date.month0() as usize].to_owned()
            };
            let savings = r.savings();
            let sign = if savings > 0 { "+" } else { "" };
            let current = date.year() == self.clock.year()
                && (self.annual || date.month() == self.clock.month());
            block = block.child(
                row()
                    .border_t_1()
                    .border_color(rgb(c.line))
                    .pt_1()
                    .child(
                        button(("period", count), name, false, c, cx, move |s, w, cx| {
                            if s.annual {
                                s.report_year = date.year();
                                s.annual = false;
                                cx.notify()
                            } else {
                                s.select_month(date, cx);
                                s.reset_entries(false, w, cx);
                                s.go(Page::Expenses, cx)
                            }
                        })
                        .w(px(118.))
                        .min_h(px(32.))
                        .justify_start()
                        .bg(rgb(c.card))
                        .border_color(rgb(c.card))
                        .when(current, |v| v.underline()),
                    )
                    .child(cell(brl(r.income), c.ink))
                    .child(cell(brl(r.expenses), c.ink))
                    .child(
                        cell(
                            format!("{sign}{}", brl(savings)),
                            if savings < 0 {
                                c.negative
                            } else if savings > 0 {
                                c.accent
                            } else {
                                c.sub
                            },
                        )
                        .font_weight(FontWeight::BOLD),
                    )
                    .child(cell(brl(r.balance), c.ink)),
            );
        }
        block.when(count == 0, |b| {
            b.child(c.note("Nenhum lançamento neste ano."))
        })
    }
    pub(super) fn chart(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let first = self.date.with_day(1).unwrap();
        let offset = (self.clock.year() - first.year()) * 12 + self.clock.month() as i32
            - first.month() as i32;
        let mut series = Vec::new();
        let mut labels = row();
        let mut high = 0.;
        let mut low = 0.;
        for i in (0..6).rev() {
            let month = first - Months::new(i);
            let (a, b, d) = self
                .reports
                .monthly
                .get(offset as usize + i as usize)
                .map(|r| (r.income as f32, r.expenses as f32, r.balance as f32))
                .unwrap_or_default();
            high = f32::max(high, a.max(b).max(d));
            low = f32::min(low, d);
            series.push((a, b, d));
            let text = &MONTHS[month.month0() as usize][..3];
            labels = labels.child(
                button(("tick", i as usize), text, false, c, cx, move |s, _, cx| {
                    if month.year() > 0 {
                        s.select_month(month, cx)
                    }
                })
                .flex_1()
                .min_h(px(24.))
                .border_0()
                .when(i == 0, |s| s.underline().font_weight(FontWeight::BOLD))
                .bg(rgb(if i == 0 { c.wash } else { c.card }))
                .text_color(rgb(if i == 0 { c.accent } else { c.sub })),
            );
        }
        if high == low {
            return row().h(px(155.)).justify_center().child(c.note(
                "Registre uma receita ou despesa para ver a evolução dos últimos seis meses.",
            ));
        }
        let mut scale = col().h(px(148.)).w(px(60.)).justify_between();
        for i in 0..=4 {
            let value = (high - (high - low) * i as f32 / 4.) / 100.;
            let tick = if value.abs() >= 1e6 {
                format!("{:.1} mi", value / 1e6)
            } else if value.abs() >= 1000. {
                format!("{:.1} mil", value / 1000.)
            } else if high - low < 1000. {
                format!("{value:.2}")
            } else {
                format!("{value:.0}")
            };
            scale = scale.child(label(tick.replace('.', ","), 13., c.sub).text_right());
        }
        let plot = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let width: f32 = bounds.size.width.into();
                let height: f32 = bounds.size.height.into();
                let step = width / 6.;
                let y = |v: f32| 6. + (height - 12.) * (high - v) / (high - low);
                let pos = |x: f32, dy: f32| bounds.origin + point(px(x), px(dy));
                let rect = |window: &mut Window, x, dy, w, h, color, r| {
                    window.paint_quad(
                        fill(Bounds::new(pos(x, dy), size(px(w), px(h))), rgb(color))
                            .corner_radii(px(r)),
                    )
                };
                for i in 0..=4 {
                    rect(
                        window,
                        0.,
                        6. + (height - 12.) * i as f32 / 4.,
                        width,
                        1.,
                        c.line,
                        0.,
                    )
                }
                rect(window, 0., y(0.), width, 1., c.control, 0.);
                let bw = (step * 0.17).min(26.);
                for (i, &(a, b, _)) in series.iter().enumerate() {
                    let x = (i as f32 + 0.5) * step;
                    for (left, v, color) in [(x - bw - 2., a, c.income), (x + 2., b, c.expense)] {
                        if v > 0. {
                            rect(window, left, y(v), bw, (y(0.) - y(v)).max(1.), color, 2.)
                        }
                    }
                }
                for (width, color) in [(6., c.card), (2.5, c.balance)] {
                    let mut line = PathBuilder::stroke(px(width));
                    for (i, &(_, _, balance)) in series.iter().enumerate() {
                        let p = pos((i as f32 + 0.5) * step, y(balance));
                        if i == 0 {
                            line.move_to(p)
                        } else {
                            line.line_to(p)
                        }
                    }
                    if let Ok(path) = line.build() {
                        window.paint_path(path, rgb(color))
                    }
                }
                for (i, &(_, _, balance)) in series.iter().enumerate() {
                    let x = (i as f32 + 0.5) * step;
                    let cy = y(balance);
                    rect(window, x - 5., cy - 5., 10., 10., c.card, 5.);
                    rect(window, x - 3.5, cy - 3.5, 7., 7., c.balance, 3.5);
                }
            },
        )
        .w_full()
        .h(px(145.));
        row()
            .items_start()
            .gap_3()
            .child(scale)
            .child(col().flex_1().gap_1().child(plot).child(labels))
    }
}
