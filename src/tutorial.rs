use super::*;

pub(super) struct Lesson {
    name: &'static str,
    detail: &'static str,
    symbol: &'static str,
    example: &'static str,
    values: [(&'static str, &'static str); 2],
}
pub(super) const LESSONS: [Lesson; 6] = [
    Lesson {
        name: "Escolha um mês",
        detail: "Na Visão geral, use as setas para mudar de mês. Clique no nome do mês para escolher outro período. O saldo acumulado também inclui os meses anteriores.",
        symbol: "calendar",
        example: "Junho de 2026",
        values: [("Receitas", "R$ 5.000,00"), ("Despesas", "R$ 3.250,00")],
    },
    Lesson {
        name: "Informe sua renda",
        detail: "Em Receitas, indique a renda líquida e escolha o dia de recebimento ou o último dia do mês. Salve para ativar o lançamento automático.",
        symbol: "bank",
        example: "Renda mensal",
        values: [("Renda líquida", "R$ 5.000,00"), ("Recebimento", "Dia 5")],
    },
    Lesson {
        name: "Registre uma despesa",
        detail: "Em Nova despesa, informe a descrição, o valor, a data e a categoria. Confira o mês antes de salvar. Para excluir um lançamento, use a lixeira em Despesas.",
        symbol: "basket",
        example: "Supermercado",
        values: [("Alimentação", "R$ 185,90"), ("Data", "08/06/2026")],
    },
    Lesson {
        name: "Organize as categorias",
        detail: "Em Categorias, use o lápis para trocar o nome ou o ícone. Ao remover uma categoria em uso, escolha outra para receber as despesas e os compromissos.",
        symbol: "meal",
        example: "Alimentação",
        values: [("Supermercado", "R$ 185,90"), ("Padaria", "R$ 24,10")],
    },
    Lesson {
        name: "Agende pagamentos",
        detail: "Em Recorrentes, escolha Novo compromisso. Use Mensal para uma conta fixa ou Parcelado para dividir o valor total. Se o aplicativo estiver fechado, ele registra os vencimentos ao reabrir.",
        symbol: "repeat",
        example: "Bicicleta",
        values: [
            ("Total da compra", "R$ 1.400,00"),
            ("10 parcelas de", "R$ 140,00"),
        ],
    },
    Lesson {
        name: "Compare os períodos",
        detail: "Em Relatórios, selecione Mensal ou Anual. A economia mostra o que sobrou das receitas após os gastos. O saldo final soma essa economia ao saldo anterior.",
        symbol: "reports",
        example: "Fechamento de junho",
        values: [("Economia", "R$ 1.750,00"), ("Saldo final", "R$ 2.250,00")],
    },
];

