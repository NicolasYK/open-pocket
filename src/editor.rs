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
    gpui_component::Theme::global_mut(cx).colors.input = rgb(0x75808c).into();
}
fn amount_input(n: i64) -> String {
    format!("{},{:02}", n / 100, n % 100)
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
        .map(|v| cx.new(|cx| InputState::new(w, cx).default_value(v)))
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
        let date = if matches!(kind, Form::Plan) {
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
        self.fields = values
            .into_iter()
            .map(|v| cx.new(|cx| InputState::new(w, cx).default_value(v)))
            .collect();
        self.form = Some(kind);
        w.focus(&self.overlay);
        if let Some(input) = self.fields.first() {
            input.update(cx, |i, cx| i.focus(w, cx));
        }
        cx.notify();
    }
    fn finish(&mut self, text: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.form = None;
        self.error.clear();
        self.fields.clear();
        self.notice = text.into();
        self.sync();
        apply_theme(&self.store.data().settings.theme, w, cx);
        if self.page == Page::Settings {
            self.prefs = Self::preferences(&self.store, w, cx);
            self.theme = self.store.data().settings.theme;
            self.last_day = self.store.data().settings.pay_day == 0;
            self.reload_backups();
        }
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
                        self.reset_entries(matches!(kind, Form::Income), w, cx);
                    }
                    Ok("Registro salvo.")
                }
                Form::ConfirmPlan(preview) => {
                    self.store.add_plan(preview)?;
                    Ok("Compromisso salvo.")
                }
                Form::Rename(id) => {
                    self.store.rename_category(id, &values[0])?;
                    Ok("Categoria atualizada.")
                }
                Form::Category => {
                    self.store.add_category(&values[0])?;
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
                        theme: self.theme.clone(),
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
            .child(Input::new(&self.fields[i]))
    }
    pub(super) fn dialog(&self, kind: Form, c: Colors, cx: &mut Context<Self>) -> Div {
        let title = match &kind {
            Form::Expense => "Nova despesa",
            Form::Income => "Registrar receita",
            Form::Plan => "Novo compromisso",
            Form::ConfirmPlan(_) => "Registrar vencimentos anteriores?",
            Form::Rename(_) => "Editar categoria",
            Form::Category => "Nova categoria",
            Form::Settings => unreachable!(),
            Form::Calendar(_) => "Selecionar mês",
            Form::Tutorial(_) => "Primeiros passos",
            Form::Delete(_, true) => "Encerrar compromisso?",
            Form::Delete(_, false) => "Excluir lançamento?",
            Form::Restore(_) => "Restaurar backup?",
        };
        let mut content = c.panel().w_full().gap(px(14.)).child(c.title(title));
        match &kind{
            Form::Expense|Form::Income|Form::Plan=>{
                if matches!(kind,Form::Plan){content=content.child(row().gap_2().child(button("repeat-rule","Mensal",!self.installments,c,cx,|s,_,cx|{s.installments=false;cx.notify()})).child(button("split-rule","Parcelado",self.installments,c,cx,|s,_,cx|{s.installments=true;cx.notify()})));}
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
            Form::Rename(_)|Form::Category=>content=content.child(self.field(0,"Nome da categoria",c)),
            Form::Settings=>unreachable!(),
            Form::Calendar(year)=>content=content.child(self.calendar_grid(*year,c,cx)),
            Form::Tutorial(i)=>{
                let steps=[("expenses","Registre uma despesa","Em “Nova despesa”, informe a descrição, o valor e a data. Escolha uma categoria para ver onde o dinheiro foi gasto."),
                    ("repeat","Organize os próximos meses","Em “Recorrentes”, cadastre despesas mensais ou divida o valor de uma compra em parcelas. O aplicativo lança cada vencimento automaticamente quando está aberto."),
                    ("settings","Configure sua renda","Em “Configurações”, defina sua renda e o dia do recebimento. Você também pode reservar um valor e exportar um backup."),("reports","Compare os meses","Use o calendário para consultar outro mês. Em Relatórios, confira a economia e o saldo final de cada mês ou ano.")];
                let (symbol,heading,text)=steps[*i];
                content=content.child(row().justify_center().h(px(104.)).bg(rgb(c.wash)).rounded_lg().child(icon(symbol,60.,c.accent))).child(c.note(format!("Etapa {} de 4",i+1))).child(c.title(heading)).child(label(text,16.,c.ink));
            }
            Form::Delete(id,plan)=>{
                let name=if *plan{self.store.data().plans.iter().find(|e|e.id==*id).map(|e|e.name.as_str())}else{self.store.data().entries.iter().find(|e|e.id==*id).map(|e|e.name.as_str())}.unwrap_or("");
                content=content.child(c.note(if *plan{format!("Os próximos lançamentos de “{name}” serão cancelados. O histórico já registrado será preservado.")}else{format!("O lançamento “{name}” será removido do histórico e dos totais.")}));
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
        let mut actions = row().justify_end().gap_2();
        if matches!(kind, Form::Calendar(_)) {
            actions = actions.child(button("close", "Fechar", false, c, cx, |s, _, cx| {
                s.form = None;
                cx.notify()
            }))
        } else if let Form::Tutorial(i) = kind {
            actions = actions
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
            actions = actions.child(button(
                "next",
                if i < 3 { "Continuar" } else { "Começar" },
                true,
                c,
                cx,
                move |s, w, cx| {
                    if i < 3 {
                        s.form = Some(Form::Tutorial(i + 1));
                        cx.notify()
                    } else {
                        s.submit(w, cx)
                    }
                },
            ));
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
            .bg(rgba(0x102b2988))
            .occlude()
            .child(
                div()
                    .id("dialog-scroll")
                    .w(px(520.))
                    .max_h(relative(0.94))
                    .overflow_y_scroll()
                    .child(content.child(actions)),
            )
    }
}
