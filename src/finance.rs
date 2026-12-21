use chrono::{Datelike, Local, Months, NaiveDate};
use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, String>;
const DATA: &str = "open-pocket.sqlite3";
pub const CATEGORY_ICONS: [&str; 17] = [
    "meal",
    "basket",
    "leisure",
    "house",
    "health",
    "transit",
    "other",
    "wifi",
    "coffee",
    "bank",
    "repeat",
    "custom",
    "pet",
    "gift",
    "service",
    "education",
    "care",
];
const FORMAT: u16 = 1;
const LIMIT: u64 = 64 * 1024 * 1024;

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn parse_date(input: &str) -> Result<NaiveDate> {
    const ERROR: &str = "Informe a data no formato dd/mm/aaaa.";
    let date = NaiveDate::parse_from_str(input, "%d/%m/%Y").map_err(|_| ERROR)?;
    if !valid_date(date) || date.format("%d/%m/%Y").to_string() != input {
        return Err(ERROR.into());
    }
    Ok(date)
}

pub fn brl(amount: impl Into<i128>) -> String {
    let amount = amount.into();
    let cents = amount.unsigned_abs();
    let digits = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    let sign = if amount < 0 { "−" } else { "" };
    format!("{sign}R$ {grouped},{:02}", cents % 100)
}