impl Pocket {
    pub(super) fn lesson_content(i: usize, c: Colors) -> Stateful<Div> {
        let step = &LESSONS[i];
        let mut sample = col().bg(rgb(c.bg)).rounded(px(10.)).p_5().gap_4().child(
            row()
                .gap_2()
                .border_b_1()
                .border_color(rgb(c.line))
                .pb_3()
                .child(c.note("Exemplo"))
                .child(div().flex_1())
                .child(
                    row()
                        .gap_2()
                        .when(i == 0, |r| {
                            r.px_2()
                                .py_1()
                                .border_1()
                                .border_color(rgb(c.control))
                                .bg(rgb(c.card))
                                .rounded(px(8.))
                                .child(icon("left", 17., c.sub))
                        })
                        .child(icon(step.symbol, 18., c.accent))
                        .child(label(step.example, 16., c.ink).font_weight(FontWeight::BOLD))
                        .when(i == 0, |r| r.child(icon("right", 17., c.sub))),
                ),
        );
        if i == 0 {
            sample = sample.child(
                col()
                    .child(c.note("Economia do mês"))
                    .child(label("R$ 1.750,00", 28., c.ink).font_weight(FontWeight::BOLD)),
            )
        }
        if i == 5 {
            sample = sample.child(c.note("Saldo anterior de R$ 500,00"))
        }
        for (j, (key, value)) in step.values.into_iter().enumerate() {
            let color = if i != 0 {
                c.ink
            } else if j == 0 {
                Colors::new(c.card == Colors::new(true).card).accent
            } else {
                c.negative
            };
            sample = sample.child(
                row()
                    .gap_3()
                    .child(
                        label(key, 15., color)
                            .when(i == 0, |d| d.w(px(76.)).font_weight(FontWeight::SEMIBOLD)),
                    )
                    .child(div().flex_1().when(i == 0, |d| {
                        d.h(px(8.)).child(bar(
                            if j == 0 { 1. } else { 0.65 },
                            if j == 0 { c.income } else { c.expense },
                            c.line,
                            8.,
                        ))
                    }))
                    .child(
                        label(value, 16., color)
                            .min_w(px(108.))
                            .text_right()
                            .font_weight(FontWeight::BOLD),
                    ),
            )
        }
        // Reserve a altura do exemplo com gráfico e três linhas de instruções.
        let content = col()
            .min_h(px(380.))
            .gap_3()
            .child(
                label(
                    format!("Passo {} de {}", i + 1, LESSONS.len()),
                    15.,
                    c.accent,
                )
                .font_weight(FontWeight::BOLD),
            )
            .child(label(step.name, 25., c.ink).font_weight(FontWeight::BOLD))
            .child(label(step.detail, 16., c.sub).line_height(px(23.)))
            .child(sample.flex_grow().justify_between());
        div()
            .id(("tutorial-scroll", i))
            .min_h_0()
            .overflow_y_scroll()
            .child(content)
    }
    pub(super) fn guide(&self, c: Colors, w: &Window, cx: &mut Context<Self>) -> Div {
        let i = self.lesson;
        let small = w.viewport_size().width < px(1080.);
        let mut menu = c.panel().gap_1().child(c.title("Primeiros passos").mb_2());
        for (n, step) in LESSONS.iter().enumerate() {
            let active = n == i;
            menu = menu.child(
                button(("lesson", n), "", false, c, cx, move |s, _, cx| {
                    s.lesson = n;
                    cx.notify()
                })
                .border_0()
                .justify_start()
                .gap_3()
                .px_3()
                .min_h(px(54.))
                .when(!active, |s| s.font_weight(FontWeight::NORMAL))
                .when(active, |d| d.bg(rgb(c.wash)).text_color(rgb(c.accent)))
                .child(
                    row()
                        .size(px(26.))
                        .rounded_full()
                        .justify_center()
                        .border_1()
                        .border_color(rgb(if active { c.accent } else { c.control }))
                        .when(active, |d| d.bg(rgb(c.accent)).text_color(rgb(c.card)))
                        .child((n + 1).to_string()),
                )
                .child(step.name),
            )
        }
        let actions = row()
            .flex_none()
            .border_t_1()
            .border_color(rgb(c.line))
            .pt_4()
            .when(i > 0, |r| {
                r.child(button("back-lesson", "Voltar", false, c, cx, |s, _, cx| {
                    s.lesson = s.lesson.saturating_sub(1);
                    cx.notify()
                }))
            })
            .child(div().flex_1())
            .child(
                button(
                    "next-lesson",
                    if i + 1 < LESSONS.len() {
                        "Próximo"
                    } else {
                        "Concluir"
                    },
                    true,
                    c,
                    cx,
                    |s, _, cx| {
                        if s.lesson + 1 < LESSONS.len() {
                            s.lesson += 1;
                            cx.notify()
                        } else {
                            s.lesson = 0;
                            s.go(Page::Home, cx)
                        }
                    },
                )
                .min_w(px(112.))
                .gap_2()
                .child(icon("right", 16., c.card)),
            );
        // Desconte o cabeçalho e o espaçamento da página.
        let available = w.viewport_size().height - px(132.);
        let details = c
            .panel()
            .max_h(available)
            .justify_between()
            .child(Self::lesson_content(i, c))
            .child(actions);
        let guide = if small {
            col().gap_4().child(details).child(menu)
        } else {
            div()
                .flex()
                .gap(px(18.))
                .child(menu.w(px(308.)))
                .child(details.flex_1())
        };
        col()
            .items_center()
            .justify_center()
            .min_h(available)
            .child(guide.w_full().max_w(px(1040.)).flex_none())
    }
}
