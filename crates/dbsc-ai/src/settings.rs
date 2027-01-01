//! The `app_settings` table: the chosen model and the options.

use dbsc_core::{AiOptions, Store, rusqlite};
use rusqlite::{Error, OptionalExtension, types::Type};

const SELECTED_KEY: &str = "ai.selected";
const OPTIONS_KEY: &str = "ai.options";

pub struct AiSettings {
    store: Store,
}

impl AiSettings {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    pub fn options(&self) -> rusqlite::Result<AiOptions> {
        match self.read(OPTIONS_KEY)? {
            None => Ok(AiOptions::default()),
            Some(json) => serde_json::from_str(&json).map_err(|e| Error::FromSqlConversionFailure(0, Type::Text, Box::new(e))),
        }
    }

    pub fn save(&self, options: &AiOptions) -> rusqlite::Result<()> {
        let json = serde_json::to_string(options).map_err(|e| Error::ToSqlConversionFailure(Box::new(e)))?;
        self.write(OPTIONS_KEY, &json)
    }

    pub fn selected(&self) -> rusqlite::Result<Option<String>> {
        self.read(SELECTED_KEY)
    }

    pub fn select(&self, model_id: &str) -> rusqlite::Result<()> {
        self.write(SELECTED_KEY, model_id)
    }

    fn read(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.store.connect()?.query_row("SELECT value FROM app_settings WHERE key=?1", [key], |row| row.get(0)).optional()
    }

    fn write(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.store.connect()?.execute(
            "INSERT INTO app_settings(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [key, value],
        )?;
        Ok(())
    }
}
