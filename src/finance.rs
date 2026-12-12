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
const FORMAT: u16 = 1;
const LIMIT: u64 = 64 * 1024 * 1024;

pub fn today() -> NaiveDate {
    Local::now().date_naive()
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub income: i64,
    /// Zero means the last calendar day. Shorter months clamp other days.
    pub pay_day: u8,
    pub reserve: i64,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            income: 0,
            pay_day: 1,
            reserve: 0,
            theme: Theme::System,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: u64,
    pub name: String,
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

fn month_start(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("valid first day")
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
            .enumerate()
            .map(|(i, name)| Category {
                id: i as u64 + 1,
                name: (*name).into(),
            })
            .collect();
        Self {
            version: FORMAT,
            next_id: names.len() as u64 + 1,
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
    // Dates support month ranges and the five latest expenses across month boundaries.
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
        if e.category.is_some() {
            self.expense_total += e.amount;
        } else {
            self.income_total += e.amount;
        }
    }

    fn remove(&mut self, e: &Entry) {
        self.by_id.remove(&e.id);
        if e.category.is_some() {
            self.expenses.remove(&(e.date, e.id));
            self.expense_total -= e.amount;
        } else {
            self.incomes.remove(&(e.date, e.id));
            self.income_total -= e.amount;
        }
    }

    fn summary(&self, ledger: &Ledger, as_of: NaiveDate) -> Summary {
        let end = (as_of, u64::MAX);
        let start = (month_start(as_of), 0);
        let entries = &ledger.entries;
        let future_total = |dates: &BTreeMap<_, usize>| -> i64 {
            dates.range(end..).map(|(_, i)| entries[*i].amount).sum()
        };
        let balance = (self.income_total - future_total(&self.incomes))
            - (self.expense_total - future_total(&self.expenses));
        let income = self
            .incomes
            .range(start..=end)
            .map(|(_, i)| entries[*i].amount)
            .sum();
        let latest = self
            .expenses
            .range(..=end)
            .rev()
            .take(5)
            .map(|(_, i)| entries[*i].clone())
            .collect();
        let mut expenses = 0;
        let mut totals = HashMap::<u64, i64>::new();
        let recent = self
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
            balance,
            expenses,
            income,
            recent,
            latest,
            categories,
        }
    }
}

pub struct Store {
    dir: PathBuf,
    db: Connection,
    ledger: Ledger,
    history: HistoryIndex,
    _lock: File,
}

const SCHEMA: &str = "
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

fn db_error(e: rusqlite::Error) -> String {
    format!("Não foi possível acessar o banco de dados local: {e}")
}

fn load_db(db: &Connection) -> rusqlite::Result<Ledger> {
    let mut ledger = db.query_row(
        "SELECT next_id,salary_month,last_salary_month,income,pay_day,reserve,theme,tutorial_done FROM preferences WHERE singleton=1",
        [],
        |r| {
            let theme_name: String = r.get(6)?;
            let theme = match theme_name.as_str() {
                "light" => Theme::Light, "dark" => Theme::Dark, "system" => Theme::System,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            Ok(Ledger {
                version: FORMAT, next_id: r.get::<_,i64>(0)? as u64, salary_month: r.get(1)?, last_salary_month: r.get(2)?,
                settings: Settings { income: r.get(3)?, pay_day: r.get(4)?, reserve: r.get(5)?, theme },
                tutorial_done: r.get(7)?, categories: Vec::new(), entries: Vec::new(), plans: Vec::new(),
            })
        },
    )?;
    ledger.categories = db
        .prepare("SELECT id,name FROM categories ORDER BY id")?
        .query_map([], |r| {
            Ok(Category {
                id: r.get::<_, i64>(0)? as u64,
                name: r.get(1)?,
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
    tx.execute(
        "INSERT OR REPLACE INTO preferences(singleton,next_id,salary_month,last_salary_month,income,pay_day,reserve,theme,tutorial_done) VALUES(1,?,?,?,?,?,?,?,?)",
        params![new.next_id as i64, new.salary_month, new.last_salary_month, settings.income, settings.pay_day, settings.reserve, theme, new.tutorial_done],
    )?;
    let mut categories =
        tx.prepare_cached("INSERT OR REPLACE INTO categories(id,name) VALUES(?,?)")?;
    sync_rows(
        tx,
        old.map(|l| l.categories.as_slice()).unwrap_or_default(),
        &new.categories,
        |c| c.id,
        "DELETE FROM categories WHERE id=?",
        |c| categories.execute(params![c.id as i64, c.name]).map(|_| ()),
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
            0 => {
                let tx = db.transaction().map_err(db_error)?;
                tx.execute_batch(SCHEMA).map_err(db_error)?;
                let ledger = Ledger::default();
                persist(&tx, None, &ledger, false).map_err(db_error)?;
                tx.commit().map_err(db_error)?;
                ledger
            }
            FORMAT => load_db(&db).map_err(db_error)?,
            _ => {
                return Err(
                    "O banco foi criado por outra versão. Verifique as atualizações.".into(),
                );
            }
        };
        ledger.validate()?;
        let history = HistoryIndex::build(&ledger.entries);
        let mut store = Self {
            dir: dir.to_owned(),
            ledger,
            history,
            db,
            _lock: lock,
        };
        store.refresh(now)?;
        Ok(store)
    }

    pub fn data(&self) -> &Ledger {
        &self.ledger
    }

    pub fn summary(&self, date: NaiveDate) -> Summary {
        self.history.summary(&self.ledger, date)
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
        let mut candidate = self.ledger.stage();
        candidate.reconcile(today())?;
        edit(&mut candidate)?;
        self.append(candidate)
    }

    pub fn refresh(&mut self, now: NaiveDate) -> Result<()> {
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

    pub fn add_category(&mut self, name: &str) -> Result<()> {
        let name = label(name)?;
        self.change(|l| {
            let id = l.id()?;
            l.categories.push(Category { id, name });
            Ok(())
        })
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

    pub fn add_plan(
        &mut self,
        name: &str,
        amount: i64,
        category: u64,
        first: NaiveDate,
        installments: Option<u16>,
    ) -> Result<()> {
        self.change(|l| {
            let id = l.id()?;
            l.plans.push(Plan {
                id,
                name: label(name)?,
                category,
                amount,
                first,
                installments,
                posted: 0,
            });
            l.validate()?;
            l.reconcile(today())?;
            Ok(())
        })
    }

    pub fn delete_entry(&mut self, id: u64) -> Result<()> {
        self.refresh(today())?;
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
        })
    }

    pub fn set_settings(&mut self, settings: Settings) -> Result<()> {
        self.change(|l| {
            if settings.income == 0 {
                l.salary_month = None;
            } else if l.salary_month.is_none() {
                let month = month_start(today());
                l.salary_month = Some(match l.last_salary_month.filter(|last| *last >= month) {
                    Some(last) => last
                        .checked_add_months(Months::new(1))
                        .ok_or("Mês fora do intervalo.")?,
                    None => month,
                });
            }
            l.settings = settings;
            l.validate()?;
            l.reconcile(today())?;
            Ok(())
        })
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
        self.save(restored)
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
        store.add_category("Pets").unwrap();
        assert!(store.add_category("pets").is_err());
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
    fn indexed_history_observes_the_report_date_and_keeps_prior_month_expenses() {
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
            ["Mercado", "Aluguel"]
        );
        assert_eq!(summary.recent.len(), 1);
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
}
