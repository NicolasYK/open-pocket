use super::*;
use chrono::Months;
use finance::brl;

fn savings_color(c: Colors, value: i64) -> u32 {
    match value.signum() {
        -1 => c.negative,
        0 => c.sub,
        _ if c.dark => c.income,
        _ => 0x106b51,
    }
}

pub(super) fn chart_dates(
    date: NaiveDate,
    end: NaiveDate,
    previous: NaiveDate,
    now: NaiveDate,
) -> (NaiveDate, NaiveDate) {
    let selected = if date == previous {
        now
    } else {
        finance::month_end(date, now)
    };
    let anchor = if end == previous { now } else { end };
    // O mês escolhido precisa continuar entre os seis pontos visíveis.
    let latest = selected
        .checked_add_months(Months::new(5))
        .map_or(now, |month| finance::month_end(month, now));
    (selected, anchor.clamp(selected, latest))
}

impl Pocket {
    pub(super) fn select_month(&mut self, month: NaiveDate, cx: &mut Context<Self>) {
        self.date = finance::month_end(month, self.clock);
        self.chart_end = self.date;
        self.form = None;
        self.sum = self.store.summary(self.date);
        self.shown = PAGE_SIZE;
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
                    .border_color(rgba(0))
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
                        .border_color(rgba(0))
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
                            s.select_month(month, cx);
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
            .border_color(rgb(c.control))
            .rounded(px(9.));
        for (step, id) in [(-1, "left"), (0, "year"), (1, "right")] {
            let target = year + step;
            if step == 0 {
                line = line.child(
                    button(id, year.to_string(), false, c, cx, |s, _, cx| {
                        s.report_point = None;
                        s.report_year = s.clock.year();
                        cx.notify()
                    })
                    .border_color(rgba(0))
                    .bg(rgb(c.card))
                    .w(px(76.))
                    .text_size(px(16.)),
                );
            } else if (1..=self.clock.year()).contains(&target) {
                line = line.child(
                    button(id, "", false, c, cx, move |s, _, cx| {
                        s.report_point = None;
                        s.report_year = target;
                        cx.notify()
                    })
                    .px_0()
                    .w(px(40.))
                    .bg(rgb(c.card))
                    .border_color(rgba(0))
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
    fn savings_chart(&self, rows: &[&finance::Report], c: Colors, cx: &mut Context<Self>) -> Div {
        let name = |date: NaiveDate| {
            if self.annual {
                date.year().to_string()
            } else {
                MONTHS[date.month0() as usize][..3].to_owned()
            }
        };
        let selected = rows
            .iter()
            .find(|r| self.report_point == Some(r.start))
            .copied()
            .unwrap_or(rows[0]);
        let high = rows.iter().map(|r| r.savings()).max().unwrap().max(0);
        let low = rows.iter().map(|r| r.savings()).min().unwrap().min(0);
        let span = (high as f64 - low as f64).max(1.);
        let top = if high == low {
            56.
        } else {
            (112. * high as f64 / span) as f32
        };
        let tick = |cents: i64, y: f32| {
            let value = brl(cents);
            let text = if cents.unsigned_abs() >= 100_000_000 {
                format!("R$ {:.1} mi", cents as f64 / 100_000_000.).replace('.', ",")
            } else if cents.unsigned_abs() >= 1_000_000 {
                format!("R$ {:.1} mil", cents as f64 / 100_000.).replace('.', ",")
            } else {
                value.trim_end_matches(",00").to_owned()
            };
            label(text, 12., c.sub).absolute().right(px(6.)).top(px(y))
        };
        let axis = div()
            .relative()
            .w(px(74.))
            .flex_none()
            .child(tick(0, top))
            .when(high > 0 && top > 16., |a| a.child(tick(high, 0.)))
            .when(low < 0 && top < 96., |a| a.child(tick(low, 112.)));
        let mut bars = row().items_start().child(axis);
        for r in rows.iter().rev() {
            let date = r.start;
            let savings = r.savings();
            let h = (112. * savings.unsigned_abs() as f64 / span) as f32;
            let active = selected.start == date;
            let bar = |color| {
                div()
                    .w(relative(0.48))
                    .max_w(px(52.))
                    .h(px(h.max(1.)))
                    .rounded(px(3.))
                    .bg(rgb(color))
            };
            let column =
                button(
                    ("saving", date.num_days_from_ce() as usize),
                    "",
                    false,
                    c,
                    cx,
                    move |s, _, cx| {
                        s.report_point = Some(date);
                        cx.notify()
                    },
                )
                .flex_1()
                .flex_col()
                .px_0()
                .py_1()
                .border_color(rgba(0))
                .when(active, |b| b.bg(rgb(c.wash)))
                .child(
                    col()
                        .items_center()
                        .justify_end()
                        .w_full()
                        .h(px(top))
                        .when(high > 0 && top > 16., |v| {
                            v.border_t_1().border_color(rgb(c.line))
                        })
                        .when(savings > 0, |d| d.child(bar(c.income))),
                )
                .child(div().relative().h(px(1.)).w_full().bg(rgb(c.control)).when(
                    savings == 0,
                    |v| {
                        v.child(
                            row()
                                .absolute()
                                .w_full()
                                .top(px(-3.))
                                .justify_center()
                                .child(div().size(px(7.)).rounded_full().bg(rgb(c.sub))),
                        )
                    },
                ))
                .child(
                    col()
                        .items_center()
                        .w_full()
                        .h(px(112. - top))
                        .when(low < 0 && top < 96., |v| {
                            v.border_b_1().border_color(rgb(c.line))
                        })
                        .when(savings < 0, |d| d.child(bar(c.expense))),
                )
                .child(
                    label(name(date), 14., if active { c.accent } else { c.sub })
                        .mt_2()
                        .when(active, |d| d.font_weight(FontWeight::BOLD).underline()),
                );
            bars = bars.child(column);
        }
        let partial = selected.start.year() == self.clock.year()
            && (self.annual || selected.start.month() == self.clock.month());
        let caption = if self.annual {
            name(selected.start)
        } else {
            MONTHS[selected.start.month0() as usize].to_owned()
        };
        let result = selected.savings();
        col()
            .gap_3()
            .py_3()
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        label(
                            if self.annual {
                                "Economia por ano"
                            } else {
                                "Economia por mês"
                            },
                            17.,
                            c.ink,
                        )
                        .font_weight(FontWeight::BOLD),
                    )
                    .child(div().flex_1())
                    .child(c.note(format!(
                        "{caption}{}",
                        if partial { " (parcial)" } else { "" }
                    )))
                    .child(
                        label(
                            format!("{}{}", if result > 0 { "+" } else { "" }, brl(result)),
                            17.,
                            savings_color(c, result),
                        )
                        .font_weight(FontWeight::BOLD),
                    ),
            )
            .child(bars)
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
                    s.report_point = None;
                    s.annual = false;
                    cx.notify()
                },
            ))
            .child(button("annual", "Anual", self.annual, c, cx, |s, _, cx| {
                s.report_point = None;
                s.annual = true;
                cx.notify()
            }))
            .child(div().flex_1());
        let title = if self.annual {
            "Resumo anual".to_string()
        } else {
            format!("Resumo de {year}")
        };
        let reports = if self.annual {
            &self.reports.yearly
        } else {
            &self.reports.monthly
        };
        let rows: Vec<_> = reports
            .iter()
            .filter(|r| self.annual || r.start.year() == year)
            .take(self.shown + 1)
            .collect();
        let mut block = c.panel().gap_1().child(tabs.child(c.title(title)));
        if rows.is_empty() {
            return block.child(c.note("Nenhum lançamento neste ano.").py_4());
        }
        let n = if self.annual {
            rows.len().min(8)
        } else {
            rows.len()
        };
        block = block.child(self.savings_chart(&rows[..n],c,cx))
            .when(n<rows.len(),|p|p.child(c.note("O gráfico mostra os oito anos mais recentes.")))
            .child(c.note("Economia é a diferença entre receitas e despesas. O saldo inclui períodos anteriores. Selecione uma barra para ver o valor.").py_2());
        let cell = |text: String, color| label(text, 15., color).flex_1().text_right();
        let mut head = row().child(c.note("Período").w(px(118.)));
        for h in ["Receitas", "Despesas", "Economia", "Saldo final"] {
            head = head.child(cell(h.into(), c.sub))
        }
        block = block.child(head);
        for (count, r) in rows.into_iter().enumerate() {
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
                                s.report_point = None;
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
                        cell(format!("{sign}{}", brl(savings)), savings_color(c, savings))
                            .font_weight(FontWeight::BOLD),
                    )
                    .child(cell(brl(r.balance), c.ink)),
            );
        }
        block
    }
    pub(super) fn chart(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let first = self.chart_end.with_day(1).unwrap();
        let offset = (self.clock.year() - first.year()) * 12 + self.clock.month() as i32
            - first.month() as i32;
        let mut series = Vec::new();
        let mut labels = row();
        let mut high = 0.;
        let mut low = 0.;
        let selected = self.date.with_day(1).unwrap();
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
            let active = month == selected;
            series.push((a, b, d, active));
            let anchor = self.chart_end;
            let mut text = MONTHS[month.month0() as usize][..3].to_owned();
            if month.month() == 1 && i != 5 {
                text.push_str(&month.format(" %y").to_string());
            }
            labels = labels.child(
                button(("tick", i as usize), text, false, c, cx, move |s, _, cx| {
                    if month.year() > 0 {
                        s.select_month(month, cx);
                        s.chart_end = anchor;
                    }
                })
                .flex_1()
                .min_h(px(24.))
                .border_color(rgba(0))
                .px_0()
                .when(active, |s| s.underline().font_weight(FontWeight::BOLD))
                .bg(rgb(if active { c.wash } else { c.card }))
                .text_color(rgb(if active { c.accent } else { c.sub })),
            );
        }
        if high == low {
            return row().h(px(155.)).justify_center().child(c.note(
                "Registre uma receita ou despesa para ver a evolução dos últimos seis meses.",
            ));
        }
        let mut scale = col().h(px(148.)).w(px(60.)).justify_between();
        let intervals = (high - low).min(4.) as usize;
        for i in 0..=intervals {
            let value = (high - (high - low) * i as f32 / intervals as f32) / 100.;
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
        let pending = self.pulse_pending.clone();
        let animate = c.interactive && !self.paused;
        let owner = cx.weak_entity();
        let plot = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                // Só agenda o próximo quadro durante a pintura de um gráfico visível.
                let running = animate
                    && window.is_window_active()
                    && bounds.intersects(&window.content_mask().bounds);
                if running && !pending.replace(true) {
                    cx.spawn(async move |cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(200))
                            .await;
                        pending.set(false);
                        let _ = owner.update(cx, |_, cx| cx.notify());
                    })
                    .detach();
                }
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
                for i in 0..=intervals {
                    rect(
                        window,
                        0.,
                        6. + (height - 12.) * i as f32 / intervals as f32,
                        width,
                        1.,
                        c.line,
                        0.,
                    )
                }
                rect(window, 0., y(0.), width, 1., c.control, 0.);
                let bw = (step * 0.17).min(26.);
                for (i, &(a, b, _, _)) in series.iter().enumerate() {
                    let x = (i as f32 + 0.5) * step;
                    for (left, v, color) in [(x - bw - 2., a, c.income), (x + 2., b, c.expense)] {
                        if v > 0. {
                            rect(window, left, y(v), bw, (y(0.) - y(v)).max(1.), color, 2.)
                        }
                    }
                }
                for (width, color) in [(6., c.card), (2.5, c.balance)] {
                    let mut line = PathBuilder::stroke(px(width));
                    for (i, &(_, _, balance, _)) in series.iter().enumerate() {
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
                for (i, &(_, _, balance, active)) in series.iter().enumerate() {
                    let x = (i as f32 + 0.5) * step;
                    let cy = y(balance);
                    if active {
                        let phase = if running {
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_millis()
                                % 2400
                        } else {
                            0
                        };
                        let radius =
                            7. + 1.8 * (phase as f32 * std::f32::consts::TAU / 2400.).sin();
                        rect(
                            window,
                            x - radius,
                            cy - radius,
                            radius * 2.,
                            radius * 2.,
                            c.balance,
                            radius,
                        );
                    }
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
            .child(
                col().child(scale).child(
                    button(
                        "pause",
                        if self.paused { "Animar" } else { "Pausar" },
                        false,
                        c,
                        cx,
                        |s, _, cx| {
                            s.paused = !s.paused;
                            cx.notify()
                        },
                    )
                    .min_h(px(24.))
                    .px_0()
                    .rounded(px(6.))
                    .text_size(px(13.))
                    .text_color(rgb(c.accent)),
                ),
            )
            .child(col().flex_1().gap_1().child(plot).child(labels))
    }
}

#[cfg(test)]
mod tests {
    use super::{NaiveDate, chart_dates};

    #[test]
    fn chart_keeps_the_selected_month_visible_after_clock_changes() {
        let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let selected = date(2023, 9, 30);
        let clock = date(2024, 2, 12);
        let later = date(2024, 9, 3);
        assert_eq!(
            chart_dates(selected, clock, clock, later),
            (selected, date(2024, 2, 29))
        );
        assert_eq!(chart_dates(clock, clock, clock, later), (later, later));

        let earlier = date(2023, 11, 7);
        assert_eq!(
            chart_dates(selected, date(2024, 1, 31), clock, earlier),
            (selected, earlier)
        );
        let before_selection = date(2023, 8, 10);
        assert_eq!(
            chart_dates(selected, clock, clock, before_selection),
            (before_selection, before_selection)
        );
    }
}
