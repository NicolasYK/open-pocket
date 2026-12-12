#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod design;
mod editor;
mod finance;
mod pages;
use chrono::{Datelike, NaiveDate};
use design::*;
use finance::{Store, Summary, Theme, today};
use gpui::{prelude::*, *};
use gpui_component::{Root, input::InputState};
use std::path::PathBuf;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://github.com/NicolasYK/open-pocket/releases/latest";
const MONTHS: [&str; 12] = [
    "Janeiro",
    "Fevereiro",
    "Março",
    "Abril",
    "Maio",
    "Junho",
    "Julho",
    "Agosto",
    "Setembro",
    "Outubro",
    "Novembro",
    "Dezembro",
];
#[derive(Copy, Clone, PartialEq, Eq)]
enum Page {
    Home,
    Expenses,
    Categories,
    Plans,
    Settings,
    About,
    Notes,
}
impl Page {
    const ALL: [Self; 7] = [
        Self::Home,
        Self::Expenses,
        Self::Categories,
        Self::Plans,
        Self::Settings,
        Self::About,
        Self::Notes,
    ];
    fn title(self) -> &'static str {
        match self {
            Self::Home => "Visão geral",
            Self::Expenses => "Despesas",
            Self::Categories => "Categorias",
            Self::Plans => "Recorrentes",
            Self::Settings => "Configurações",
            Self::About => "Sobre",
            Self::Notes => "Notas de atualização",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Expenses => "expenses",
            Self::Categories => "category",
            Self::Plans => "repeat",
            Self::Settings => "settings",
            Self::About => "about",
            Self::Notes => "notes",
        }
    }
}
#[derive(Clone)]
enum Form {
    Expense,
    Income,
    Category,
    Plan,
    Settings,
    Tutorial(usize),
    Delete(u64, bool),
    Restore(PathBuf),
}
struct Pocket {
    store: Store,
    sum: Summary,
    date: NaiveDate,
    page: Page,
    form: Option<Form>,
    fields: Vec<Entity<InputState>>,
    category: u64,
    installments: bool,
    theme: Theme,
    notice: String,
    error: String,
    grouped: bool,
    shown: usize,
    backups: Vec<PathBuf>,
    show_license: bool,
    checking: bool,
}
impl Pocket {
    fn new(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_appearance(window, |s, w, cx| {
            if s.store.data().settings.theme == Theme::System {
                editor::apply_theme(&Theme::System, w, cx);
                cx.notify();
            }
        })
        .detach();
        let date = today();
        let first = !store.data().tutorial_done;
        let category = store
            .data()
            .categories
            .first()
            .map(|c| c.id)
            .unwrap_or_default();
        let theme = store.data().settings.theme.clone();
        let sum = store.summary(date);
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(60))
                    .await;
                if weak
                    .update(cx, |this, cx| {
                        let now = today();
                        if now != this.date {
                            match this.store.refresh(now) {
                                Ok(()) => {
                                    this.date = now;
                                    this.sync();
                                }
                                Err(e) => this.notice = e,
                            }
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            store,
            sum,
            date,
            page: Page::Home,
            form: first.then_some(Form::Tutorial(0)),
            fields: vec![],
            category,
            installments: false,
            theme,
            notice: String::new(),
            error: String::new(),
            grouped: false,
            shown: 50,
            backups: vec![],
            show_license: false,
            checking: false,
        }
    }
    fn sync(&mut self) {
        self.sum = self.store.summary(self.date);
    }
    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.notice.clear();
        self.form = None;
        self.shown = 50;
        if page == Page::Settings {
            self.reload_backups();
        }
        cx.notify();
    }
    fn reload_backups(&mut self) {
        match self.store.backups() {
            Ok(v) => self.backups = v,
            Err(e) => self.notice = e,
        }
    }
    fn palette(&self, w: &Window) -> Colors {
        Colors::new(match self.store.data().settings.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => matches!(
                w.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        })
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let nav = |page: Page, cx: &mut Context<Self>| {
            let active = self.page == page;
            row()
                .id(page.icon())
                .tab_stop(true)
                .h(px(43.))
                .rounded(px(8.))
                .px(px(13.))
                .gap(px(12.))
                .cursor_pointer()
                .when(active, |s| {
                    s.bg(rgb(0x2a5855)).font_weight(FontWeight::SEMIBOLD)
                })
                .hover(|s| s.bg(rgb(0x2a5855)))
                .focus(|s| s.border_1().border_color(rgb(0xc0eabf)))
                .child(icon(
                    page.icon(),
                    19.,
                    if active { 0xcef1ca } else { 0xadccc5 },
                ))
                .child(page.title())
                .on_click(cx.listener(move |app, _, _, cx| app.go(page, cx)))
                .on_key_down(cx.listener(move |app, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.key == "enter" {
                        app.go(page, cx)
                    }
                }))
        };
        col()
            .w(px(212.))
            .h_full()
            .flex_none()
            .bg(rgb(0x163f40))
            .text_color(rgb(0xecf6f1))
            .text_size(px(15.))
            .px(px(12.))
            .py(px(32.))
            .gap(px(5.))
            .child(
                row()
                    .pl(px(8.))
                    .gap(px(10.))
                    .mb(px(41.))
                    .child(icon("pocket", 33., 0xc0eabf))
                    .child(label("Open Pocket", 21., 0xffffff).font_weight(FontWeight::BOLD)),
            )
            .children(Page::ALL[..4].iter().map(|p| nav(*p, cx)))
            .child(div().flex_1())
            .children(Page::ALL[4..].iter().map(|p| nav(*p, cx)))
    }
    fn render_main(&self, c: Colors, w: &Window, cx: &mut Context<Self>) -> Div {
        let subtitle = match self.page {
            Page::Home | Page::Expenses | Page::Categories | Page::Plans => format!(
                "{} de {}",
                MONTHS[self.date.month0() as usize],
                self.date.year()
            ),
            Page::Settings => "Renda, aparência e arquivos locais".into(),
            Page::About => "Open Pocket".into(),
            Page::Notes => "Histórico de versões".into(),
        };
        let mut header = row().h(px(73.)).w_full().justify_between().gap_3().child(
            col()
                .gap_1()
                .child(label(self.page.title(), 33., c.ink).font_weight(FontWeight::BOLD))
                .child(label(subtitle, 16., c.sub)),
        );
        let action = match self.page {
            Page::Home | Page::Expenses => Some(("+   Nova despesa", Form::Expense)),
            Page::Categories => Some(("+   Nova categoria", Form::Category)),
            Page::Plans => Some(("+   Novo compromisso", Form::Plan)),
            _ => None,
        };
        if let Some((title, kind)) = action {
            header = header.child(
                button("create", title, true, c, cx, move |s, w, cx| {
                    s.edit(kind.clone(), w, cx)
                })
                .h(px(44.))
                .min_w(px(152.)),
            );
        }
        let mut body = col().p(px(32.)).gap(px(24.)).child(header);
        if !self.notice.is_empty() {
            body = body.child(
                c.note(self.notice.clone())
                    .bg(rgb(c.wash))
                    .p_3()
                    .rounded_md(),
            );
        }
        body.child(match self.page {
            Page::Home => self.home(c, w, cx),
            Page::Expenses => self.expenses(c, cx),
            Page::Categories => self.categories(c),
            Page::Plans => self.plans(c, cx),
            Page::Settings => self.settings(c, cx),
            Page::About => self.about(c, cx),
            Page::Notes => self.notes(c),
        })
    }
}
impl Render for Pocket {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.palette(w);
        let base = row()
            .size_full()
            .items_start()
            .bg(rgb(c.bg))
            .text_color(rgb(c.ink))
            .font_family("Source Sans 3")
            .child(self.sidebar(cx))
            .child(
                div()
                    .id(("page", self.page as usize))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(self.render_main(c, w, cx)),
            );
        if let Some(kind) = self.form.clone() {
            div()
                .size_full()
                .relative()
                .child(base.occlude())
                .child(self.dialog(kind, c, cx))
        } else {
            div().size_full().child(base)
        }
    }
}
fn main() {
    Application::new().with_assets(Assets).run(|cx| {
        cx.text_system()
            .add_fonts(vec![
                std::borrow::Cow::Borrowed(include_bytes!(
                    "../assets/fonts/SourceSans3-Regular.ttf"
                )),
                std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/SourceSans3-Bold.ttf")),
            ])
            .expect("Fontes incorporadas inválidas");
        gpui_component::init(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1280.), px(800.)),
                cx,
            ))),
            window_min_size: Some(size(px(790.), px(560.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Open Pocket".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, |w, cx| match Store::open() {
            Ok(store) => {
                editor::apply_theme(&store.data().settings.theme, w, cx);
                let app = cx.new(|cx| Pocket::new(store, w, cx));
                cx.new(|cx| Root::new(app, w, cx))
            }
            Err(error) => {
                let view = cx.new(|_| StartupError(error));
                cx.new(|cx| Root::new(view, w, cx))
            }
        })
        .expect("Não foi possível abrir a janela do Open Pocket");
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true);
    });
}
struct StartupError(String);
impl Render for StartupError {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        col().p_8().gap_4().child("Não foi possível abrir seus dados").child(self.0.clone()).child("Feche outras janelas do Open Pocket e verifique se você pode gravar na pasta do executável.")
    }
}
