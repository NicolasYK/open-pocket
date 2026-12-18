use super::*;
use finance::{Entry, brl};
use gpui_component::input::Input;
const RANK_COLORS: [u32; 5] = [0x168461, 0x495dbc, 0xcf6045, 0xa64791, 0x946917];

// Disabled GPUI inputs still participate in Tab navigation. Keep their values
// visible behind a dialog without mounting a focusable input.
fn page_input(state: &Entity<InputState>, c: Colors, cx: &App) -> AnyElement {
    if c.interactive {
        return Input::new(state).into_any_element();
    }
    div()
        .h(px(32.))
        .px_2()
        .flex()
        .items_center()
        .border_1()
        .border_color(rgb(c.line))
        .rounded_md()
        .child(div().truncate().child(state.read(cx).value()))
        .into_any_element()
}

impl Pocket {
    pub(super) fn reset_entries(&mut self, receipts: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.receipts = receipts;
        self.grouped = false;
        self.shown = 50;
        if !self.search.read(cx).value().is_empty() {
            self.search
                .update(cx, |input, cx| input.set_value("", w, cx));
        }
    }

    pub(super) fn category_name(&self, id: Option<u64>) -> &str {
        self.store
            .data()
            .categories
            .iter()
            .find(|v| Some(v.id) == id)
            .map(|v| v.name.as_str())
            .unwrap_or("Receita")
    }
    fn expense_icon(&self, e: &Entry) -> &'static str {
        if let Some(symbol) = self.selected_symbol(e.category) {
            return symbol;
        }
        let text = e.name.to_lowercase();
        if text.contains("café") || text.contains("cafe") {
            return "coffee";
        }
        if text.contains("internet") || text.contains("wi-fi") {
            return "wifi";
        }
        if text.contains("mercado") || text.contains("feira") {
            return "basket";
        }
        self.category_icon(e.category)
    }
    pub(super) fn selected_symbol(&self, id: Option<u64>) -> Option<&'static str> {
        let name = self
            .store
            .data()
            .categories
            .iter()
            .find(|cat| Some(cat.id) == id)?
            .icon
            .as_deref()?;
        finance::CATEGORY_ICONS.into_iter().find(|&v| v == name)
    }
    pub(super) fn category_icon(&self, id: Option<u64>) -> &'static str {
        if let Some(symbol) = self.selected_symbol(id) {
            return symbol;
        }
        match id {
            Some(1) => "house",
            Some(2) => "meal",
            Some(3) => "transit",
            Some(4) => "health",
            Some(5) => "leisure",
            None => "income",
            _ => "other",
        }
    }
    fn tint(id: Option<u64>, c: Colors) -> u32 {
        let colors = if c.card == Colors::new(true).card {
            [0x56bf98, 0x96a6ff, 0xf29072, 0xdb90cc, 0xdbb256]
        } else {
            RANK_COLORS
        };
        match id {
            Some(n @ 1..=5) => colors[n as usize - 1],
            Some(_) => c.sub,
            None => c.accent,
        }
    }
    fn expense_row(&self, e: &Entry, c: Colors, remove: bool, cx: &mut Context<Self>) -> Div {
        let id = e.id;
        let tint = Self::tint(e.category, c);
        let mut r = row()
            .min_h(px(54.))
            .gap(px(12.))
            .border_b_1()
            .border_color(rgb(c.line))
            .child(
                row()
                    .size(px(34.))
                    .flex_none()
                    .justify_center()
                    .rounded(px(10.))
                    .bg(rgba(tint << 8 | 25))
                    .child(icon(self.expense_icon(e), 20., tint)),
            )
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        label(e.name.clone(), 15., c.ink)
                            .font_weight(FontWeight::BOLD)
                            .truncate(),
                    )
                    .child(label(self.category_name(e.category).to_owned(), 13., c.sub).truncate()),
            )
            .child(c.note(format!(
                "{} de {}.",
                e.date.format("%d"),
                MONTHS[e.date.month0() as usize][..3].to_lowercase()
            )))
            .child(
                label(brl(e.amount), 15., c.ink)
                    .min_w(px(104.))
                    .text_right()
                    .font_weight(FontWeight::BOLD),
            );
        if remove {
            r = r.child(
                button(
                    ("delete", id as usize),
                    "",
                    false,
                    c,
                    cx,
                    move |s, w, cx| s.edit(Form::Delete(id, false), w, cx),
                )
                .px_0()
                .w(px(36.))
                .border_0()
                .bg(rgb(c.card))
                .child(icon("trash", 17., c.sub)),
            );
        }
        r
    }
    fn ranks(&self, c: Colors, limit: usize) -> Div {
        let mut block = col().pt(px(5.)).gap(px(20.));
        if self.sum.expenses == 0 {
            return block.child(c.note("Os percentuais aparecem após a primeira despesa do mês."));
        }
        for (cat, total) in self
            .sum
            .categories
            .iter()
            .filter(|(_, n)| *n > 0)
            .take(limit)
        {
            let share = *total as f32 / self.sum.expenses as f32;
            block = block.child(
                col()
                    .gap(px(6.))
                    .child(
                        row()
                            .justify_between()
                            .child(label(cat.name.clone(), 15., c.ink))
                            .child(
                                label(
                                    format!("{:.0}%    {}", share * 100., brl(*total)),
                                    14.,
                                    c.ink,
                                )
                                .font_weight(FontWeight::BOLD),
                            ),
                    )
                    .child(bar(share, Self::tint(Some(cat.id), c), c.line, 6.)),
            );
        }
        block
    }
    pub(super) fn home(&self, c: Colors, w: &Window, cx: &mut Context<Self>) -> Div {
        let narrow = w.viewport_size().width < px(1040.);
        let metric = |name: &'static str, amount: i64, color, main| {
            let n = if narrow || brl(amount).len() > 18 {
                20.
            } else if main {
                37.
            } else {
                26.
            };
            col()
                .flex_1()
                .gap_1()
                .when(!main, |d| d.border_l_1().border_color(rgb(c.line)).pl_4())
                .child(
                    row()
                        .gap_2()
                        .child(
                            div()
                                .size(px(10.))
                                .bg(rgb(color))
                                .when(main, |d| d.rounded_full()),
                        )
                        .child(c.note(name)),
                )
                .child(label(brl(amount), n, c.ink).font_weight(FontWeight::BOLD))
        };
        let hero = c
            .panel()
            .child(
                row()
                    .items_start()
                    .gap_2()
                    .child(metric("Saldo acumulado", self.sum.balance, c.balance, true))
                    .child(metric("Receitas", self.sum.income, c.income, false))
                    .child(metric("Despesas", self.sum.expenses, c.expense, false)),
            )
            .child(self.chart(c, cx));
        let mut last = c.panel().flex_1().gap_0().child(
            row()
                .justify_between()
                .child(c.title("Últimas despesas"))
                .child(
                    button("all", "Ver todas   ›", false, c, cx, |s, w, cx| {
                        s.reset_entries(false, w, cx);
                        s.go(Page::Expenses, cx)
                    })
                    .bg(rgb(c.card))
                    .border_0(),
                ),
        );
        if self.sum.latest.is_empty() {
            last = last.child(
                c.note("Sua primeira despesa aparecerá aqui. Use “Nova despesa” para registrá-la.")
                    .py_4(),
            );
        } else {
            last = last.children(
                self.sum
                    .latest
                    .iter()
                    .map(|e| self.expense_row(e, c, false, cx)),
            );
        }
        let ranks = c
            .panel()
            .flex_1()
            .child(
                row()
                    .justify_between()
                    .child(c.title("Gastos por categoria"))
                    .child(
                        button("all-cat", "Ver todas   ›", false, c, cx, |s, _, cx| {
                            s.go(Page::Categories, cx)
                        })
                        .border_0()
                        .bg(rgb(c.card)),
                    ),
            )
            .child(self.ranks(c, 5));
        let lower = if narrow {
            col()
        } else {
            div().flex().flex_row()
        };
        col().gap(px(18.)).child(hero).child(
            lower
                .gap(px(18.))
                .child(last.when(!narrow, |s| s.flex_grow().flex_basis(relative(0.56))))
                .child(ranks.when(!narrow, |s| s.flex_basis(relative(0.44)))),
        )
    }
    pub(super) fn expenses(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut panel =
            c.panel()
                .gap_1()
                .child(
                    row()
                        .justify_between()
                        .mb_2()
                        .child(c.title("Lançamentos"))
                        .child(c.title(brl(if self.receipts {
                            self.sum.income
                        } else {
                            self.sum.expenses
                        }))),
                )
                .child(
                    row()
                        .gap_2()
                        .flex_wrap()
                        .child(button(
                            "chronological",
                            "Por data",
                            !self.grouped && !self.receipts,
                            c,
                            cx,
                            |s, _, cx| {
                                s.receipts = false;
                                s.grouped = false;
                                cx.notify()
                            },
                        ))
                        .child(button(
                            "grouped",
                            "Por categoria",
                            self.grouped && !self.receipts,
                            c,
                            cx,
                            |s, _, cx| {
                                s.receipts = false;
                                s.grouped = true;
                                cx.notify()
                            },
                        ))
                        .child(button(
                            "receipts",
                            "Receitas",
                            self.receipts,
                            c,
                            cx,
                            |s, _, cx| {
                                s.receipts = true;
                                cx.notify()
                            },
                        ))
                        .child(div().flex_1().min_w(px(150.)).child(page_input(
                            &self.search,
                            c,
                            cx,
                        )))
                        .child(button(
                            "income",
                            "Registrar receita",
                            false,
                            c,
                            cx,
                            |s, w, cx| s.edit(Form::Income, w, cx),
                        )),
                );
        let query = self.search.read(cx).value().to_lowercase();
        let mut entries: Vec<_> = if self.receipts {
            self.store
                .data()
                .entries
                .iter()
                .filter(|e| {
                    e.category.is_none()
                        && e.date <= self.date
                        && e.date >= self.date.with_day(1).unwrap()
                })
                .collect()
        } else {
            self.sum.recent.iter().collect()
        };
        if self.receipts {
            entries.sort_by_key(|e| std::cmp::Reverse((e.date, e.id)))
        }
        if !query.is_empty() {
            entries.retain(|e| {
                e.name.to_lowercase().contains(&query)
                    || self
                        .category_name(e.category)
                        .to_lowercase()
                        .contains(&query)
            });
        }
        if entries.is_empty() {
            return panel
                .child(c.note("Nenhum lançamento encontrado neste mês para esta seleção."));
        }
        let more = entries.len() > self.shown;
        if self.grouped && !self.receipts {
            let mut groups = std::collections::HashMap::<u64, Vec<&Entry>>::new();
            for e in entries {
                groups.entry(e.category.unwrap()).or_default().push(e);
            }
            let mut remaining = self.shown;
            for (cat, _) in &self.sum.categories {
                if remaining == 0 {
                    break;
                }
                if let Some(items) = groups.get(&cat.id) {
                    let total: i64 = items.iter().map(|e| e.amount).sum();
                    panel = panel
                        .child(c.title(format!("{}    {}", cat.name, brl(total))).mt_3())
                        .children(
                            items
                                .iter()
                                .take(remaining)
                                .map(|e| self.expense_row(e, c, true, cx)),
                        );
                    remaining = remaining.saturating_sub(items.len());
                }
            }
        } else {
            panel = panel.children(
                entries
                    .into_iter()
                    .take(self.shown)
                    .map(|e| self.expense_row(e, c, true, cx)),
            );
        }
        if more {
            panel = panel.child(button("more", "Mostrar mais", false, c, cx, |s, _, cx| {
                s.shown += 50;
                cx.notify()
            }));
        }
        panel
    }
    pub(super) fn categories(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut all = c
            .panel()
            .gap_2()
            .child(c.title("Categorias de despesas"))
            .child(c.note(
            "As categorias estão em ordem de gasto. Os cinco maiores valores aparecem em negrito.",
        ));
        for (index, (cat, total)) in self.sum.categories.iter().enumerate() {
            let id = cat.id;
            let tint = Self::tint(Some(id), c);
            let share = *total as f32 / self.sum.expenses.max(1) as f32;
            all = all.child(
                row()
                    .min_h(px(56.))
                    .gap_3()
                    .border_t_1()
                    .border_color(rgb(c.line))
                    .child(
                        row()
                            .size(px(34.))
                            .rounded_md()
                            .bg(rgba(tint << 8 | 25))
                            .justify_center()
                            .child(icon(self.category_icon(Some(id)), 19., tint)),
                    )
                    .child(
                        label(cat.name.clone(), 16., c.ink)
                            .flex_1()
                            .font_weight(FontWeight::BOLD)
                            .truncate(),
                    )
                    .child(div().w(relative(0.2)).child(bar(share, tint, c.line, 5.)))
                    .child(
                        c.note(format!("{:.1}%", share * 100.).replace('.', ","))
                            .w(px(52.))
                            .text_right(),
                    )
                    .child(
                        label(brl(*total), 15., c.ink)
                            .min_w(px(104.))
                            .text_right()
                            .when(index < 5, |s| s.font_weight(FontWeight::BOLD)),
                    )
                    .child(
                        button(
                            ("rename", id as usize),
                            "",
                            false,
                            c,
                            cx,
                            move |s, w, cx| s.edit(Form::Rename(id), w, cx),
                        )
                        .px_0()
                        .w(px(32.))
                        .bg(rgb(c.card))
                        .border_0()
                        .child(icon("edit", 17., c.sub)),
                    ),
            );
        }
        all
    }
    pub(super) fn plans(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut plans = c.panel().child(c.title("Despesas recorrentes e parcelas"));
        let mut ranking = std::collections::BTreeMap::<u64, i128>::new();
        for plan in &self.store.data().plans {
            let id = plan.id;
            let (info, amount) = match plan.installments {
                Some(n) => {
                    let count = i128::from(n);
                    (
                        format!("{} de {} parcelas lançadas", plan.posted, n),
                        (i128::from(plan.amount) + count / 2) / count,
                    )
                }
                None => ("Recorrência mensal".into(), i128::from(plan.amount)),
            };
            if plan.installments.is_none_or(|n| plan.posted < n) {
                *ranking.entry(plan.category).or_default() += amount;
            }
            plans = plans.child(
                row()
                    .gap_3()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .pb_3()
                    .child(
                        col()
                            .flex_1()
                            .child(label(plan.name.clone(), 16., c.ink))
                            .child(c.note(format!(
                                "{} · {} · início em {}",
                                self.category_name(Some(plan.category)),
                                info,
                                plan.first.format("%d/%m/%Y")
                            ))),
                    )
                    .child(label(brl(plan.amount), 16., c.ink))
                    .child(
                        button(
                            ("end", id as usize),
                            "Encerrar",
                            false,
                            c,
                            cx,
                            move |s, w, cx| s.edit(Form::Delete(id, true), w, cx),
                        )
                        .bg(rgb(c.card))
                        .border_0()
                        .text_color(rgb(c.sub)),
                    ),
            );
        }
        if self.store.data().plans.is_empty() {
            plans = plans.child(c.note(
                "Cadastre um aluguel, assinatura ou compra parcelada em “Novo compromisso”.",
            ));
        }
        let mut sorted: Vec<_> = ranking.into_iter().collect();
        sorted.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
        let mut rank=c.panel().child(c.title("Maiores compromissos por categoria")).child(c.note("Valor mensal dos compromissos ativos. Para compras parceladas, considera a parcela média."));
        for (id, amount) in sorted.into_iter().take(5) {
            rank = rank.child(
                row()
                    .justify_between()
                    .child(self.category_name(Some(id)).to_owned())
                    .child(brl(amount)),
            );
        }
        col().gap_5().child(plans).child(rank)
    }
    pub(super) fn settings(&self, c: Colors, w: &Window, cx: &mut Context<Self>) -> Div {
        let field = |i: usize, cx: &App| {
            let amount = i != 1;
            let box_view = div().w(px(if amount { 220. } else { 60. }));
            if !c.interactive {
                return box_view.child(page_input(&self.prefs[i], c, cx));
            }
            box_view.child(
                Input::new(&self.prefs[i])
                    .min_h(px(40.))
                    .rounded(px(8.))
                    .text_size(px(16.))
                    .when(!amount, |input| input.px(px(14.)))
                    .when(amount, |input| {
                        // GPUI lays out single-line editing from the left. Reserve only the unused space before the amount.
                        let text = self.prefs[i].read(cx).value();
                        let run = w.text_style().to_run(text.len());
                        let width = w
                            .text_system()
                            .shape_line(text, px(16.), &[run], None)
                            .width;
                        input.prefix(
                            div().w((px(184.) - width).max(px(32.))).child(
                                c.note("R$")
                                    .w(px(30.))
                                    .border_r_1()
                                    .border_color(rgb(c.line)),
                            ),
                        )
                    }),
            )
        };
        let pref = |name: &'static str| {
            row()
                .flex_wrap()
                .justify_between()
                .min_h(px(68.))
                .gap_2()
                .border_b_1()
                .border_color(rgb(c.line))
                .child(label(name, 16., c.ink))
        };
        let segment = || {
            row()
                .bg(rgb(c.card))
                .rounded(px(9.))
                .border_1()
                .border_color(rgb(c.control))
        };
        let mut theme = segment();
        for t in [Theme::Light, Theme::System, Theme::Dark] {
            let name = editor::theme_name(&t);
            theme = theme.child(
                button(name, name, self.theme == t, c, cx, move |s, _, cx| {
                    s.theme = t;
                    cx.notify()
                })
                .border_0()
                .px_2()
                .min_w(px(72.)),
            );
        }
        let timing = segment()
            .child(
                button("day", "Dia", !self.last_day, c, cx, |s, _, cx| {
                    s.last_day = false;
                    cx.notify()
                })
                .border_0(),
            )
            .child(
                button(
                    "end",
                    "Último dia do mês",
                    self.last_day,
                    c,
                    cx,
                    |s, _, cx| {
                        s.last_day = true;
                        cx.notify()
                    },
                )
                .border_0(),
            );
        let prefs = c
            .panel()
            .gap_0()
            .child(c.title("Preferências"))
            .child(pref("Renda mensal líquida").child(field(0, cx)))
            .child(
                pref("Recebimento").child(
                    row()
                        .gap_2()
                        .child(timing)
                        .when(!self.last_day, |r| r.child(field(1, cx))),
                ),
            )
            .child(pref("Reserva de emergência").child(field(2, cx)))
            .child(pref("Aparência").child(theme))
            .child(row().mt_4().justify_end().child(button(
                "save-settings",
                "Salvar preferências",
                true,
                c,
                cx,
                |s, w, cx| s.save_settings(w, cx),
            )));
        let mut backups=c.panel().child(c.title("Backup dos dados")).child(c.note("Exporte uma cópia na pasta do aplicativo. Para restaurar uma cópia de outro dispositivo, coloque o arquivo de backup nessa mesma pasta."))
            .child(row().gap_2().child(button("export","",true,c,cx,|s,_,cx|{s.notice=match s.store.export_backup(){Ok(path)=>format!("Backup salvo em {}",path.display()),Err(e)=>e};s.reload_backups();cx.notify()}).gap_2().child(icon("download",17.,c.card)).child("Exportar backup"))
                .child(button("scan","Atualizar lista",false,c,cx,|s,_,cx|{s.reload_backups();cx.notify()})));
        for (i, path) in self.backups.iter().enumerate() {
            let path = path.clone();
            backups = backups.child(
                row()
                    .gap_3()
                    .child(
                        c.note(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                        )
                        .flex_1(),
                    )
                    .child(button(
                        ("restore", i),
                        "Importar",
                        false,
                        c,
                        cx,
                        move |s, w, cx| s.edit(Form::Restore(path.clone()), w, cx),
                    )),
            );
        }
        col().gap_5().child(prefs).child(backups)
    }
    pub(super) fn about(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        c.panel().max_w(px(720.)).child(brand(52.)).child(c.title(format!("Open Pocket {VERSION}"))).child(c.note("Gerencie despesas, renda e compromissos mensais no seu computador. Seus registros ficam na pasta do executável."))
            .child(row().gap_2().flex_wrap().child(button("check",if self.checking{"Verificando…"}else{"Verificar atualização"},true,c,cx,|s,_,cx|s.check_update(cx)))
            .child(button("releases","Abrir releases",false,c,cx,|_,_,cx|cx.open_url(RELEASES)))
            .child(button("tutorial","Rever tutorial",false,c,cx,|s,w,cx|s.edit(Form::Tutorial(0),w,cx)))
            .child(button("license","Licenças",false,c,cx,|s,_,cx|{s.show_license=!s.show_license;cx.notify()})))
            .when(self.show_license,|p|p.child(c.note(include_str!("../LICENSE"))).child(c.note(include_str!("../assets/fonts/LICENSE.md"))).child(c.note(include_str!("../assets/LICENSE-xkbcommon"))).child(c.note(include_str!("../assets/LICENSE-xcb"))))
    }
    fn check_update(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.notice.clear();
        cx.notify();
        cx.spawn(async move |weak,cx|{
            let result=cx.background_executor().spawn(async {
                let agent:ureq::Agent=ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(12))).build().into();
                let mut response=agent.get("https://api.github.com/repos/NicolasYK/open-pocket/releases/latest").header("User-Agent","Open-Pocket").call().map_err(|e|e.to_string())?;
                let body=response.body_mut().read_to_string().map_err(|e|e.to_string())?;
                let json:serde_json::Value=serde_json::from_str(&body).map_err(|e|e.to_string())?;
                let tag=json["tag_name"].as_str().ok_or("Versão ausente")?;
                let v=semver::Version::parse(tag.trim_start_matches('v')).map_err(|e|e.to_string())?;
                Ok::<_,String>(if v>semver::Version::parse(VERSION).unwrap(){format!("A versão {v} está disponível em “Abrir releases”.")}else{"Você está usando a versão atual.".into()})
            }).await;
            let _ = weak.update(cx, |s, cx| {
                s.checking = false;
                if s.page == Page::About && s.form.is_none() && s.notice.is_empty() {
                    s.notice = result.unwrap_or_else(|_| {
                        "Não foi possível consultar a última release. Verifique a conexão ou abra a página de releases.".into()
                    });
                }
                cx.notify();
            });
        }).detach();
    }
    pub(super) fn notes(&self, c: Colors) -> Div {
        col().max_w(px(720.)).gap_4().child(c.panel().child(c.title(format!("Versão {VERSION}"))).child(c.note("Em desenvolvimento")).child(c.title("Novidades")).child("Escolha ícones e transfira despesas e compromissos ao remover categorias.").child(c.title("Melhorias")).child("Tutorial em seis passos com exemplos, novo seletor de mês e preferências reorganizadas.").child(c.title("Correções")).child("Os ícones automáticos são preservados ao renomear categorias antigas.")).child(c.panel().child(c.title("Versão 0.2.0")).child(c.note("15 de dezembro de 2026")).child(c.title("Novidades")).child("Calendário, gráfico de seis meses e relatórios mensais e anuais.").child(c.title("Melhorias")).child("Nova identidade visual e temas com maior contraste.").child(c.title("Qualidade de vida")).child("Busca de lançamentos, consulta de receitas e preferências na mesma tela.").child(c.title("Correções")).child("Confirmação de vencimentos anteriores e proteção contra valores fora do limite.")).child(c.panel().child(c.title("Versão 0.1.0")).child(c.note("12 de dezembro de 2026")).child(c.title("Novidades")).child("Visão geral, despesas por categoria, renda automática e compras parceladas.").child(c.title("Qualidade de vida")).child("Tutorial ilustrado, temas claro e escuro e backup portátil.").child(c.title("Correções")).child("Cálculo de saldo por data, histórico entre meses e alinhamento dos cartões da visão geral."))
    }
}
