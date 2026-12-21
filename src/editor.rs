use super::*;
use finance::{Settings, parse_brl};
use gpui_component::{ThemeMode, input::Input};

pub fn theme_name(t: &Theme) -> &'static str {
    match t {
        Theme::Light => "Claro",
        Theme::Dark => "Escuro",
        Theme::System => "Sistema",
    }
}
pub fn apply_theme(t: &Theme, w: &mut Window, cx: &mut App) {
    match t {
        Theme::System => gpui_component::Theme::sync_system_appearance(Some(w), cx),
        Theme::Light => gpui_component::Theme::change(ThemeMode::Light, Some(w), cx),
        Theme::Dark => gpui_component::Theme::change(ThemeMode::Dark, Some(w), cx),
    }
    let theme = gpui_component::Theme::global_mut(cx);
    theme.colors.input = rgb(0x75808c).into();
    theme.colors.ring = rgb(Colors::new(theme.is_dark()).ink).into();
}
fn amount_input(n: i64) -> String {
    finance::brl(n).trim_start_matches("R$ ").to_owned()
}
impl Pocket {
    pub(super) fn preferences(
        store: &Store,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Entity<InputState>> {
        let s = &store.data().settings;
        [
            amount_input(s.income),
            s.pay_day.max(1).to_string(),
            amount_input(s.reserve),
        ]
        .into_iter()
        .map(|v| {
            let field = cx.new(|cx| InputState::new(w, cx).default_value(v));
            cx.subscribe(
                &field,
                |_, _, event: &gpui_component::input::InputEvent, cx| {
                    if matches!(event, gpui_component::input::InputEvent::Change) {
                        cx.notify()
                    }
                },
            )
            .detach();
            field
        })
        .collect()
    }
    pub(super) fn save_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.form = Some(Form::Settings);
        self.fields = self.prefs.clone();
        self.submit(w, cx);
        if self.form.is_some() {
            self.form = None;
            self.notice = std::mem::take(&mut self.error);
            self.fields.clear();
            cx.notify()
        }
    }
    pub(super) fn edit(&mut self, kind: Form, w: &mut Window, cx: &mut Context<Self>) {
        self.error.clear();
        self.notice.clear();
        self.installments = false;
        let date = if matches!(kind, Form::Plan)
            || (self.page == Page::Income && matches!(kind, Form::Income))
        {
            self.clock
        } else {
            self.date
        }
        .format("%d/%m/%Y")
        .to_string();
        let mut values = vec![];
        match &kind {
            Form::Expense | Form::Income | Form::Plan => {
                values.extend([String::new(), String::new(), date]);
                if matches!(kind, Form::Plan) {
                    values.push("2".into())
                }
            }
            Form::Rename(id) => values.push(
                self.store
                    .data()
                    .categories
                    .iter()
                    .find(|cat| cat.id == *id)
                    .map(|cat| cat.name.clone())
                    .unwrap_or_default(),
            ),
            Form::Category => values.push(String::new()),
            _ => {}
        }
        self.category = self
            .store
            .data()
            .categories
            .first()
            .map(|v| v.id)
            .unwrap_or(0);
        self.chosen_icon = match kind {
            Form::Rename(id) => self.selected_symbol(Some(id)),

            _ => None,
        };
        self.destination = None;
        self.fields = values
            .into_iter()
            .map(|v| cx.new(|cx| InputState::new(w, cx).default_value(v)))
            .collect();
        if matches!(kind, Form::Category | Form::Rename(_)) {
            cx.subscribe(
                &self.fields[0],
                |_, _, event: &gpui_component::input::InputEvent, cx| {
                    if matches!(event, gpui_component::input::InputEvent::Change) {
                        cx.notify()
                    }
                },
            )
            .detach();
        }
        self.form = Some(kind);
        w.focus(&self.overlay);
        if let Some(input) = self.fields.first() {
            input.update(cx, |i, cx| i.focus(w, cx));
        }
        cx.notify();
    }
    fn finish(&mut self, text: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.error.clear();
        self.fields.clear();
        self.notice = text.into();
        self.sync();
        apply_theme(&self.store.data().settings.theme, w, cx);
        if matches!(self.form, Some(Form::Settings | Form::Restore(_))) {
            self.prefs = Self::preferences(&self.store, w, cx);

            self.last_day = self.store.data().settings.pay_day == 0;
            if self.page == Page::Settings {
                self.reload_backups();
            }
        }
        self.form = None;
        cx.notify();
    }
    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.form.clone() else {
            return;
        };
        let values: Vec<String> = self
            .fields
            .iter()
            .map(|e| e.read(cx).value().to_string())
            .collect();
        let mut confirmation = None;
        let action = (|| -> Result<&str, String> {
            match kind {
                Form::Expense | Form::Income | Form::Plan => {
                    let name = values[0].trim();
                    let amount = parse_brl(&values[1])?;
                    let day = finance::parse_date(&values[2])?;
                    match kind {
                        Form::Expense => {
                            self.store.add_expense(name, amount, day, self.category)?
                        }
                        Form::Income => self.store.add_income(name, amount, day)?,
                        _ => {
                            let count = if self.installments {
                                Some(
                                    values[3]
                                        .trim()
                                        .parse()
                                        .map_err(|_| "Informe a quantidade de parcelas.")?,
                                )
                            } else {
                                None
                            };
                            let preview =
                                self.store
                                    .preview_plan(name, amount, self.category, day, count)?;
                            if preview.count > 1 {
                                confirmation = Some(preview);
                            } else {
                                self.store.add_plan(preview)?;
                            }
                        }
                    }
                    if !matches!(kind, Form::Plan) {
                        self.date = finance::month_end(day, self.clock);
                        self.chart_end = self.date;
                        if self.page == Page::Expenses {
                            self.reset_entries(matches!(kind, Form::Income), w, cx);
                        }
                    }
                    Ok("Registro salvo.")
                }
                Form::ConfirmPlan(preview) => {
                    self.store.add_plan(preview)?;
                    Ok("Compromisso salvo.")
                }
                Form::RemoveCategory(id, _, _) => {
                    self.store.remove_category(id, self.destination)?;
                    Ok("Categoria removida. Os lançamentos foram preservados.")
                }
                Form::Rename(id) => {
                    self.store.edit_category(id, &values[0], self.chosen_icon)?;
                    Ok("Categoria atualizada.")
                }
                Form::Category => {
                    self.store.create_category(&values[0], self.chosen_icon)?;
                    Ok("Categoria criada.")
                }
                Form::Settings => {
                    let pay_day = if self.last_day {
                        0
                    } else {
                        values[1]
                            .trim()
                            .parse::<u8>()
                            .ok()
                            .filter(|v| (1..=31).contains(v))
                            .ok_or("Informe um dia de 1 a 31.")?
                    };
                    let settings = Settings {
                        income: parse_brl(&values[0])?,
                        pay_day,
                        reserve: parse_brl(&values[2])?,
                        ..self.store.data().settings.clone()
                    };
                    self.store.set_settings(settings)?;
                    Ok("Preferências salvas.")
                }
                Form::Calendar(_) => return Ok(""),
                Form::Tutorial(_) => {
                    self.store.finish_tutorial()?;
                    Ok("")
                }
                Form::Delete(id, plan) => {
                    if plan {
                        self.store.delete_plan(id)?
                    } else {
                        self.store.delete_entry(id)?
                    }
                    Ok("Alteração salva.")
                }
                Form::Restore(path) => {
                    self.store.import_backup(&path)?;
                    Ok("Backup restaurado.")
                }
            }
        })();
        if let Some(preview) = confirmation {
            self.form = Some(Form::ConfirmPlan(preview));
            self.error.clear();
            cx.notify();
            return;
        }
        match action {
            Ok(text) => self.finish(text, w, cx),
            Err(e) => {
                self.error = e;
                cx.notify()
            }
        }
    }
    fn field(&self, i: usize, title: &str, c: Colors) -> Div {
        col()
            .gap_1()
            .child(label(title.to_owned(), 14., c.ink).font_weight(FontWeight::SEMIBOLD))
            .child(Input::new(&self.fields[i]).min_h(px(40.)))
    }
    fn category_editor(&self, kind: &Form, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut form = col()
            .gap_4()
            .child(self.field(0, "Nome", c))
            .child(label("Ícone", 14., c.ink).font_weight(FontWeight::SEMIBOLD));
        let suggested = Self::automatic_icon(&self.fields[0].read(cx).value());
        let mut choices = col().gap_2().child(
            button(
                "auto-icon",
                "Automático pelo nome",
                self.chosen_icon.is_none(),
                c,
                cx,
                |s, _, cx| {
                    s.chosen_icon = None;
                    cx.notify()
                },
            )
            .gap_2()
            .child(icon(
                suggested,
                20.,
                if self.chosen_icon.is_none() {
                    c.card
                } else {
                    c.ink
                },
            )),
        );
        for chunk in finance::CATEGORY_ICONS.chunks(6) {
            let mut line = row().gap_2();
            for &symbol in chunk {
                let active = Some(symbol) == self.chosen_icon;
                let id = SharedString::from(format!("icon-{symbol}"));
                let choice = button(id, "", active, c, cx, move |s, _, cx| {
                    s.chosen_icon = Some(symbol);
                    cx.notify()
                })
                .px_0()
                .flex_1();
                line = line.child(choice.child(icon(
                    symbol,
                    21.,
                    if active { c.card } else { c.ink },
                )));
            }
            for _ in chunk.len()..6 {
                line = line.child(div().flex_1());
            }
            choices = choices.child(line);
        }
        form = form.child(choices);
        if matches!(kind, Form::Rename(_)) && self.store.data().categories.len() == 1 {
            form = form.child(c.note("Crie outra categoria antes de remover a última."));
        }
        form
    }

    fn removal_preview(
        &self,
        id: u64,
        entries: usize,
        plans: usize,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = self.category_name(Some(id));
        let preview = col()
            .gap_4()
            .child(label(name.to_owned(), 19., c.ink).font_weight(FontWeight::BOLD));
        if entries + plans == 0 {
            return preview.child(c.note(
                "Esta categoria não tem despesas nem compromissos. A remoção é definitiva.",
            ));
        }
        let mut choices = row().flex_wrap().gap_2();
        for cat in self
            .store
            .data()
            .categories
            .iter()
            .filter(|cat| cat.id != id)
        {
            let target = cat.id;
            let choice = button(
                ("destination", target as usize),
                cat.name.clone(),
                self.destination == Some(target),
                c,
                cx,
                move |s, _, cx| {
                    s.destination = Some(target);
                    s.error.clear();
                    cx.notify()
                },
            );
            choices = choices.child(choice.max_w_full().overflow_hidden());
        }
        let info = format!(
            "Despesas vinculadas: {entries}. Compromissos: {plans}. Escolha uma categoria para receber todos os registros. Os valores e as datas serão mantidos."
        );
        preview.child(c.note(info)).child(choices)
    }

    pub(super) fn dialog(&self, kind: Form, c: Colors, cx: &mut Context<Self>) -> Div {
        let title = match &kind {
            Form::Expense => "Nova despesa",
            Form::Income => "Registrar receita",
            Form::Plan => "Novo compromisso",
            Form::ConfirmPlan(_) => "Registrar vencimentos anteriores?",
            Form::Rename(_) => "Editar categoria",
            Form::RemoveCategory(..) => "Remover categoria?",
            Form::Category => "Nova categoria",
            Form::Settings => unreachable!(),
            Form::Calendar(_) => "Selecionar mês",
            Form::Tutorial(_) => "Primeiros passos",
            Form::Delete(_, true) => "Encerrar compromisso?",
            Form::Delete(_, false) => "Excluir lançamento?",
            Form::Restore(_) => "Restaurar backup?",
        };
        let width = match kind {
            Form::Calendar(_) => 456.,
            Form::Category | Form::Rename(_) => 480.,
            _ => 520.,
        };
        let mut content = c.panel().w_full().gap(px(16.)).child(
            row()
                .justify_between()
                .child(label(title, 24., c.ink).font_weight(FontWeight::BOLD))
                .when(
                    matches!(kind, Form::Calendar(_) | Form::Rename(_) | Form::Category),
                    |r| {
                        r.child(
                            button("close", "", false, c, cx, |s, _, cx| {
                                s.form = None;
                                s.fields.clear();
                                cx.notify()
                            })
                            .w(px(36.))
                            .px_0()
                            .border_color(rgba(0))
                            .child(icon("close", 18., c.accent)),
                        )
                    },
                ),
        );
        match &kind{
            Form::Expense|Form::Income|Form::Plan=>{
                if matches!(kind,Form::Plan){content=content.child(row().gap_2().child(button("repeat-rule","Mensal",!self.installments,c,cx,|s,_,cx|{s.installments=false;cx.notify()})).child(button("split-rule","Parcelado",self.installments,c,cx,|s,_,cx|{s.installments=true;cx.notify()})));}
                if matches!(kind,Form::Income){content=content.child(c.note("Registre uma transferência recebida, um Pix ou outra entrada avulsa."));}
                content=content.child(self.field(0,"Descrição",c)).child(self.field(1,if self.installments{"Valor total da compra (R$)"}else{"Valor (R$)"},c)).child(self.field(2,if matches!(kind,Form::Plan){"Primeiro vencimento (dd/mm/aaaa)"}else{"Data (dd/mm/aaaa)"},c));
                if self.installments{content=content.child(self.field(3,"Quantidade de parcelas",c));}
                if !matches!(kind,Form::Income){
                    let mut choices=row().flex_wrap().gap_2();
                    for cat in &self.store.data().categories{let id=cat.id;choices=choices.child(button(("choice",id as usize),cat.name.clone(),self.category==id,c,cx,move|s,_,cx|{s.category=id;cx.notify()}));}
                    content=content.child(c.note("Categoria")).child(choices);
                }
            }
            Form::ConfirmPlan(preview) => {
                content = content.child(label(format!(
                    "O primeiro vencimento de “{}” foi em {}. Ao confirmar, serão registradas agora {} despesas, no total de {}.",
                    preview.plan.name,
                    preview.plan.first.format("%d/%m/%Y"),
                    preview.count,
                    finance::brl(preview.total),
                ), 16., c.ink));
            }
            Form::Rename(_)|Form::Category=>content=content.child(self.category_editor(&kind,c,cx)),
            Form::RemoveCategory(id,entries,plans)=>content=content.child(self.removal_preview(*id,*entries,*plans,c,cx)),
            Form::Settings=>unreachable!(),
            Form::Calendar(year)=>content=content.child(self.calendar_grid(*year,c,cx)),
            Form::Tutorial(i)=>content=content.child(Self::lesson_content(*i,c)),
            Form::Delete(id, true) => {
                if let Some(plan) = self.store.data().plans.iter().find(|p| p.id == *id) {
                    content = content.child(c.note(format!(
                        "Os próximos lançamentos de “{}” serão cancelados. O histórico já registrado será preservado.",
                        plan.name,
                    )));
                }
            }
            Form::Delete(id, false) => {
                if let Some(entry) = self.store.data().entries.iter().find(|e| e.id == *id) {
                    content = content.child(c.note(format!(
                        "O lançamento “{}” de {} no valor de {} será removido do histórico e dos totais.",
                        entry.name,
                        entry.date.format("%d/%m/%Y"),
                        finance::brl(entry.amount),
                    )));
                }
            }
            Form::Restore(p)=>content=content.child(c.note(format!("Os registros atuais serão substituídos pelo conteúdo de {}. O aplicativo guarda uma cópia dos dados atuais antes da restauração.",p.file_name().unwrap_or_default().to_string_lossy()))),
        }
        if !self.error.is_empty() {
            content = content.child(
                label(self.error.clone(), 14., c.ink)
                    .p_2()
                    .border_1()
                    .border_color(rgb(0xbc7153))
                    .rounded_md(),
            );
        }
        let mut actions = row()
            .justify_end()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(rgb(c.line));
        if matches!(kind, Form::Calendar(_)) {
            actions = actions.child(
                button("today", "", false, c, cx, |s, _, cx| {
                    s.select_month(s.clock, cx)
                })
                .border_color(rgba(0))
                .text_color(rgb(c.accent))
                .gap_2()
                .child(icon("calendar", 17., c.accent))
                .child("Mês atual"),
            );
        } else if let Form::RemoveCategory(id, entries, plans) = kind {
            actions = actions.child(button("return", "Voltar", false, c, cx, move |s, _, cx| {
                s.form = Some(Form::Rename(id));
                s.error.clear();
                cx.notify()
            }));
            if entries + plans > 0 && self.destination.is_none() {
                actions = actions.child(
                    row()
                        .h(px(40.))
                        .px_4()
                        .rounded_md()
                        .bg(rgb(c.bg))
                        .child(c.note("Transferir e remover")),
                );
            } else {
                actions = actions.child(
                    button(
                        "remove-confirm",
                        if entries + plans == 0 {
                            "Remover"
                        } else {
                            "Transferir e remover"
                        },
                        true,
                        c,
                        cx,
                        |s, w, cx| s.submit(w, cx),
                    )
                    .bg(rgb(c.negative))
                    .border_color(rgb(c.negative)),
                );
            }
        } else if let Form::Tutorial(i) = kind {
            actions = actions
                .flex_none()
                .child(button("skip", "Pular", false, c, cx, |s, w, cx| {
                    s.submit(w, cx)
                }))
                .child(div().flex_1());
            if i > 0 {
                actions = actions.child(button("prev", "Voltar", false, c, cx, move |s, _, cx| {
                    s.form = Some(Form::Tutorial(i - 1));
                    cx.notify()
                }));
            }
            actions = actions.child(
                button(
                    "next",
                    if i + 1 < tutorial::LESSONS.len() {
                        "Continuar"
                    } else {
                        "Começar"
                    },
                    true,
                    c,
                    cx,
                    move |s, w, cx| {
                        if i + 1 < tutorial::LESSONS.len() {
                            s.form = Some(Form::Tutorial(i + 1));
                            cx.notify()
                        } else {
                            s.submit(w, cx)
                        }
                    },
                )
                .min_w(px(104.)),
            );
        } else if matches!(kind, Form::ConfirmPlan(_)) {
            actions = actions
                .child(button("back-plan", "Voltar", false, c, cx, |s, _, cx| {
                    s.form = Some(Form::Plan);
                    s.error.clear();
                    cx.notify();
                }))
                .child(button(
                    "confirm-plan",
                    "Confirmar",
                    true,
                    c,
                    cx,
                    |s, w, cx| s.submit(w, cx),
                ));
        } else {
            if let Form::Rename(id) = kind {
                if self.store.data().categories.len() > 1 {
                    actions = actions
                        .child(
                            button("remove", "", false, c, cx, move |s, w, cx| {
                                let (entries, plans) = s.store.category_usage(id);
                                s.form = Some(Form::RemoveCategory(id, entries, plans));
                                s.destination = None;
                                s.error.clear();
                                w.focus(&s.overlay);
                                cx.notify()
                            })
                            .gap_2()
                            .border_color(rgba(0))
                            .px_2()
                            .text_color(rgb(c.negative))
                            .child(icon("trash", 16., c.negative))
                            .child("Remover"),
                        )
                        .child(div().flex_1());
                }
            }
            let verb = match kind {
                Form::Delete(_, true) => "Encerrar",
                Form::Delete(_, false) => "Excluir",
                Form::Restore(_) => "Restaurar",
                _ => "Salvar",
            };
            actions = actions
                .child(button("cancel", "Cancelar", false, c, cx, |s, _, cx| {
                    s.form = None;
                    s.fields.clear();
                    cx.notify()
                }))
                .child(button("save", verb, true, c, cx, |s, w, cx| {
                    s.submit(w, cx)
                }));
        }
        div()
            .absolute()
            .inset_0()
            .font_family("Source Sans 3")
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x14273280))
            .occlude()
            .child(if matches!(kind, Form::Tutorial(_)) {
                content
                    .w(px(width))
                    .max_h(relative(0.94))
                    .child(actions)
                    .into_any_element()
            } else {
                div()
                    .id("dialog-scroll")
                    .w(px(width))
                    .max_h(relative(0.94))
                    .overflow_y_scroll()
                    .child(content.child(actions))
                    .into_any_element()
            })
    }
}
