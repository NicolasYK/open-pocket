use super::*;
use finance::{Entry, brl};
const RANK_COLORS: [u32; 5] = [0x287866, 0x558d85, 0xb97f41, 0x796da3, 0x957475];

impl Pocket {
    fn category_name(&self, id: Option<u64>) -> &str {
        self.store
            .data()
            .categories
            .iter()
            .find(|v| Some(v.id) == id)
            .map(|v| v.name.as_str())
            .unwrap_or("Receita")
    }
    fn expense_icon(&self, e: &Entry) -> &'static str {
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
        match self.category_name(e.category) {
            "Alimentação" => "meal",
            "Moradia" => "home",
            "Transporte" => "transit",
            "Saúde" => "health",
            "Lazer" => "leisure",
            _ => "expenses",
        }
    }
    fn expense_row(&self, e: &Entry, c: Colors, remove: bool, cx: &mut Context<Self>) -> Div {
        let id = e.id;
        let mut r = row()
            .min_h(px(60.))
            .gap(px(12.))
            .border_b_1()
            .border_color(rgb(c.line))
            .child(
                row()
                    .size(px(38.))
                    .flex_none()
                    .justify_center()
                    .rounded(px(10.))
                    .bg(rgb(c.wash))
                    .child(icon(self.expense_icon(e), 20., c.accent)),
            )
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(label(e.name.clone(), 15., c.ink).truncate())
                    .child(
                        label(
                            format!(
                                "{} · {}",
                                format!(
                                    "{} {}",
                                    e.date.format("%d"),
                                    [
                                        "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago",
                                        "set", "out", "nov", "dez"
                                    ][e.date.month0() as usize]
                                ),
                                self.category_name(e.category)
                            ),
                            13.,
                            c.sub,
                        )
                        .truncate(),
                    ),
            )
            .child(label(brl(e.amount), 15., c.ink).font_weight(FontWeight::SEMIBOLD));
        if remove {
            r = r.child(button(
                ("delete", id as usize),
                "Excluir",
                false,
                c,
                cx,
                move |s, w, cx| s.edit(Form::Delete(id, false), w, cx),
            ));
        }
        r
    }
    fn ranks(&self, c: Colors, limit: usize) -> Div {
        let mut block = col().pt(px(5.)).gap(px(27.));
        if self.sum.expenses == 0 {
            return block.child(c.note("Os percentuais aparecem após a primeira despesa do mês."));
        }
        for (i, (cat, total)) in self
            .sum
            .categories
            .iter()
            .filter(|(_, n)| *n > 0)
            .take(limit)
            .enumerate()
        {
            let share = *total as f32 / self.sum.expenses as f32;
            block = block.child(
                col()
                    .gap(px(6.))
                    .child(
                        row()
                            .justify_between()
                            .child(label(cat.name.clone(), 15., c.ink))
                            .child(c.note(format!("{:.0}%", share * 100.))),
                    )
                    .child(bar(share, RANK_COLORS[i % 5], c.wash, 6.)),
            );
        }
        block
    }
    pub(super) fn home(&self, c: Colors, w: &Window, cx: &mut Context<Self>) -> Div {
        let narrow = w.viewport_size().width < px(1040.);
        let spent = self.sum.expenses as f64;
        let available = (self.sum.balance as f64) + spent;
        let used = if available > 0. {
            (spent / available) as f32
        } else if spent > 0. {
            1.
        } else {
            0.
        };
        let usage = if self.sum.balance < 0 {
            if available > 0. {
                format!(
                    "{:.0}% utilizado · déficit de {}",
                    used * 100.,
                    brl(-(self.sum.balance as i128))
                )
            } else {
                format!(
                    "Sem saldo disponível · déficit de {}",
                    brl(-(self.sum.balance as i128))
                )
            }
        } else {
            format!("{:.0}% do montante utilizado no mês", used * 100.)
        };
        let key = |title: &str, value: i64, color: u32| {
            row()
                .flex_1()
                .gap(px(10.))
                .child(div().size(px(10.)).rounded_sm().bg(rgb(color)))
                .child(c.note(title.to_owned()))
                .child(label(brl(value), 16., c.ink).font_weight(FontWeight::BOLD))
        };
        let hero = c
            .panel()
            .min_h(px(226.))
            .justify_between()
            .gap(px(10.))
            .child(label("Saldo acumulado", 16., c.sub))
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .items_end()
                    .child(label(brl(self.sum.balance), 52., c.ink).font_weight(FontWeight::BOLD))
                    .child(c.note(usage)),
            )
            .child(bar(used, 0xc78056, 0xb5d7c7, 12.))
            .child(
                row()
                    .flex_wrap()
                    .gap_4()
                    .mt_2()
                    .child(key("Despesas do mês", self.sum.expenses, 0xc78056))
                    .child(key("Receita do mês", self.sum.income, 0xb5d7c7)),
            );
        let mut last = c.panel().flex_1().gap_0().child(
            row()
                .justify_between()
                .child(c.title("Últimas despesas"))
                .child(
                    button("all", "Ver todas", false, c, cx, |s, _, cx| {
                        s.go(Page::Expenses, cx)
                    })
                    .bg(rgb(c.card)),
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
            .child(c.title("Gastos por categoria"))
            .child(self.ranks(c, 5));
        let lower = if narrow {
            col()
        } else {
            div().flex().flex_row()
        };
        col().gap(px(24.)).child(hero).child(
            lower
                .gap(px(18.))
                .child(last.when(!narrow, |s| s.flex_grow().flex_basis(relative(0.58))))
                .child(ranks.when(!narrow, |s| s.flex_basis(relative(0.42)))),
        )
    }
    pub(super) fn expenses(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut panel = c.panel().child(
            row()
                .gap_2()
                .flex_wrap()
                .child(button(
                    "chronological",
                    "Por data",
                    !self.grouped,
                    c,
                    cx,
                    |s, _, cx| {
                        s.grouped = false;
                        cx.notify()
                    },
                ))
                .child(button(
                    "grouped",
                    "Por categoria",
                    self.grouped,
                    c,
                    cx,
                    |s, _, cx| {
                        s.grouped = true;
                        cx.notify()
                    },
                ))
                .child(div().flex_1())
                .child(button(
                    "income",
                    "Registrar receita",
                    false,
                    c,
                    cx,
                    |s, w, cx| s.edit(Form::Income, w, cx),
                )),
        );
        if self.sum.recent.is_empty() {
            return panel.child(c.note("Nenhuma despesa registrada neste mês."));
        }
        let more;
        if self.grouped {
            let mut groups = std::collections::HashMap::<u64, Vec<&Entry>>::new();
            for entry in &self.sum.recent {
                let list = groups
                    .entry(entry.category.expect("expense category"))
                    .or_default();
                if list.len() <= self.shown {
                    list.push(entry);
                }
            }
            more = groups.values().any(|rows| rows.len() > self.shown);
            for (cat, total) in &self.sum.categories {
                let Some(entries) = groups.get(&cat.id) else {
                    continue;
                };
                panel = panel
                    .child(c.title(format!("{}   {}", cat.name, brl(*total))))
                    .children(
                        entries
                            .iter()
                            .take(self.shown)
                            .map(|e| self.expense_row(e, c, true, cx)),
                    );
            }
        } else {
            more = self.sum.recent.len() > self.shown;
            panel = panel.children(
                self.sum
                    .recent
                    .iter()
                    .take(self.shown)
                    .map(|e| self.expense_row(e, c, true, cx)),
            );
        }
        if more {
            panel = panel.child(button(
                "more",
                "Mostrar mais despesas",
                false,
                c,
                cx,
                |s, _, cx| {
                    s.shown += 50;
                    cx.notify()
                },
            ));
        }
        panel
    }
    pub(super) fn categories(&self, c: Colors) -> Div {
        let mut all = c.panel().child(c.title("Todas as categorias"));
        for (cat, total) in &self.sum.categories {
            let pct = if self.sum.expenses > 0 {
                100. * (*total as f64) / self.sum.expenses as f64
            } else {
                0.
            };
            all = all.child(
                row()
                    .gap_3()
                    .border_b_1()
                    .border_color(rgb(c.line))
                    .pb_2()
                    .child(icon("category", 18., c.accent))
                    .child(div().flex_1().child(cat.name.clone()))
                    .child(c.note(format!("{pct:.1}%").replace('.', ",")))
                    .child(label(brl(*total), 15., c.ink)),
            );
        }
        col()
            .gap_5()
            .child(
                c.panel()
                    .child(c.title("As cinco maiores do mês"))
                    .child(self.ranks(c, 5)),
            )
            .child(all)
    }
    pub(super) fn plans(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut plans = c.panel().child(c.title("Despesas recorrentes e parcelas"));
        let mut ranking = std::collections::BTreeMap::<u64, i128>::new();
        for plan in &self.store.data().plans {
            let id = plan.id;
            let (info, amount) = match plan.installments {
                Some(n) => (
                    format!("{} de {} parcelas lançadas", plan.posted, n),
                    plan.amount / i64::from(n),
                ),
                None => ("Recorrência mensal".into(), plan.amount),
            };
            if plan.installments.is_none_or(|n| plan.posted < n) {
                *ranking.entry(plan.category).or_default() += i128::from(amount);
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
                    .child(button(
                        ("end", id as usize),
                        "Encerrar",
                        false,
                        c,
                        cx,
                        move |s, w, cx| s.edit(Form::Delete(id, true), w, cx),
                    )),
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
    pub(super) fn settings(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let s = &self.store.data().settings;
        let detail = |k: &str, v: String| {
            row()
                .justify_between()
                .gap_3()
                .child(c.note(k.to_owned()))
                .child(label(v, 16., c.ink))
        };
        let mut backups=c.panel().child(c.title("Backup dos dados")).child(c.note("Exporte uma cópia na pasta do aplicativo. Para restaurar uma cópia de outro dispositivo, coloque o arquivo de backup nessa mesma pasta."))
            .child(row().gap_2().child(button("export","Exportar backup",true,c,cx,|s,_,cx|{s.notice=match s.store.export_backup(){Ok(path)=>format!("Backup salvo em {}",path.display()),Err(e)=>e};s.reload_backups();cx.notify()}))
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
        col()
            .gap_5()
            .child(
                c.panel()
                    .child(
                        row()
                            .justify_between()
                            .child(c.title("Preferências"))
                            .child(button(
                                "preferences",
                                "Editar preferências",
                                false,
                                c,
                                cx,
                                |s, w, cx| s.edit(Form::Settings, w, cx),
                            )),
                    )
                    .child(detail("Renda mensal líquida", brl(s.income)))
                    .child(detail(
                        "Dia da renda",
                        if s.pay_day == 0 {
                            "Último dia do mês".into()
                        } else {
                            format!("Dia {}", s.pay_day)
                        },
                    ))
                    .child(detail("Reserva de emergência", brl(s.reserve)))
                    .child(detail("Tema", super::editor::theme_name(&s.theme).into())),
            )
            .child(backups)
    }
    pub(super) fn about(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        c.panel().child(icon("pocket",48.,c.accent)).child(c.title(format!("Open Pocket {VERSION}"))).child(c.note("Gerencie despesas, renda e compromissos mensais no seu computador. Seus registros ficam na pasta do executável."))
            .child(row().gap_2().flex_wrap().child(button("check",if self.checking{"Verificando…"}else{"Verificar atualização"},true,c,cx,|s,_,cx|s.check_update(cx)))
            .child(button("releases","Abrir releases",false,c,cx,|_,_,cx|cx.open_url(RELEASES)))
            .child(button("tutorial","Rever tutorial",false,c,cx,|s,w,cx|s.edit(Form::Tutorial(0),w,cx)))
            .child(button("license","Licenças",false,c,cx,|s,_,cx|{s.show_license=!s.show_license;cx.notify()})))
            .when(self.show_license,|p|p.child(c.note(include_str!("../LICENSE"))).child(c.note(include_str!("../assets/fonts/LICENSE.md"))))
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
            let _=weak.update(cx,|s,cx|{s.checking=false;s.notice=result.unwrap_or_else(|_|"Não foi possível consultar a última release. Verifique a conexão ou abra a página de releases.".into());cx.notify();});
        }).detach();
    }
    pub(super) fn notes(&self, c: Colors) -> Div {
        c.panel().child(c.title(format!("Versão {VERSION}"))).child(c.note("12 de dezembro de 2026")).child(c.title("Novidades")).child("Visão geral, despesas por categoria, renda automática e compras parceladas.").child(c.title("Qualidade de vida")).child("Tutorial ilustrado, temas claro e escuro e backup portátil.").child(c.title("Correções")).child("Cálculo de saldo por data, histórico entre meses e alinhamento dos cartões da visão geral.")
    }
}
