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
}
fn amount_input(n: i64) -> String {
    format!("{},{:02}", n / 100, n % 100)
}
impl Pocket {
    pub(super) fn edit(&mut self, kind: Form, w: &mut Window, cx: &mut Context<Self>) {
        self.error.clear();
        self.notice.clear();
        self.installments = false;
        let date = today().format("%d/%m/%Y").to_string();
        let mut values = vec![];
        match &kind {
            Form::Expense | Form::Income | Form::Plan => {
                values.extend([String::new(), String::new(), date]);
                if matches!(kind, Form::Plan) {
                    values.push("2".into())
                }
            }
            Form::Category => values.push(String::new()),
            Form::Settings => {
                let s = &self.store.data().settings;
                values.extend([
                    amount_input(s.income),
                    s.pay_day.to_string(),
                    amount_input(s.reserve),
                ]);
                self.theme = s.theme.clone()
            }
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
        let action = (|| -> Result<&str, String> {
            match kind {
                Form::Expense | Form::Income | Form::Plan => {
                    let name = values[0].trim();
                    let amount = parse_brl(&values[1])?;
                    let day = NaiveDate::parse_from_str(values[2].trim(), "%d/%m/%Y")
                        .map_err(|_| "Informe a data no formato dd/mm/aaaa.".to_string())?;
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
                            self.store
                                .add_plan(name, amount, self.category, day, count)?
                        }
                    }
                    Ok("Registro salvo.")
                }
                Form::Category => {
                    self.store.add_category(&values[0])?;
                    Ok("Categoria criada.")
                }
                Form::Settings => {
                    let pay_day = values[1]
                        .trim()
                        .parse()
                        .map_err(|_| "Informe um dia de 1 a 31, ou 0 para o último dia.")?;
                    let settings = Settings {
                        income: parse_brl(&values[0])?,
                        pay_day,
                        reserve: parse_brl(&values[2])?,
                        theme: self.theme.clone(),
                    };
                    self.store.set_settings(settings)?;
                    Ok("Preferências salvas.")
                }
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
            Form::Category => "Nova categoria",
            Form::Settings => "Editar preferências",
            Form::Tutorial(_) => "Primeiros passos",
            Form::Delete(_, true) => "Encerrar compromisso?",
            Form::Delete(_, false) => "Excluir despesa?",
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
            Form::Category=>content=content.child(self.field(0,"Nome da categoria",c)),
            Form::Settings=>{
                content=content.child(self.field(0,"Renda mensal líquida (R$)",c)).child(self.field(1,"Dia da renda (0 para o último dia do mês)",c)).child(self.field(2,"Valor reservado para emergências ou economia (R$)",c)).child(c.note("Tema da interface"));
                let mut themes=row().gap_2();
                for theme in [Theme::Light,Theme::System,Theme::Dark]{let name=theme_name(&theme);themes=themes.child(button(name,name,theme==self.theme,c,cx,move|s,_,cx|{s.theme=theme.clone();cx.notify()}));}
                content=content.child(themes);
            }
            Form::Tutorial(i)=>{
                let steps=[("expenses","Registre uma despesa","Em “Nova despesa”, informe a descrição, o valor e a data. Escolha uma categoria para ver onde o dinheiro foi gasto."),
                    ("repeat","Organize os próximos meses","Em “Recorrentes”, cadastre despesas mensais ou divida o valor de uma compra em parcelas. O aplicativo lança cada vencimento automaticamente quando está aberto."),
                    ("settings","Configure sua renda","Em “Configurações”, defina sua renda e o dia do recebimento. Você também pode reservar um valor e exportar um backup.")];
                let (symbol,heading,text)=steps[*i];
                content=content.child(row().justify_center().h(px(104.)).bg(rgb(c.wash)).rounded_lg().child(icon(symbol,60.,c.accent))).child(c.note(format!("Etapa {} de 3",i+1))).child(c.title(heading)).child(label(text,16.,c.ink));
            }
            Form::Delete(id,plan)=>{
                let name=if *plan{self.store.data().plans.iter().find(|e|e.id==*id).map(|e|e.name.as_str())}else{self.store.data().entries.iter().find(|e|e.id==*id).map(|e|e.name.as_str())}.unwrap_or("");
                content=content.child(c.note(if *plan{format!("Os próximos lançamentos de “{name}” serão cancelados. O histórico já registrado será preservado.")}else{format!("A despesa “{name}” será removida do histórico e dos totais.")}));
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
        if let Form::Tutorial(i) = kind {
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
                if i < 2 { "Continuar" } else { "Começar" },
                true,
                c,
                cx,
                move |s, w, cx| {
                    if i < 2 {
                        s.form = Some(Form::Tutorial(i + 1));
                        cx.notify()
                    } else {
                        s.submit(w, cx)
                    }
                },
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
