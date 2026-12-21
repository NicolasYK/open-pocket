#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(target_os = "linux")]
mod app_icon;
mod design;
mod editor;
mod finance;
mod pages;
mod period;
mod tutorial;
use chrono::{Datelike, NaiveDate};
use design::*;
use finance::{Palette, Store, Summary, Theme, today};
use gpui::{prelude::*, *};
use gpui_component::{Root, input::InputState};
use std::path::PathBuf;
const PAGE_SIZE: usize = 10;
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
    Reports,
    Calendar,
    Tutorial,
    Settings,
    Income,
    Notes,
}
impl Page {
    const ALL: [Self; 10] = [
        Self::Home,
        Self::Income,
        Self::Expenses,
        Self::Categories,
        Self::Plans,
        Self::Reports,
        Self::Calendar,
        Self::Settings,
        Self::Tutorial,
        Self::Notes,
    ];
    fn title(self) -> &'static str {
        match self {
            Self::Home => "Visão geral",
            Self::Expenses => "Despesas",
            Self::Categories => "Categorias",
            Self::Plans => "Recorrentes",
            Self::Reports => "Relatórios",
            Self::Calendar => "Calendário",
            Self::Tutorial => "Tutorial",
            Self::Settings => "Configurações",
            Self::Income => "Receitas",
            Self::Notes => "Notas de atualização",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Expenses => "expenses",
            Self::Categories => "category",
            Self::Plans => "repeat",
            Self::Reports => "reports",
            Self::Calendar => "calendar-page",
            Self::Tutorial => "guide",
            Self::Settings => "settings",
            Self::Income => "income",
            Self::Notes => "notes",
        }
    }
}
#[derive(Clone)]
enum Form {
    Expense,
    Income,
    Category,
    Rename(u64),
    RemoveCategory(u64, usize, usize),
    Plan,
    ConfirmPlan(finance::PlanPreview),
    Calendar(i32),
    Settings,
    Tutorial(usize),
    Delete(u64, bool),
    Restore(PathBuf),
}
struct Pocket {
    store: Store,
    sum: Summary,
    date: NaiveDate,
    clock: NaiveDate,
    reports: finance::Reports,
    report_year: i32,
    annual: bool,
    report_point: Option<NaiveDate>,
    receipts: bool,
    prefs: Vec<Entity<InputState>>,
    last_day: bool,
    search: Entity<InputState>,
    overlay: FocusHandle,
    page: Page,
    form: Option<Form>,
    fields: Vec<Entity<InputState>>,
    category: u64,
    chosen_icon: Option<&'static str>,
    destination: Option<u64>,
    lesson: usize,
    installments: bool,
    chart_end: NaiveDate,
    paused: bool,
    pulse_pending: std::rc::Rc<std::cell::Cell<bool>>,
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