/// Accepts whole reais or a Brazilian monetary amount, with optional thousands separators.
pub fn parse_brl(input: &str) -> Result<i64> {
    let value = input
        .trim()
        .strip_prefix("R$")
        .unwrap_or(input.trim())
        .trim();
    let (whole, fraction) = value.split_once(',').unwrap_or((value, ""));
    let error = || "Informe um valor em reais, por exemplo 1.234,56.".to_string();
    let mut groups = whole.split('.');
    let first = groups.next().ok_or_else(error)?;
    if first.is_empty()
        || !first.bytes().all(|c| c.is_ascii_digit())
        || (whole.contains('.') && first.len() > 3)
        || groups.any(|g| g.len() != 3 || !g.bytes().all(|c| c.is_ascii_digit()))
        || fraction.len() > 2
        || !fraction.bytes().all(|c| c.is_ascii_digit())
        || (value.contains(',') && fraction.is_empty())
    {
        return Err(error());
    }
    let reais: i64 = whole.replace('.', "").parse().map_err(|_| error())?;
    let cents = match fraction.len() {
        0 => 0,
        1 => i64::from(fraction.as_bytes()[0] - b'0') * 10,
        _ => fraction.parse().map_err(|_| error())?,
    };
    reais
        .checked_mul(100)
        .and_then(|v| v.checked_add(cents))
        .ok_or_else(error)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Palette {
    #[default]
    Jade,
    Oceano,
    Iris,
    Retro,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub income: i64,
    /// Zero means the last calendar day. Shorter months clamp other days.
    pub pay_day: u8,
    pub reserve: i64,
    pub theme: Theme,
    #[serde(default)]
    pub palette: Palette,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            income: 0,
            pay_day: 1,
            reserve: 0,
            theme: Theme::System,
            palette: Palette::default(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: u64,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub name: String,
    pub amount: i64,
    pub date: NaiveDate,
    pub category: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub id: u64,
    pub name: String,
    pub category: u64,
    /// Total purchase price for installments, monthly charge otherwise.
    pub amount: i64,
    pub first: NaiveDate,
    pub installments: Option<u16>,
    pub posted: u16,
}

#[derive(Clone, Debug)]
pub struct PlanPreview {
    pub plan: Plan,
    pub count: u16,
    pub total: i128,
}

impl PlanPreview {
    // Count from the original day, matching next_due even after short months.
    fn new(plan: Plan, now: NaiveDate) -> Result<Self> {
        let months =
            (now.year() - plan.first.year()) * 12 + now.month() as i32 - plan.first.month() as i32;
        let mut count = 0;
        if months >= 0 {
            let months = months as u32;
            let due = plan.first.checked_add_months(Months::new(months));
            count = months + u32::from(due.is_some_and(|d| d <= now));
        }
        let total = if let Some(n) = plan.installments {
            count = count.min(u32::from(n));
            let n = i64::from(n);
            let k = i64::from(count);
            i128::from((plan.amount / n) * k + k.min(plan.amount % n))
        } else {
            i128::from(plan.amount) * i128::from(count)
        };
        Ok(Self {
            plan,
            count: count
                .try_into()
                .map_err(|_| "Limite de recorrências atingido.")?,
            total,
        })
    }
}

impl Plan {
    pub fn amount_at(&self, index: u16) -> i64 {
        let count = i64::from(self.installments.unwrap_or(1));
        self.amount / count + i64::from(i64::from(index) < self.amount % count)
    }

    pub fn next_due(&self) -> Option<NaiveDate> {
        if self.installments.is_some_and(|n| self.posted >= n) {
            return None;
        }
        self.first
            .checked_add_months(Months::new(u32::from(self.posted)))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ledger {
    version: u16,
    next_id: u64,
    // First day of the next month awaiting salary. None means automatic income is off.
    salary_month: Option<NaiveDate>,
    last_salary_month: Option<NaiveDate>,
    pub categories: Vec<Category>,
    pub entries: Vec<Entry>,
    pub plans: Vec<Plan>,
    pub settings: Settings,
    pub tutorial_done: bool,
}

pub struct Summary {
    pub balance: i64,
    pub expenses: i64,
    pub income: i64,
    pub recent: Vec<Entry>,
    pub latest: Vec<Entry>,
    pub categories: Vec<(Category, i64)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Report {
    pub start: NaiveDate,
    pub income: i64,
    pub expenses: i64,
    /// Closing balance, including all previous periods.
    pub balance: i64,
}

impl Report {
    fn empty(start: NaiveDate) -> Self {
        Self {
            start,
            income: 0,
            expenses: 0,
            balance: 0,
        }
    }

    pub fn savings(&self) -> i64 {
        self.income - self.expenses
    }
}

/// Both series run newest first, including periods without entries.
#[derive(Default)]
pub struct Reports {
    pub monthly: Vec<Report>,
    pub yearly: Vec<Report>,
}

fn month_start(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("valid first day")
}

pub fn month_end(month: NaiveDate, today: NaiveDate) -> NaiveDate {
    month_start(month)
        .checked_add_months(Months::new(1))
        .and_then(|next| next.pred_opt())
        .unwrap_or(today)
        .min(today)
}

fn label(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err("Use um nome com 1 a 120 caracteres em uma linha.".into());
    }
    Ok(name.to_owned())
}

fn valid_date(date: NaiveDate) -> bool {
    (1..=9999).contains(&date.year())
}

const V4_CATEGORIES: [&str; 6] = [
    "Pet",
    "Presentes",
    "Serviços",
    "Educação",
    "Cuidados pessoais",
    "Internet",
];

impl Default for Ledger {
    fn default() -> Self {
        let names = [
            "Moradia",
            "Alimentação",
            "Transporte",
            "Saúde",
            "Lazer",
            "Outros",
        ];
        let categories = names
            .iter()
            .chain(&V4_CATEGORIES)
            .enumerate()
            .map(|(i, name)| Category {
                id: i as u64 + 1,
                name: (*name).into(),
                icon: None,
            })
            .collect();
        Self {
            version: FORMAT,
            next_id: (names.len() + V4_CATEGORIES.len()) as u64 + 1,
            salary_month: None,
            last_salary_month: None,
            categories,
            entries: Vec::new(),
            plans: Vec::new(),
            tutorial_done: false,
            settings: Settings::default(),
        }
    }
}

impl Ledger {
    // Stage only settings, categories, plans, and newly created entries in a transaction.
    fn stage(&self) -> Self {
        Self {
            version: self.version,
            next_id: self.next_id,
            salary_month: self.salary_month,
            last_salary_month: self.last_salary_month,
            categories: self.categories.clone(),
            entries: Vec::new(),
            plans: self.plans.clone(),
            settings: self.settings.clone(),
            tutorial_done: self.tutorial_done,
        }
    }

    fn id(&mut self) -> Result<u64> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or("Limite de lançamentos atingido.")?;
        Ok(id)
    }

    fn push_entry(
        &mut self,
        name: String,
        amount: i64,
        date: NaiveDate,
        category: Option<u64>,
    ) -> Result<()> {
        let id = self.id()?;
        self.entries.push(Entry {
            id,
            name,
            amount,
            date,
            category,
        });
        Ok(())
    }

    fn reconcile(&mut self, now: NaiveDate) -> Result<bool> {
        let mut changed = false;
        while let Some(month) = self.salary_month.filter(|m| *m <= now) {
            let next = month
                .checked_add_months(Months::new(1))
                .ok_or("Mês fora do intervalo.")?;
            let end = next.pred_opt().ok_or("Mês fora do intervalo.")?;
            let chosen = u32::from(self.settings.pay_day);
            let due = if chosen == 0 {
                end
            } else {
                month.with_day(chosen.min(end.day())).unwrap()
            };
            if due > now {
                break;
            }
            self.push_entry("Renda mensal".into(), self.settings.income, due, None)?;
            self.last_salary_month = Some(month);
            self.salary_month = Some(next);
            changed = true;
        }
        for i in 0..self.plans.len() {
            while let Some(due) = self.plans[i].next_due().filter(|d| *d <= now) {
                let plan = &mut self.plans[i];
                let amount = plan.amount_at(plan.posted);
                plan.posted = plan
                    .posted
                    .checked_add(1)
                    .ok_or("Limite de recorrências atingido.")?;
                let name = match plan.installments {
                    Some(n) => format!("{} ({}/{n})", plan.name, plan.posted),
                    None => plan.name.clone(),
                };
                let category = plan.category;
                self.push_entry(name, amount, due, Some(category))?;
                changed = true;
            }
        }
        Ok(changed)
    }

    fn validate(&self) -> Result<()> {
        if self.next_id > i64::MAX as u64 || self.next_id == 0 {
            return Err("Limite de identificadores excedido.".into());
        }
        if self.version != FORMAT {
            return Err("Versão do arquivo de dados incompatível.".into());
        }
        if self.settings.income < 0
            || self.settings.reserve < 0
            || self.settings.pay_day > 31
            || (self.settings.income == 0) != self.salary_month.is_none()
            || self
                .salary_month
                .into_iter()
                .chain(self.last_salary_month)
                .any(|m| !valid_date(m) || m.day() != 1)
            || self
                .salary_month
                .zip(self.last_salary_month)
                .is_some_and(|(next, last)| next <= last)
        {
            return Err("Confira a renda, a reserva e o dia de recebimento.".into());
        }
        if self.categories.is_empty() {
            return Err("Mantenha pelo menos uma categoria.".into());
        }
        let mut ids = HashSet::new();
        for id in self
            .categories
            .iter()
            .map(|c| c.id)
            .chain(self.entries.iter().map(|e| e.id))
            .chain(self.plans.iter().map(|p| p.id))
        {
            if id == 0 || id >= self.next_id || !ids.insert(id) {
                return Err("O arquivo contém identificadores inconsistentes.".into());
            }
        }
        let categories: HashSet<_> = self.categories.iter().map(|c| c.id).collect();
        let mut names = HashSet::new();
        for c in &self.categories {
            if c.icon
                .as_deref()
                .is_some_and(|icon| !CATEGORY_ICONS.contains(&icon))
            {
                return Err("Escolha um ícone de categoria válido.".into());
            }
            if !names.insert(label(&c.name)?.to_lowercase()) {
                return Err("Já existe uma categoria com esse nome.".into());
            }
        }
        for p in &self.plans {
            label(&p.name)?;
            if !valid_date(p.first)
                || p.amount <= 0
                || !categories.contains(&p.category)
                || p.installments
                    .is_some_and(|n| n == 0 || i64::from(n) > p.amount || p.posted > n)
            {
                return Err(
                    "Confira a categoria, a data, o valor e a quantidade de parcelas.".into(),
                );
            }
        }
        let mut income = 0i64;
        let mut expense = 0i64;
        for e in &self.entries {
            if e.name.trim().is_empty()
                || e.name.chars().count() > 140
                || e.name.chars().any(char::is_control)
                || !valid_date(e.date)
                || e.amount <= 0
                || e.category.is_some_and(|id| !categories.contains(&id))
            {
                return Err(
                    "Confira a descrição, a data, a categoria e o valor positivo do lançamento."
                        .into(),
                );
            }
            let total = if e.category.is_some() {
                &mut expense
            } else {
                &mut income
            };
            *total = total
                .checked_add(e.amount)
                .ok_or("O total excede o limite monetário.")?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct HistoryIndex {
    // Only occupied months need a bucket. Closing balances are computed on demand
    // so backdated entries never require rewriting subsequent months.
    months: BTreeMap<NaiveDate, Report>,
    expenses: BTreeMap<(NaiveDate, u64), usize>,
    incomes: BTreeMap<(NaiveDate, u64), usize>,
    by_id: HashMap<u64, usize>,
    expense_total: i64,
    income_total: i64,
}

impl HistoryIndex {
    fn build(entries: &[Entry]) -> Self {
        let mut index = Self::default();
        for (pos, e) in entries.iter().enumerate() {
            index.insert(e, pos);
        }
        index
    }

    fn set_position(&mut self, e: &Entry, pos: usize) {
        let dates = if e.category.is_some() {
            &mut self.expenses
        } else {
            &mut self.incomes
        };
        dates.insert((e.date, e.id), pos);
        self.by_id.insert(e.id, pos);
    }

    fn insert(&mut self, e: &Entry, pos: usize) {
        self.set_position(e, pos);
        let start = month_start(e.date);
        let month = self
            .months
            .entry(start)
            .or_insert_with(|| Report::empty(start));
        if e.category.is_some() {
            self.expense_total += e.amount;
            month.expenses += e.amount;
        } else {
            self.income_total += e.amount;
            month.income += e.amount;
        }
    }

    fn remove(&mut self, e: &Entry) {
        self.by_id.remove(&e.id);
        let start = month_start(e.date);
        let month = self.months.get_mut(&start).expect("indexed month");
        if e.category.is_some() {
            self.expenses.remove(&(e.date, e.id));
            self.expense_total -= e.amount;
            month.expenses -= e.amount;
        } else {
            self.incomes.remove(&(e.date, e.id));
            self.income_total -= e.amount;
            month.income -= e.amount;
        }
        if month.income == 0 && month.expenses == 0 {
            self.months.remove(&start);
        }
    }

    fn reports(&self, ledger: &Ledger, today: NaiveDate) -> Reports {
        let mut reports = Reports::default();
        let current = month_start(today);
        let mut months = self.months.values().copied().peekable();
        let mut start = months.peek().map_or(current, |m| m.start.min(current));
        let mut balance = 0;
        loop {
            let mut month = months
                .next_if(|m| m.start == start)
                .unwrap_or_else(|| Report::empty(start));
            if start == current {
                // An imported ledger or a clock change may put entries after today.
                let next = current + Months::new(1);
                let future = |dates: &BTreeMap<_, usize>| -> i64 {
                    dates
                        .range((today, u64::MAX)..(next, 0))
                        .map(|(_, i)| ledger.entries[*i].amount)
                        .sum()
                };
                month.income -= future(&self.incomes);
                month.expenses -= future(&self.expenses);
            }
            balance += month.savings();
            month.balance = balance;
            reports.monthly.push(month);
            if reports
                .yearly
                .last()
                .is_none_or(|y| y.start.year() != start.year())
            {
                reports
                    .yearly
                    .push(Report::empty(start.with_month(1).unwrap()));
            }
            let year = reports.yearly.last_mut().unwrap();
            year.income += month.income;
            year.expenses += month.expenses;
            year.balance = balance;
            if start == current {
                break;
            }
            start = start + Months::new(1);
        }
        reports.monthly.reverse();
        reports.yearly.reverse();
        reports
    }

    fn summary(&self, ledger: &Ledger, as_of: NaiveDate) -> Summary {
        let end = (as_of, u64::MAX);
        let start = (month_start(as_of), 0);
        let entries = &ledger.entries;
        let opening: i64 = self.months.range(..start.0).map(|(_, m)| m.savings()).sum();
        let income = self
            .incomes
            .range(start..=end)
            .map(|(_, i)| entries[*i].amount)
            .sum();
        let mut expenses = 0;
        let mut totals = HashMap::<u64, i64>::new();
        let recent: Vec<_> = self
            .expenses
            .range(start..=end)
            .rev()
            .map(|(_, i)| {
                let e = &entries[*i];
                expenses += e.amount;
                *totals
                    .entry(e.category.expect("expense category"))
                    .or_default() += e.amount;
                e.clone()
            })
            .collect();
        let mut categories: Vec<_> = ledger
            .categories
            .iter()
            .map(|c| (c.clone(), totals.get(&c.id).copied().unwrap_or(0)))
            .collect();
        categories.sort_by(|(a, x), (b, y)| y.cmp(x).then_with(|| a.name.cmp(&b.name)));
        Summary {
            balance: opening + (income - expenses),
            expenses,
            income,
            latest: recent.iter().take(5).cloned().collect(),
            recent,
            categories,
        }
    }
}

pub struct Store {
    dir: PathBuf,
    db: Connection,
    ledger: Ledger,
    history: HistoryIndex,
    schedule_warning: Option<String>,
    _lock: File,
}

const SCHEMA_V1: &str = "
    CREATE TABLE preferences (
        singleton INTEGER PRIMARY KEY CHECK(singleton = 1), next_id INTEGER NOT NULL,
        salary_month TEXT, last_salary_month TEXT, income INTEGER NOT NULL,
        pay_day INTEGER NOT NULL, reserve INTEGER NOT NULL, theme TEXT NOT NULL,
        tutorial_done INTEGER NOT NULL
    );
    CREATE TABLE categories(id INTEGER PRIMARY KEY, name TEXT NOT NULL);
    CREATE TABLE entries(
        id INTEGER PRIMARY KEY, name TEXT NOT NULL, amount INTEGER NOT NULL,
        date TEXT NOT NULL, category INTEGER REFERENCES categories(id) DEFERRABLE INITIALLY DEFERRED
    );
    CREATE TABLE plans(
        id INTEGER PRIMARY KEY, name TEXT NOT NULL,
        category INTEGER NOT NULL REFERENCES categories(id) DEFERRABLE INITIALLY DEFERRED,
        amount INTEGER NOT NULL, first TEXT NOT NULL, installments INTEGER, posted INTEGER NOT NULL
    );
    PRAGMA user_version=1;
";

const MIGRATE_V2: &str = "
    ALTER TABLE categories ADD COLUMN icon TEXT;
    PRAGMA user_version=2;
";

const MIGRATE_V3: &str = "
    ALTER TABLE preferences ADD COLUMN palette TEXT NOT NULL DEFAULT 'jade';
    PRAGMA user_version=3;
";

fn db_error(e: rusqlite::Error) -> String {
    format!("Não foi possível acessar o banco de dados local: {e}")
}

fn load_db(db: &Connection) -> rusqlite::Result<Ledger> {
    let mut ledger = db.query_row(
        "SELECT next_id,salary_month,last_salary_month,income,pay_day,reserve,theme,tutorial_done,palette FROM preferences WHERE singleton=1",
        [],
        |r| {
            let theme_name: String = r.get(6)?;
            let theme = match theme_name.as_str() {
                "light" => Theme::Light, "dark" => Theme::Dark, "system" => Theme::System,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            let palette = match r.get::<_, String>(8)?.as_str() {
                "jade" => Palette::Jade, "oceano" => Palette::Oceano, "iris" => Palette::Iris,
                "retro" => Palette::Retro,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            Ok(Ledger {
                version: FORMAT, next_id: r.get::<_,i64>(0)? as u64, salary_month: r.get(1)?, last_salary_month: r.get(2)?,
                settings: Settings { income: r.get(3)?, pay_day: r.get(4)?, reserve: r.get(5)?, theme, palette },
                tutorial_done: r.get(7)?, categories: Vec::new(), entries: Vec::new(), plans: Vec::new(),
            })
        },
    )?;
    ledger.categories = db
        .prepare("SELECT id,name,icon FROM categories ORDER BY id")?
        .query_map([], |r| {
            Ok(Category {
                id: r.get::<_, i64>(0)? as u64,
                name: r.get(1)?,
                icon: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    ledger.entries = db
        .prepare("SELECT id,name,amount,date,category FROM entries ORDER BY id")?
        .query_map([], |r| {
            Ok(Entry {
                id: r.get::<_, i64>(0)? as u64,
                name: r.get(1)?,
                amount: r.get(2)?,
                date: r.get(3)?,
                category: r.get::<_, Option<i64>>(4)?.map(|id| id as u64),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    ledger.plans = db
        .prepare("SELECT id,name,category,amount,first,installments,posted FROM plans ORDER BY id")?
        .query_map([], |r| {
            Ok(Plan {
                id: r.get::<_, i64>(0)? as u64,
                name: r.get(1)?,
                category: r.get::<_, i64>(2)? as u64,
                amount: r.get(3)?,
                first: r.get(4)?,
                installments: r.get(5)?,
                posted: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ledger)
}

// Touch only changed rows so a new expense never rewrites the entire history on disk.
fn sync_rows<T: PartialEq>(
    tx: &Transaction,
    old: &[T],
    new: &[T],
    id: impl Fn(&T) -> u64,
    delete: &str,
    mut write: impl FnMut(&T) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    let mut previous: HashMap<_, _> = old.iter().map(|row| (id(row), row)).collect();
    for row in new {
        if previous.remove(&id(row)) != Some(row) {
            write(row)?;
        }
    }
    let mut statement = tx.prepare_cached(delete)?;
    for key in previous.keys() {
        statement.execute([*key as i64])?;
    }
    Ok(())
}

fn persist(
    tx: &Transaction,
    old: Option<&Ledger>,
    new: &Ledger,
    append_entries: bool,
) -> rusqlite::Result<()> {
    let settings = &new.settings;
    let theme = match settings.theme {
        Theme::Light => "light",
        Theme::Dark => "dark",
        Theme::System => "system",
    };
    let palette = match settings.palette {
        Palette::Jade => "jade",
        Palette::Oceano => "oceano",
        Palette::Iris => "iris",
        Palette::Retro => "retro",
    };
    tx.execute(
        "INSERT OR REPLACE INTO preferences(singleton,next_id,salary_month,last_salary_month,income,pay_day,reserve,theme,tutorial_done,palette) VALUES(1,?,?,?,?,?,?,?,?,?)",
        params![new.next_id as i64, new.salary_month, new.last_salary_month, settings.income, settings.pay_day, settings.reserve, theme, new.tutorial_done, palette],
    )?;
    let mut categories =
        tx.prepare_cached("INSERT OR REPLACE INTO categories(id,name,icon) VALUES(?,?,?)")?;
    sync_rows(
        tx,
        old.map(|l| l.categories.as_slice()).unwrap_or_default(),
        &new.categories,
        |c| c.id,
        "DELETE FROM categories WHERE id=?",
        |c| {
            categories
                .execute(params![c.id as i64, c.name, c.icon])
                .map(|_| ())
        },
    )?;
    let mut entries = tx.prepare_cached(
        "INSERT OR REPLACE INTO entries(id,name,amount,date,category) VALUES(?,?,?,?,?)",
    )?;
    sync_rows(
        tx,
        old.filter(|_| !append_entries)
            .map(|l| l.entries.as_slice())
            .unwrap_or_default(),
        &new.entries,
        |e| e.id,
        "DELETE FROM entries WHERE id=?",
        |e| {
            entries
                .execute(params![
                    e.id as i64,
                    e.name,
                    e.amount,
                    e.date,
                    e.category.map(|id| id as i64)
                ])
                .map(|_| ())
        },
    )?;
    let mut plans = tx.prepare_cached("INSERT OR REPLACE INTO plans(id,name,category,amount,first,installments,posted) VALUES(?,?,?,?,?,?,?)")?;
    sync_rows(
        tx,
        old.map(|l| l.plans.as_slice()).unwrap_or_default(),
        &new.plans,
        |p| p.id,
        "DELETE FROM plans WHERE id=?",
        |p| {
            plans
                .execute(params![
                    p.id as i64,
                    p.name,
                    p.category as i64,
                    p.amount,
                    p.first,
                    p.installments,
                    p.posted
                ])
                .map(|_| ())
        },
    )
}

fn read_ledger(path: &Path) -> Result<Ledger> {
    let file = File::open(path).map_err(|e| format!("Falha ao abrir {}: {e}", path.display()))?;
    if file.metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("O arquivo excede o limite de 64 MiB.".into());
    }
    let ledger: Ledger = serde_json::from_reader(BufReader::new(file))
        .map_err(|e| format!("Dados inválidos: {e}"))?;
    ledger.validate()?;
    Ok(ledger)
}

fn write_backup(dir: &Path, path: &Path, ledger: &Ledger) -> Result<()> {
    let mut temp = NamedTempFile::new_in(dir)
        .map_err(|e| format!("Não foi possível gravar na pasta do aplicativo: {e}"))?;
    {
        let mut writer = std::io::BufWriter::new(temp.as_file_mut());
        serde_json::to_writer(&mut writer, ledger).map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
    }
    if temp.as_file().metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("Os dados excedem o limite de 64 MiB.".into());
    }
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    temp.persist_noclobber(path)
        .map_err(|e| format!("Não foi possível salvar {}: {}", path.display(), e.error))?;
    Ok(())
}

impl Store {
    pub fn open() -> Result<Self> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = exe
            .parent()
            .ok_or("Não foi possível localizar a pasta do executável.")?;
        Self::open_in(dir, today())
    }

    fn open_in(dir: &Path, now: NaiveDate) -> Result<Self> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("open-pocket.lock"))
            .map_err(|e| format!("Escolha uma pasta com permissão de escrita: {e}"))?;
        lock.try_lock().map_err(|e| {
            format!("Não foi possível bloquear os dados. Feche outras janelas do Open Pocket: {e}")
        })?;
        let mut db = Connection::open(dir.join(DATA)).map_err(db_error)?;
        db.execute_batch("PRAGMA temp_store=MEMORY; PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;").map_err(db_error)?;
        let version: u16 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db_error)?;
        let ledger = match version {
            0..=3 => {
                let tx = db.transaction().map_err(db_error)?;
                if version == 0 {
                    tx.execute_batch(SCHEMA_V1).map_err(db_error)?;
                }
                if version < 2 {
                    tx.execute_batch(MIGRATE_V2).map_err(db_error)?;
                }
                if version < 3 {
                    tx.execute_batch(MIGRATE_V3).map_err(db_error)?;
                }
                let ledger = if version == 0 {
                    let ledger = Ledger::default();
                    ledger.validate()?;
                    persist(&tx, None, &ledger, false).map_err(db_error)?;
                    ledger
                } else {
                    let mut ledger = load_db(&tx).map_err(db_error)?;
                    ledger.validate()?;
                    let previous = ledger.stage();
                    for name in V4_CATEGORIES {
                        if ledger.next_id == i64::MAX as u64 {
                            break;
                        }
                        let key = name.to_lowercase();
                        if ledger
                            .categories
                            .iter()
                            .any(|c| c.name.trim().to_lowercase() == key)
                        {
                            continue;
                        }
                        let id = ledger.id()?;
                        ledger.categories.push(Category {
                            id,
                            name: name.into(),
                            icon: None,
                        });
                    }
                    let changes = ledger.stage();
                    changes.validate()?;
                    persist(&tx, Some(&previous), &changes, true).map_err(db_error)?;
                    ledger
                };
                tx.execute_batch("PRAGMA user_version=4")
                    .map_err(db_error)?;
                tx.commit().map_err(db_error)?;
                ledger
            }
            4 => {
                let ledger = load_db(&db).map_err(db_error)?;
                ledger.validate()?;
                ledger
            }
            _ => {
                return Err(
                    "O banco foi criado por outra versão. Verifique as atualizações.".into(),
                );
            }
        };
        let history = HistoryIndex::build(&ledger.entries);
        let mut store = Self {
            dir: dir.to_owned(),
            ledger,
            history,
            db,
            schedule_warning: None,
            _lock: lock,
        };
        let _ = store.refresh(now);
        Ok(store)
    }

    pub fn data(&self) -> &Ledger {
        &self.ledger
    }

    pub fn summary(&self, date: NaiveDate) -> Summary {
        self.history.summary(&self.ledger, date)
    }

    pub fn incomes(&self, as_of: NaiveDate, limit: usize) -> Vec<Entry> {
        self.history
            .incomes
            .range(..=(as_of, u64::MAX))
            .rev()
            .take(limit)
            .map(|(_, i)| self.ledger.entries[*i].clone())
            .collect()
    }

    pub fn month_incomes(&self, as_of: NaiveDate) -> Vec<&Entry> {
        self.history
            .incomes
            .range((month_start(as_of), 0)..=(as_of, u64::MAX))
            .rev()
            .map(|(_, i)| &self.ledger.entries[*i])
            .collect()
    }

    pub fn reports(&self, today: NaiveDate) -> Reports {
        self.history.reports(&self.ledger, today)
    }

    fn save(&mut self, candidate: Ledger) -> Result<()> {
        candidate.validate()?;
        let tx = self.db.transaction().map_err(db_error)?;
        persist(&tx, Some(&self.ledger), &candidate, false).map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        self.history = HistoryIndex::build(&candidate.entries);
        self.ledger = candidate;
        Ok(())
    }

    fn append(&mut self, mut staged: Ledger) -> Result<()> {
        staged.validate()?;
        let mut income = self.history.income_total;
        let mut expenses = self.history.expense_total;
        for e in &staged.entries {
            let total = if e.category.is_some() {
                &mut expenses
            } else {
                &mut income
            };
            *total = total
                .checked_add(e.amount)
                .ok_or("O total excede o limite monetário.")?;
        }
        let tx = self.db.transaction().map_err(db_error)?;
        persist(&tx, Some(&self.ledger), &staged, true).map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        let mut history = std::mem::take(&mut self.ledger.entries);
        for (i, e) in staged.entries.iter().enumerate() {
            self.history.insert(e, history.len() + i);
        }
        history.append(&mut staged.entries);
        staged.entries = history;
        self.ledger = staged;
        Ok(())
    }

    fn change(&mut self, edit: impl FnOnce(&mut Ledger) -> Result<()>) -> Result<()> {
        let _ = self.refresh(today());
        let mut candidate = self.ledger.stage();
        edit(&mut candidate)?;
        self.append(candidate)
    }

    pub fn schedule_warning(&self) -> Option<&str> {
        self.schedule_warning.as_deref()
    }

    pub fn refresh(&mut self, now: NaiveDate) -> Result<()> {
        let result = self.post_due(now);
        self.schedule_warning = result.as_ref().err().map(|e| {
            format!("Lançamentos automáticos pendentes. {e} Revise a renda e os compromissos.")
        });
        result
    }

    fn post_due(&mut self, now: NaiveDate) -> Result<()> {
        if !self.ledger.salary_month.is_some_and(|m| m <= now)
            && !self
                .ledger
                .plans
                .iter()
                .any(|p| p.next_due().is_some_and(|d| d <= now))
        {
            return Ok(());
        }
        let mut candidate = self.ledger.stage();
        if candidate.reconcile(now)? {
            self.append(candidate)?;
        }
        Ok(())
    }

    pub fn create_category(&mut self, name: &str, icon: Option<&str>) -> Result<()> {
        let name = label(name)?;
        self.change(|l| {
            let id = l.id()?;
            l.categories.push(Category {
                id,
                name,
                icon: icon.map(str::to_owned),
            });
            Ok(())
        })
    }

    pub fn edit_category(&mut self, id: u64, name: &str, icon: Option<&str>) -> Result<()> {
        let name = label(name)?;
        self.change(|ledger| {
            let category = ledger
                .categories
                .iter_mut()
                .find(|category| category.id == id)
                .ok_or("Categoria não encontrada.")?;
            category.name = name;
            category.icon = icon.map(str::to_owned);
            Ok(())
        })
    }

    pub fn category_usage(&self, id: u64) -> (usize, usize) {
        let entries = self
            .ledger
            .entries
            .iter()
            .filter(|e| e.category == Some(id));
        let plans = self.ledger.plans.iter().filter(|p| p.category == id);
        (entries.count(), plans.count())
    }

    pub fn remove_category(&mut self, id: u64, destination: Option<u64>) -> Result<()> {
        let categories = &self.ledger.categories;
        let pos = categories
            .iter()
            .position(|c| c.id == id)
            .ok_or("Categoria não encontrada.")?;
        if categories.len() == 1 {
            return Err("Mantenha pelo menos uma categoria.".into());
        }
        if let Some(target) = destination {
            if target == id || !categories.iter().any(|c| c.id == target) {
                return Err("Escolha outra categoria de destino.".into());
            }
        } else if self.category_usage(id) != (0, 0) {
            return Err("Escolha uma categoria para receber as despesas e os agendamentos.".into());
        }

        let tx = self.db.transaction().map_err(db_error)?;
        if let Some(target) = destination {
            let ids = [target as i64, id as i64];
            tx.execute("UPDATE entries SET category=? WHERE category=?", ids)
                .map_err(db_error)?;
            tx.execute("UPDATE plans SET category=? WHERE category=?", ids)
                .map_err(db_error)?;
        }
        tx.execute("DELETE FROM categories WHERE id=?", [id as i64])
            .map_err(db_error)?;
        tx.commit().map_err(db_error)?;

        // The history index tracks dates, positions and amounts, all unchanged.
        self.ledger.categories.remove(pos);
        if let Some(target) = destination {
            for entry in &mut self.ledger.entries {
                if entry.category == Some(id) {
                    entry.category = Some(target);
                }
            }
            for plan in &mut self.ledger.plans {
                if plan.category == id {
                    plan.category = target;
                }
            }
        }
        Ok(())
    }

    pub fn add_expense(
        &mut self,
        name: &str,
        amount: i64,
        date: NaiveDate,
        category: u64,
    ) -> Result<()> {
        if date > today() {
            return Err(
                "Informe uma data até hoje. Para agendar uma despesa, use Recorrentes.".into(),
            );
        }
        self.change(|l| l.push_entry(label(name)?, amount, date, Some(category)))
    }

    pub fn add_income(&mut self, name: &str, amount: i64, date: NaiveDate) -> Result<()> {
        if date > today() {
            return Err(
                "Informe uma data até hoje. Para agendar uma despesa, use Recorrentes.".into(),
            );
        }
        self.change(|l| l.push_entry(label(name)?, amount, date, None))
    }

    pub fn preview_plan(
        &self,
        name: &str,
        amount: i64,
        category: u64,
        first: NaiveDate,
        installments: Option<u16>,
    ) -> Result<PlanPreview> {
        let mut staged = self.ledger.stage();
        let plan = Plan {
            id: staged.id()?,
            name: label(name)?,
            category,
            amount,
            first,
            installments,
            posted: 0,
        };
        staged.plans.push(plan.clone());
        staged.validate()?;
        PlanPreview::new(plan, today())
    }

    pub fn add_plan(&mut self, preview: PlanPreview) -> Result<()> {
        let now = today();
        let mut plan = preview.plan;
        self.change(|l| {
            plan.id = l.id()?;
            l.plans.push(plan.clone());
            l.validate()?;
            if PlanPreview::new(plan, now)?.count != preview.count {
                return Err("Os vencimentos mudaram. Revise a data e salve novamente.".into());
            }
            l.reconcile(now)?;
            Ok(())
        })
    }

    pub fn delete_entry(&mut self, id: u64) -> Result<()> {
        let pos = self
            .history
            .by_id
            .get(&id)
            .copied()
            .ok_or("Lançamento não encontrado.")?;
        self.db
            .execute("DELETE FROM entries WHERE id=?", [id as i64])
            .map_err(db_error)?;
        let removed = self.ledger.entries.swap_remove(pos);
        self.history.remove(&removed);
        if let Some(moved) = self.ledger.entries.get(pos) {
            self.history.set_position(moved, pos);
        }
        let _ = self.refresh(today());
        Ok(())
    }

    pub fn delete_plan(&mut self, id: u64) -> Result<()> {
        self.change(|l| {
            let ix = l
                .plans
                .iter()
                .position(|p| p.id == id)
                .ok_or("Agendamento não encontrado.")?;
            l.plans.remove(ix);
            Ok(())
        })?;
        let _ = self.refresh(today());
        Ok(())
    }

    pub fn set_settings(&mut self, settings: Settings) -> Result<()> {
        let now = today();
        let recovering = self.refresh(now).is_err();
        let mut candidate = self.ledger.stage();
        let l = &mut candidate;
        if settings.income == 0 {
            l.salary_month = None;
        } else if l.salary_month.is_none() {
            let month = month_start(now);
            l.salary_month = Some(match l.last_salary_month.filter(|last| *last >= month) {
                Some(last) => last
                    .checked_add_months(Months::new(1))
                    .ok_or("Mês fora do intervalo.")?,
                None => month,
            });
        }
        l.settings = settings;
        l.validate()?;
        // While blocked, allow corrections one at a time, even if another
        // schedule still prevents the entire batch from posting.
        if !recovering {
            l.reconcile(now)?;
        }
        self.append(candidate)?;
        if recovering {
            let _ = self.refresh(now);
        }
        Ok(())
    }

    pub fn finish_tutorial(&mut self) -> Result<()> {
        self.change(|l| {
            l.tutorial_done = true;
            Ok(())
        })
    }

    pub fn export_backup(&self) -> Result<PathBuf> {
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S-%f");
        let path = self.dir.join(format!("open-pocket-backup-{stamp}.json"));
        write_backup(&self.dir, &path, &self.ledger)?;
        Ok(path)
    }

    pub fn backups(&self) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        for item in fs::read_dir(&self.dir).map_err(|e| e.to_string())? {
            let item = item.map_err(|e| e.to_string())?;
            let name = item.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("open-pocket-backup-")
                && name.ends_with(".json")
                && item.file_type().map_err(|e| e.to_string())?.is_file()
            {
                files.push(item.path());
            }
        }
        files.sort_unstable_by(|a, b| b.cmp(a));
        Ok(files)
    }

    pub fn import_backup(&mut self, path: &Path) -> Result<()> {
        let mut restored = read_ledger(path)?;
        restored.reconcile(today())?;
        restored.validate()?;
        self.export_backup()?;
        self.save(restored)?;
        self.schedule_warning = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn money_round_trip_has_no_floating_point() {
        for (input, cents) in [
            ("R$ 1.234,56", 123456),
            ("17,4", 1740),
            ("0,01", 1),
            (" 8 ", 800),
            ("0,00", 0),
        ] {
            assert_eq!(parse_brl(input).unwrap(), cents);
            assert_eq!(parse_brl(&brl(cents)).unwrap(), cents);
        }
        for input in [
            "1.23",
            "1,234",
            "-10",
            "2,",
            "2,1,3",
            "9.223.372.036.854.775.808,00",
        ] {
            assert!(parse_brl(input).is_err());
        }
        assert_eq!(brl(-123456), "−R$ 1.234,56");
    }

    #[test]
    fn installments_and_salary_survive_short_months_without_duplicates() {
        let mut ledger = Ledger::default();
        ledger.settings.income = 100000;
        ledger.settings.pay_day = 0;
        ledger.salary_month = Some(date(2024, 1, 1));
        let id = ledger.id().unwrap();
        ledger.plans.push(Plan {
            id,
            name: "Mesa".into(),
            amount: 10000,
            category: 1,
            first: date(2024, 1, 31),
            installments: Some(3),
            posted: 0,
        });
        assert!(ledger.reconcile(date(2024, 3, 31)).unwrap());
        assert!(!ledger.reconcile(date(2024, 3, 31)).unwrap());
        ledger.validate().unwrap();
        let expenses: Vec<_> = ledger
            .entries
            .iter()
            .filter(|e| e.category.is_some())
            .map(|e| (e.date, e.amount))
            .collect();
        assert_eq!(
            expenses,
            vec![
                (date(2024, 1, 31), 3334),
                (date(2024, 2, 29), 3333),
                (date(2024, 3, 31), 3333)
            ]
        );
        let index = HistoryIndex::build(&ledger.entries);
        let feb = index.summary(&ledger, date(2024, 2, 29));
        assert_eq!(
            (feb.balance, feb.income, feb.expenses),
            (193333, 100000, 3333)
        );
        assert_eq!(feb.categories[0].0.id, 1);
        assert_eq!(feb.recent[0].date, date(2024, 2, 29));
    }

    #[test]
    fn portable_store_recovers_backup_and_rolls_back_invalid_changes() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let mut store = Store::open_in(dir.path(), now).unwrap();
        assert!(Store::open_in(dir.path(), now).is_err());
        store.create_category("Pets", None).unwrap();
        assert!(store.create_category("pets", None).is_err());
        let category = store.data().categories.last().unwrap().id;
        store.add_expense("Ração", 4500, now, category).unwrap();
        store.finish_tutorial().unwrap();
        assert!(
            store
                .add_expense("Inconsistente", 5000, now, 987654)
                .is_err()
        );
        let backup = store.export_backup().unwrap();
        assert_eq!(backup.parent(), Some(dir.path()));
        store.delete_entry(store.data().entries[0].id).unwrap();
        store.import_backup(&backup).unwrap();
        assert_eq!(store.backups().unwrap().len(), 2);
        drop(store);
        let store = Store::open_in(dir.path(), now).unwrap();
        assert!(store.data().tutorial_done);
        assert_eq!(store.summary(now).expenses, 4500);
        assert_eq!(store.data().entries.len(), 1);
    }

    #[test]
    fn indexed_history_keeps_prior_balance_but_only_shows_selected_month_expenses() {
        let mut ledger = Ledger::default();
        for (description, day, amount, category) in [
            ("Renda", date(2024, 1, 2), 50000, None),
            ("Aluguel", date(2024, 1, 31), 10000, Some(1)),
            ("Mercado", date(2024, 2, 1), 2000, Some(2)),
            ("Agendada", date(2024, 2, 28), 5000, Some(3)),
            ("Receita futura", date(2024, 3, 1), 90000, None),
        ] {
            ledger
                .push_entry(description.into(), amount, day, category)
                .unwrap();
        }
        let summary = HistoryIndex::build(&ledger.entries).summary(&ledger, date(2024, 2, 1));
        assert_eq!(
            (summary.balance, summary.expenses, summary.income),
            (38000, 2000, 0)
        );
        assert_eq!(
            summary
                .latest
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            ["Mercado"]
        );
        assert_eq!(summary.recent.len(), 1);
    }

    #[test]
    fn v3_adds_missing_categories_once_and_preserves_explicit_imports() {
        let dir = tempfile::tempdir().unwrap();
        let db = Connection::open(dir.path().join(DATA)).unwrap();
        db.execute_batch(SCHEMA_V1).unwrap();
        db.execute_batch(MIGRATE_V2).unwrap();
        db.execute_batch(MIGRATE_V3).unwrap();
        db.execute_batch(
            "INSERT INTO preferences VALUES(1,10,NULL,NULL,0,1,500,'dark',1,'iris');
             INSERT INTO categories VALUES(7,'PET','basket');
             INSERT INTO entries VALUES(8,'Ração',1200,'2024-03-01',7);",
        )
        .unwrap();
        let legacy = dir.path().join("old.json");
        let old = load_db(&db).unwrap();
        write_backup(dir.path(), &legacy, &old).unwrap();
        db.execute_batch(
            "CREATE TRIGGER block_migration BEFORE INSERT ON categories WHEN NEW.id=11
             BEGIN SELECT RAISE(ABORT, 'test'); END;",
        )
        .unwrap();
        drop(db);

        assert!(Store::open_in(dir.path(), today()).is_err());
        let db = Connection::open(dir.path().join(DATA)).unwrap();
        let unchanged = load_db(&db).unwrap();
        assert_eq!(unchanged.next_id, old.next_id);
        assert_eq!(unchanged.categories, old.categories);
        db.execute_batch("DROP TRIGGER block_migration").unwrap();
        drop(db);

        let mut store = Store::open_in(dir.path(), today()).unwrap();
        assert_eq!(store.data().settings.palette, Palette::Iris);
        assert_eq!(store.data().categories.len(), 6);
        assert_eq!(store.data().categories[0], old.categories[0]);
        assert_eq!(store.category_usage(7), (1, 0));
        assert_eq!(store.data().categories[1].name, "Presentes");
        store.remove_category(10, None).unwrap();
        drop(store);

        let mut store = Store::open_in(dir.path(), today()).unwrap();
        assert_eq!(store.data().categories.len(), 5);
        store.import_backup(&legacy).unwrap();
        drop(store);
        let store = Store::open_in(dir.path(), today()).unwrap();
        assert_eq!(store.data().categories, old.categories);
        assert_eq!(store.data().next_id, old.next_id);
    }

    #[test]
    fn palette_migrates_from_v2_and_survives_reopening_and_backups() {
        let dir = tempfile::tempdir().unwrap();
        let db = Connection::open(dir.path().join(DATA)).unwrap();
        db.execute_batch(SCHEMA_V1).unwrap();
        db.execute_batch(MIGRATE_V2).unwrap();
        db.execute_batch(
            "INSERT INTO preferences VALUES(1,10,NULL,NULL,0,1,500,'dark',1);
             INSERT INTO categories VALUES(7,'Mercado','basket');
             INSERT INTO entries VALUES(8,'Venda',1200,'2024-03-01',NULL);",
        )
        .unwrap();
        drop(db);
        let mut store = Store::open_in(dir.path(), today()).unwrap();
        assert_eq!(store.data().settings.palette, Palette::Jade);
        assert_eq!(store.data().settings.theme, Theme::Dark);
        assert_eq!(store.incomes(today(), 1)[0].id, 8);
        let mut old = serde_json::to_value(store.data()).unwrap();
        old["settings"].as_object_mut().unwrap().remove("palette");
        let legacy = dir.path().join("legacy.json");
        fs::write(&legacy, serde_json::to_vec(&old).unwrap()).unwrap();

        for palette in [Palette::Oceano, Palette::Iris, Palette::Retro] {
            let mut settings = store.data().settings.clone();
            settings.palette = palette;
            store.set_settings(settings).unwrap();
            drop(store);
            store = Store::open_in(dir.path(), today()).unwrap();
            assert_eq!(store.data().settings.palette, palette);
            let backup = store.export_backup().unwrap();
            store.import_backup(&legacy).unwrap();
            assert_eq!(store.data().settings.palette, Palette::Jade);
            store.import_backup(&backup).unwrap();
            assert_eq!(store.data().settings.palette, palette);
            assert_eq!(store.data().settings.reserve, 500);
            assert_eq!(store.data().categories[0].id, 7);
        }
    }

    #[test]
    fn incomes_use_inclusive_cutoff_and_latest_id_first_across_months() {
        let dir = tempfile::tempdir().unwrap();
        let cutoff = date(2024, 1, 1);
        let mut store = Store::open_in(dir.path(), today()).unwrap();
        store.add_income("Venda", 100, cutoff).unwrap();
        store.add_income("Extra", 200, date(2023, 12, 31)).unwrap();
        store.add_income("Bônus", 300, cutoff).unwrap();
        store.add_expense("Feira", 400, cutoff, 1).unwrap();
        store.add_income("Outra", 500, date(2024, 1, 2)).unwrap();
        assert!(store.incomes(cutoff, 0).is_empty());
        assert_eq!(store.incomes(cutoff, 1)[0].amount, 300);
        let amounts: Vec<_> = store
            .incomes(cutoff, usize::MAX)
            .iter()
            .map(|e| e.amount)
            .collect();
        assert_eq!(amounts, [300, 100, 200]);
        let month: Vec<_> = store
            .month_incomes(cutoff)
            .iter()
            .map(|e| e.amount)
            .collect();
        assert_eq!(month, [300, 100]);
        assert!(store.month_incomes(date(2024, 2, 1)).is_empty());
    }

    #[test]
    fn category_icons_survive_migration_reopening_and_backup_restore() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let db = Connection::open(dir.path().join(DATA)).unwrap();
        db.execute_batch(SCHEMA_V1).unwrap();
        db.execute_batch(
            "INSERT INTO preferences VALUES(1,10,NULL,NULL,0,0,0,'system',1);
             INSERT INTO categories VALUES(7,'Mercado');
             INSERT INTO entries VALUES(8,'Frutas',1200,'2024-03-01',7);",
        )
        .unwrap();
        drop(db);

        let mut store = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(store.data().categories[0].icon, None);
        assert_eq!(store.category_usage(7), (1, 0));
        let legacy = store.export_backup().unwrap();
        assert!(!fs::read_to_string(&legacy).unwrap().contains("\"icon\""));
        store.edit_category(7, "Feira", Some("basket")).unwrap();
        store.create_category("Telefone", Some("wifi")).unwrap();
        let categories = store.data().categories.clone();
        assert_eq!(categories[0].icon.as_deref(), Some("basket"));
        assert_eq!(categories.last().unwrap().icon.as_deref(), Some("wifi"));
        assert_eq!(categories[1].id, 10);
        assert_eq!(categories.last().unwrap().id, 16);
        assert!(store.edit_category(7, "Outro", Some("invalid")).is_err());
        assert!(store.create_category("Outro", Some("")).is_err());
        assert_eq!(store.data().categories, categories);
        let updated = store.export_backup().unwrap();
        drop(store);

        let mut store = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(store.data().categories, categories);
        store.import_backup(&legacy).unwrap();
        assert_eq!(store.data().categories[0].icon, None);
        assert_eq!(store.data().categories[0].name, "Mercado");
        store.import_backup(&updated).unwrap();
        assert_eq!(store.data().categories, categories);
        assert_eq!(store.data().entries[0].id, 8);
        assert_eq!(store.data().entries[0].category, Some(7));
        let mut invalid = store.data().clone();
        invalid.categories[0].icon = Some("invalid".into());
        let path = dir.path().join("invalid.json");
        write_backup(dir.path(), &path, &invalid).unwrap();
        assert!(store.import_backup(&path).is_err());
        assert_eq!(store.data().categories, categories);
    }

    #[test]
    fn category_transfer_preserves_history_schedules_and_backups() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let next = now + Months::new(1);
        let mut store = Store::open_in(dir.path(), now).unwrap();
        store.add_income("Venda", 100, now).unwrap();
        store.add_expense("Aluguel", 500, now, 1).unwrap();
        store.add_expense("Feira", 300, now, 2).unwrap();
        let plan = store.preview_plan("Internet", 200, 1, next, None).unwrap();
        store.add_plan(plan).unwrap();
        let before = store.export_backup().unwrap();
        let mut entries = store.data().entries.clone();
        let mut plans = store.data().plans.clone();
        entries[1].category = Some(2);
        plans[0].category = 2;

        assert_eq!(store.category_usage(1), (1, 1));
        for target in [None, Some(1), Some(0)] {
            assert!(store.remove_category(1, target).is_err());
        }
        store.remove_category(1, Some(2)).unwrap();
        assert_eq!(store.category_usage(2), (2, 1));
        assert_eq!(store.summary(now).categories[0].1, 800);
        assert_eq!(store.summary(now).balance, -700);
        let after = store.export_backup().unwrap();
        drop(store);

        let mut store = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(store.data().entries, entries);
        assert_eq!(store.data().plans, plans);
        assert!(store.remove_category(1, None).is_err());
        store.import_backup(&before).unwrap();
        assert_eq!(store.category_usage(1), (1, 1));
        store.import_backup(&after).unwrap();
        assert_eq!(store.data().entries, entries);
        assert_eq!(store.data().plans, plans);
        store.refresh(next).unwrap();
        assert_eq!(store.category_usage(2), (3, 1));
    }

    #[test]
    fn failed_category_removal_rolls_back_both_transfers() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let mut store = Store::open_in(dir.path(), now).unwrap();
        let plan = store.preview_plan("Internet", 200, 1, now, None).unwrap();
        store.add_plan(plan).unwrap();
        store
            .db
            .execute_batch(
                "CREATE TEMP TRIGGER prevent_delete BEFORE DELETE ON categories
                 BEGIN SELECT RAISE(ABORT, 'test'); END;",
            )
            .unwrap();
        assert!(store.remove_category(1, Some(2)).is_err());
        assert_eq!(store.category_usage(1), (1, 1));
        drop(store);
        let store = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(store.category_usage(1), (1, 1));
    }

    #[test]
    fn empty_categories_can_be_removed_but_one_must_remain() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open_in(dir.path(), today()).unwrap();
        for category in store.data().categories.clone().into_iter().skip(1) {
            store.remove_category(category.id, None).unwrap();
        }
        assert!(store.remove_category(1, None).is_err());
        let mut invalid = store.data().clone();
        invalid.categories.clear();
        let path = dir.path().join("invalid.json");
        write_backup(dir.path(), &path, &invalid).unwrap();
        assert!(store.import_backup(&path).is_err());
        assert_eq!(store.data().categories.len(), 1);
    }

    #[test]
    fn category_rename_preserves_links_and_rejects_collisions_after_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let mut store = Store::open_in(dir.path(), now).unwrap();
        store.add_expense("Cinema", 500, now, 1).unwrap();
        let plan = store
            .preview_plan("Assinatura", 200, 1, now + Months::new(1), None)
            .unwrap();
        store.add_plan(plan).unwrap();
        store.edit_category(1, "  Diversão  ", None).unwrap();
        assert!(store.edit_category(2, " DIVERSÃO ", None).is_err());
        assert!(store.edit_category(1, " ", None).is_err());
        assert!(store.edit_category(0, "Inválida", None).is_err());
        let categories = store.data().categories.clone();
        drop(store);

        let store = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(store.data().categories, categories);
        assert_eq!(store.data().entries[0].category, Some(1));
        assert_eq!(store.data().plans[0].category, 1);
        let summary = store.summary(now);
        let (category, amount) = &summary.categories[0];
        assert_eq!(
            (category.id, category.name.as_str(), *amount),
            (1, "Diversão", 500)
        );
    }

    #[test]
    fn report_dates_cover_leap_months_and_stop_today() {
        let now = date(2024, 3, 10);
        assert_eq!(month_end(date(2024, 2, 15), now), date(2024, 2, 29));
        assert_eq!(month_end(date(2023, 12, 31), now), date(2023, 12, 31));
        assert_eq!(month_end(date(2024, 3, 1), now), now);
        assert_eq!(month_end(date(2024, 4, 1), now), now);
    }

    #[test]
    fn closing_balances_carry_over_empty_years_and_follow_backdated_edits() {
        let dir = tempfile::tempdir().unwrap();
        let now = date(2024, 2, 15);
        let mut store = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(
            store.reports(now).monthly,
            [Report::empty(date(2024, 2, 1))]
        );
        store.add_expense("Mercado", 300, now, 1).unwrap();
        store.add_income("Extra", 500, date(2024, 1, 10)).unwrap();
        store
            .add_income("Salário", 1000, date(2022, 12, 31))
            .unwrap();
        let id = store.data().entries.last().unwrap().id;
        let reports = store.reports(now);
        assert_eq!(reports.monthly.len(), 15);
        assert_eq!(reports.monthly[0].savings(), -300);
        assert_eq!(reports.monthly[1].balance, 1500);
        assert_eq!(reports.monthly[14].start, date(2022, 12, 1));
        assert_eq!(
            reports.yearly,
            [
                Report {
                    start: date(2024, 1, 1),
                    income: 500,
                    expenses: 300,
                    balance: 1200
                },
                Report {
                    start: date(2023, 1, 1),
                    income: 0,
                    expenses: 0,
                    balance: 1000
                },
                Report {
                    start: date(2022, 1, 1),
                    income: 1000,
                    expenses: 0,
                    balance: 1000
                },
            ]
        );
        for report in reports.monthly {
            let summary = store.summary(month_end(report.start, now));
            assert_eq!(
                (summary.income, summary.expenses, summary.balance),
                (report.income, report.expenses, report.balance)
            );
        }
        store.delete_entry(id).unwrap();
        assert_eq!(store.reports(now).monthly.len(), 2);
        assert_eq!(store.reports(now).yearly[0].balance, 200);
    }

    #[test]
    fn current_reports_exclude_future_entries_and_show_five_latest_expenses() {
        let mut ledger = Ledger::default();
        let now = date(2024, 2, 15);
        for amount in 1..=6 {
            ledger
                .push_entry("Despesa".into(), amount, now, Some(1))
                .unwrap();
        }
        ledger
            .push_entry("Despesa".into(), 100, date(2024, 2, 16), Some(1))
            .unwrap();
        ledger
            .push_entry("Renda".into(), 200, date(2024, 2, 29), None)
            .unwrap();
        ledger
            .push_entry("Extra".into(), 300, date(2024, 3, 1), None)
            .unwrap();
        let history = HistoryIndex::build(&ledger.entries);
        let reports = history.reports(&ledger, now);
        assert_eq!(
            reports.monthly,
            [Report {
                start: date(2024, 2, 1),
                income: 0,
                expenses: 21,
                balance: -21,
            }]
        );
        assert_eq!(reports.yearly[0].savings(), -21);
        let summary = history.summary(&ledger, now);
        assert_eq!(summary.recent.len(), 6);
        assert_eq!(
            summary.latest.iter().map(|e| e.amount).collect::<Vec<_>>(),
            [6, 5, 4, 3, 2]
        );
    }

    #[test]
    fn failed_append_preserves_database_and_indices() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let mut store = Store::open_in(dir.path(), now).unwrap();
        store.add_income("Saldo", i64::MAX, now).unwrap();
        assert!(store.add_income("Excede o total", 1, now).is_err());
        assert!(
            store
                .add_expense("Amanhã", 5, now.succ_opt().unwrap(), 1)
                .is_err()
        );
        store.add_expense("Primeira", 50, now, 1).unwrap();
        store.add_expense("Segunda", 30, now, 2).unwrap();
        let id = store.data().entries[1].id;
        store.delete_entry(id).unwrap();
        let summary = store.summary(now);
        assert_eq!((summary.balance, summary.expenses), (i64::MAX - 30, 30));
        assert_eq!(summary.latest[0].name, "Segunda");
        drop(store);
        let restored = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(restored.summary(now).balance, summary.balance);
    }

    #[test]
    fn salary_toggle_and_manual_deletion_do_not_repost() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open_in(dir.path(), today()).unwrap();
        let mut settings = Settings {
            income: 550000,
            ..Settings::default()
        };
        store.set_settings(settings.clone()).unwrap();
        assert_eq!(store.data().entries.len(), 1);
        store.delete_entry(store.data().entries[0].id).unwrap();
        settings.income = 0;
        store.set_settings(settings.clone()).unwrap();
        settings.income = 600000;
        store.set_settings(settings).unwrap();
        assert!(store.data().entries.is_empty());
    }

    #[test]
    fn strict_date_and_preview_guard_against_accidental_backdating() {
        for invalid in [
            "1/01/2026",
            "01/1/2026",
            "01/01/26",
            "01/01/0000",
            "29/02/2026",
            " 01/01/2026",
        ] {
            assert!(parse_date(invalid).is_err(), "{invalid}");
        }
        let first = parse_date("01/01/0026").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in(dir.path(), today()).unwrap();
        let preview = store.preview_plan("Mensal", 3, 1, first, None).unwrap();
        let preview = PlanPreview::new(preview.plan, date(2026, 1, 1)).unwrap();
        assert_eq!((preview.count, preview.total), (24001, 72003));
        assert!(store.data().entries.is_empty());
        assert!(store.data().plans.is_empty());
        assert!(
            store
                .preview_plan("Parcela", 100, 1, first, Some(0))
                .is_err()
        );
        let p = store
            .preview_plan("Parcela", 100, 1, date(2024, 1, 31), Some(3))
            .unwrap()
            .plan;
        for (day, count, total) in [
            (date(2024, 1, 30), 0, 0),
            (date(2024, 2, 28), 1, 34),
            (date(2024, 2, 29), 2, 67),
            (date(2024, 3, 30), 2, 67),
            (date(2025, 1, 1), 3, 100),
        ] {
            let preview = PlanPreview::new(p.clone(), day).unwrap();
            assert_eq!((preview.count, preview.total), (count, total));
        }
    }

    #[test]
    fn failed_salary_batch_allows_correction_and_retries_once() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let mut store = Store::open_in(dir.path(), now).unwrap();
        store.add_income("Saldo", 1, now).unwrap();
        let original = store.data().entries[0].clone();
        let mut candidate = store.ledger.stage();
        candidate.settings.income = i64::MAX;
        candidate.settings.pay_day = 1;
        candidate.salary_month = Some(month_start(now));
        store.append(candidate).unwrap();
        drop(store);

        let mut store = Store::open_in(dir.path(), now).unwrap();
        assert!(
            store
                .schedule_warning()
                .unwrap()
                .contains("limite monetário")
        );
        assert_eq!(store.data().entries, [original.clone()]);
        store.create_category("Ainda editável", None).unwrap();
        let mut settings = store.data().settings.clone();
        settings.income = 50;
        store.set_settings(settings).unwrap();
        assert!(store.schedule_warning().is_none());
        drop(store);

        let store = Store::open_in(dir.path(), now).unwrap();
        assert_eq!(store.data().entries.len(), 2);
        assert!(store.data().entries.contains(&original));
        assert_eq!(store.summary(now).balance, 51);
    }

    #[test]
    fn failed_expense_batch_allows_cancellation_without_losing_history() {
        let dir = tempfile::tempdir().unwrap();
        let now = today();
        let mut store = Store::open_in(dir.path(), now).unwrap();
        store.add_expense("Original", 1, now, 1).unwrap();
        let plan = store
            .preview_plan("Mensal", i64::MAX, 1, now, None)
            .unwrap()
            .plan;
        let mut candidate = store.ledger.stage();
        let id = candidate.id().unwrap();
        candidate.plans.push(plan);
        store.append(candidate).unwrap();
        drop(store);

        let mut store = Store::open_in(dir.path(), now).unwrap();
        assert!(store.schedule_warning().is_some());
        assert_eq!(store.data().plans[0].posted, 0);
        store.delete_plan(id).unwrap();
        assert!(store.schedule_warning().is_none());
        assert_eq!(store.summary(now).expenses, 1);
        assert!(store.data().plans.is_empty());
    }
}
