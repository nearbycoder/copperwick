//! The database schema and its migrations.

/// Each entry upgrades the schema by one version. Never edit a shipped migration; add one.
pub const MIGRATIONS: &[&str] = &[
    // 1: initial schema
    r#"
    CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);

    CREATE TABLE accounts (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        kind TEXT NOT NULL,
        currency TEXT NOT NULL,
        institution TEXT,
        number_masked TEXT,
        on_budget INTEGER NOT NULL DEFAULT 1,
        closed INTEGER NOT NULL DEFAULT 0,
        opening_balance INTEGER NOT NULL DEFAULT 0,
        opening_date TEXT,
        sort INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE category_groups (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        sort INTEGER NOT NULL DEFAULT 0,
        is_income INTEGER NOT NULL DEFAULT 0,
        hidden INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE categories (
        id INTEGER PRIMARY KEY,
        group_id INTEGER NOT NULL REFERENCES category_groups(id),
        name TEXT NOT NULL,
        sort INTEGER NOT NULL DEFAULT 0,
        hidden INTEGER NOT NULL DEFAULT 0,
        is_income INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE payees (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL
    );
    CREATE INDEX payees_name ON payees(name COLLATE NOCASE);

    CREATE TABLE imports (
        id INTEGER PRIMARY KEY,
        account_id INTEGER NOT NULL,
        file_name TEXT NOT NULL,
        format TEXT NOT NULL,
        imported_at TEXT NOT NULL,
        rows INTEGER NOT NULL,
        added INTEGER NOT NULL,
        skipped INTEGER NOT NULL
    );

    CREATE TABLE transactions (
        id INTEGER PRIMARY KEY,
        account_id INTEGER NOT NULL REFERENCES accounts(id),
        date TEXT NOT NULL,
        amount INTEGER NOT NULL,
        amount_base INTEGER,
        payee_id INTEGER REFERENCES payees(id),
        raw_payee TEXT NOT NULL DEFAULT '',
        memo TEXT NOT NULL DEFAULT '',
        category_id INTEGER REFERENCES categories(id),
        category_source TEXT NOT NULL DEFAULT 'none',
        category_confidence REAL,
        transfer_id INTEGER,
        bank_id TEXT,
        check_number TEXT,
        import_id INTEGER
    );
    CREATE INDEX tx_account_date ON transactions(account_id, date);
    CREATE INDEX tx_date ON transactions(date);
    CREATE INDEX tx_category ON transactions(category_id);
    CREATE INDEX tx_payee ON transactions(payee_id);
    CREATE INDEX tx_bank_id ON transactions(account_id, bank_id);

    CREATE TABLE splits (
        transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
        idx INTEGER NOT NULL,
        category_id INTEGER REFERENCES categories(id),
        amount INTEGER NOT NULL,
        memo TEXT NOT NULL DEFAULT '',
        PRIMARY KEY (transaction_id, idx)
    );

    CREATE TABLE import_profiles (
        fingerprint TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        layout_json TEXT NOT NULL,
        account_id INTEGER,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE rules (
        id INTEGER PRIMARY KEY,
        enabled INTEGER NOT NULL DEFAULT 1,
        priority INTEGER NOT NULL DEFAULT 0,
        field TEXT NOT NULL,
        op TEXT NOT NULL,
        value TEXT NOT NULL,
        amount_min INTEGER,
        amount_max INTEGER,
        account_id INTEGER,
        set_category_id INTEGER,
        set_payee TEXT
    );

    CREATE TABLE budgets (
        month TEXT NOT NULL,
        category_id INTEGER NOT NULL REFERENCES categories(id),
        amount INTEGER NOT NULL,
        PRIMARY KEY (month, category_id)
    );

    CREATE TABLE goals (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        kind TEXT NOT NULL,
        target INTEGER NOT NULL,
        target_date TEXT,
        category_id INTEGER,
        account_id INTEGER,
        archived INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE recurring (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        payee_id INTEGER,
        account_id INTEGER,
        category_id INTEGER,
        amount INTEGER NOT NULL,
        currency TEXT NOT NULL,
        cadence TEXT NOT NULL,
        next_date TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'active',
        detected INTEGER NOT NULL DEFAULT 1,
        remind INTEGER NOT NULL DEFAULT 1
    );

    CREATE TABLE rates (
        currency TEXT NOT NULL,
        date TEXT NOT NULL,
        rate REAL NOT NULL,
        PRIMARY KEY (currency, date)
    );

    CREATE TABLE valuations (
        id INTEGER PRIMARY KEY,
        account_id INTEGER NOT NULL REFERENCES accounts(id),
        date TEXT NOT NULL,
        value INTEGER NOT NULL
    );

    -- Read-only views the plain-English Q&A compiles its queries against. Split transactions
    -- appear once per split line; transfers are flagged so spending queries can leave them out.
    CREATE VIEW qa_transactions AS
        SELECT t.id AS id,
               t.date AS date,
               substr(t.date, 1, 7) AS month,
               CAST(substr(t.date, 1, 4) AS INTEGER) AS year,
               t.amount AS amount,
               t.amount_base AS amount_base,
               a.currency AS currency,
               a.name AS account,
               a.kind AS account_kind,
               COALESCE(p.name, t.raw_payee) AS merchant,
               t.raw_payee AS description,
               t.memo AS memo,
               c.name AS category,
               g.name AS category_group,
               COALESCE(c.is_income, 0) AS is_income,
               (t.transfer_id IS NOT NULL) AS is_transfer
          FROM transactions t
          JOIN accounts a ON a.id = t.account_id
          LEFT JOIN payees p ON p.id = t.payee_id
          LEFT JOIN categories c ON c.id = t.category_id
          LEFT JOIN category_groups g ON g.id = c.group_id
         WHERE NOT EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id)
        UNION ALL
        SELECT t.id, t.date, substr(t.date, 1, 7), CAST(substr(t.date, 1, 4) AS INTEGER),
               s.amount,
               CASE WHEN t.amount = 0 OR t.amount_base IS NULL THEN NULL
                    ELSE CAST(ROUND(s.amount * 1.0 * t.amount_base / t.amount) AS INTEGER) END,
               a.currency, a.name, a.kind, COALESCE(p.name, t.raw_payee), t.raw_payee,
               CASE WHEN s.memo <> '' THEN s.memo ELSE t.memo END,
               c.name, g.name, COALESCE(c.is_income, 0), (t.transfer_id IS NOT NULL)
          FROM splits s
          JOIN transactions t ON t.id = s.transaction_id
          JOIN accounts a ON a.id = t.account_id
          LEFT JOIN payees p ON p.id = t.payee_id
          LEFT JOIN categories c ON c.id = s.category_id
          LEFT JOIN category_groups g ON g.id = c.group_id;

    CREATE VIEW qa_accounts AS
        SELECT a.id AS id, a.name AS name, a.kind AS kind, a.currency AS currency,
               a.closed AS closed, a.on_budget AS on_budget
          FROM accounts a;
    "#,
];

/// Tables and views the Q&A connection may read.
pub const QA_READABLE: &[&str] = &["qa_transactions", "qa_accounts"];