        let sum = store.summary(date);
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(60))
                    .await;
                if weak
                    .update(cx, |this, cx| {
                        let now = today();
                        if now != this.clock {
                            (this.date, this.chart_end) =
                                period::chart_dates(this.date, this.chart_end, this.clock, now);
                            this.clock = now;
                            if let Err(e) = this.store.refresh(now) {
                                this.notice = e;
                            }
                            this.sync();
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
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar lançamento"));
        cx.subscribe(
            &search,
            |s, _, _: &gpui_component::input::InputEvent, cx| {
                s.shown = PAGE_SIZE;
                cx.notify()
            },
        )
        .detach();
        let overlay = cx.focus_handle();
        if first {
            window.focus(&overlay);
        }
        Self {
            overlay,
            search,
            prefs: Self::preferences(&store, window, cx),
            last_day: store.data().settings.pay_day == 0,
            clock: date,
            reports: store.reports(date),
            report_year: date.year(),
            annual: false,
            report_point: None,
            receipts: false,
            store,
            sum,
            date,
            page: Page::Home,
            form: first.then_some(Form::Tutorial(0)),
            fields: vec![],
            category,
            chosen_icon: None,
            destination: None,
            lesson: 0,
            installments: false,
            chart_end: date,
            paused: false,
            pulse_pending: Default::default(),
            notice: String::new(),
            error: String::new(),
            grouped: false,
            shown: PAGE_SIZE,
            backups: vec![],
            show_license: false,
            checking: false,
        }
    }
    fn sync(&mut self) {
        self.sum = self.store.summary(self.date);
        self.reports = self.store.reports(self.clock);
    }
    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.form.is_some() {
            return;
        }
        if matches!(page, Page::Reports | Page::Calendar) {
            self.report_year = self.date.year();
        }
        self.report_point = None;
        self.page = page;
        self.notice.clear();
        self.form = None;
        self.shown = if page == Page::Reports { 50 } else { PAGE_SIZE };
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
        .tinted(self.store.data().settings.palette)
    }
    fn sidebar(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let nav = |page: Page, cx: &mut Context<Self>| {
            let active = self.page == page;
            row()
                .id(page.icon())
                .tab_index(0)
                .tab_stop(self.form.is_none())
                .h(px(40.))
                .rounded(px(8.))
                .px(px(13.))
                .gap(px(12.))
                .cursor_pointer()
                .when(active, |s| {
                    s.bg(rgb(c.wash))
                        .text_color(rgb(c.accent))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .hover(|s| s.bg(rgb(c.wash)))
                .border_1()
                .border_color(rgba(0))
                .focus(|s| s.border_color(rgb(c.ink)))
                .child(icon(
                    match page {
                        Page::Calendar => "calendar",
                        Page::Tutorial => "guide",
                        _ => page.icon(),
                    },
                    18.,
                    if active { c.accent } else { c.sub },
                ))
                .when(page == Page::Notes, |s| {
                    s.border_t_1().border_color(rgb(c.line))
                })
                .child(if page == Page::Notes {
                    format!("Versão {VERSION}     ›")
                } else {
                    page.title().into()
                })
                .on_click(cx.listener(move |app, _, _, cx| app.go(page, cx)))
                .on_key_down(cx.listener(move |app, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.key == "enter" {
                        app.go(page, cx)
                    }
                }))
        };
        col()
            .w(px(220.))
            .h_full()
            .flex_none()
            .bg(rgb(c.card))
            .border_r_1()
            .border_color(rgb(c.line))
            .text_color(rgb(c.ink))
            .text_size(px(15.))
            .px(px(12.))
            .py(px(32.))
            .gap(px(5.))
            .child(
                row()
                    .pl(px(8.))
                    .gap(px(10.))
                    .mb(px(28.))
                    .child(brand(34.))
                    .child(label("Open Pocket", 19., c.ink).font_weight(FontWeight::BOLD)),
            )
            .children(Page::ALL[..7].iter().map(|p| nav(*p, cx)))
            .child(div().flex_1())
            .children(Page::ALL[7..].iter().map(|p| nav(*p, cx)))
    }
    fn render_main(&self, c: Colors, w: &Window, cx: &mut Context<Self>) -> Div {
        let mut header = row()
            .min_h(px(44.))
            .w_full()
            .flex_wrap()
            .gap_3()
            .child(
                label(
                    self.page.title(),
                    if w.viewport_size().width < px(880.) {
                        25.
                    } else {
                        30.
                    },
                    c.ink,
                )
                .font_weight(FontWeight::BOLD),
            )
            .child(div().flex_1());
        if matches!(self.page, Page::Home | Page::Expenses | Page::Categories) {
            header = header.child(self.period_picker(c, cx));
        }
        if self.page == Page::Calendar || (self.page == Page::Reports && !self.annual) {
            header = header.child(self.year_picker(c, cx));
        }
        if self.page == Page::Tutorial {
            header = header.child(
                button(
                    "leave-guide",
                    "Sair do tutorial",
                    false,
                    c,
                    cx,
                    |s, _, cx| s.go(Page::Home, cx),
                )
                .border_color(rgba(0))
                .text_color(rgb(c.accent))
                .bg(rgb(c.bg)),
            );
        }
        if self.page == Page::Home {
            header = header.child(
                button("add-income", "", false, c, cx, |s, w, cx| {
                    s.edit(Form::Income, w, cx)
                })
                .h(px(44.))
                .gap_2()
                .child(icon("plus", 17., c.accent))
                .child("Nova receita"),
            );
        }
        let action = match self.page {
            Page::Income => Some(("Nova receita", Form::Income)),
            Page::Home | Page::Expenses | Page::Reports | Page::Calendar => {
                Some(("Nova despesa", Form::Expense))
            }
            Page::Categories => Some(("Nova categoria", Form::Category)),
            Page::Plans => Some(("Novo compromisso", Form::Plan)),
            _ => None,
        };
        if let Some((title, kind)) = action {
            header = header.child(
                button("create", "", true, c, cx, move |s, w, cx| {
                    s.edit(kind.clone(), w, cx)
                })
                .h(px(44.))
                .gap_2()
                .child(icon("plus", 17., c.card))
                .child(title)
                .min_w(px(148.)),
            );
        }
        let mut body = col().p(px(32.)).gap(px(24.)).child(header);
        if let Some(msg) = self.store.schedule_warning() {
            body = body.child(label(msg.to_owned(), 15., c.negative));
        }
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
            Page::Categories => self.categories(c, w, cx),
            Page::Calendar => self.calendar_page(c, cx),
            Page::Tutorial => self.guide(c, w, cx),
            Page::Plans => self.plans(c, cx),
            Page::Reports => self.report_list(c, cx),
            Page::Settings => self.settings(c, w, cx),
            Page::Income => self.income_page(c, w, cx),
            Page::Notes => self.notes(c),
        })
    }
}
impl Render for Pocket {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut c = self.palette(w);
        c.interactive = self.form.is_none();
        let base = row()
            .size_full()
            .items_start()
            .bg(rgb(c.bg))
            .text_color(rgb(c.ink))
            .font_family("Source Sans 3")
            .child(self.sidebar(c, cx))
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
            div().size_full().relative().child(base.occlude()).child(
                self.dialog(
                    kind,
                    Colors {
                        interactive: true,
                        ..c
                    },
                    cx,
                )
                .track_focus(&self.overlay)
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.key == "escape" && !matches!(s.form, Some(Form::Tutorial(_))) {
                        s.form = None;
                        s.fields.clear();
                        cx.notify();
                    }
                })),
            )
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
            app_id: Some("open-pocket".into()),
            window_min_size: Some(size(px(790.), px(560.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Open Pocket".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, |w, cx| match Store::open() {
            Ok(store) => {
                #[cfg(target_os = "linux")]
                let _ = app_icon::set();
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
