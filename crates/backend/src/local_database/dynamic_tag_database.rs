use std::collections::BTreeMap;

use crate::{
	local_database::app_database::{AppDatabase, Db},
	result::Result,
};

pub struct DynamicTagValueEntry {
	pub external_id_provider: String,
	pub external_id: String,
	pub value: String,
}

pub trait DynamicTagDatabase {
	fn replace_dynamic_tag_values(
		&self,
		tag_id: &str,
		values: &[DynamicTagValueEntry],
	) -> Result<bool>;
	fn get_dynamic_tag_fetch_times(&self) -> Result<BTreeMap<String, i64>>;
	fn set_dynamic_tag_fetch_time(&self, tag_id: &str, fetched_at: i64) -> Result;
}

impl DynamicTagDatabase for Db {
	fn replace_dynamic_tag_values(
		&self,
		tag_id: &str,
		values: &[DynamicTagValueEntry],
	) -> Result<bool> {
		let new_values = values
			.iter()
			.map(|entry| {
				(
					(
						entry.external_id_provider.clone(),
						entry.external_id.clone(),
					),
					entry.value.clone(),
				)
			})
			.collect::<BTreeMap<(String, String), String>>();

		let mut connection = self.write_db()?;
		let transaction = connection.transaction()?;

		let existing_values = transaction
			.prepare_cached(
				"SELECT external_id_provider, external_id, value FROM main.mod_tag_values WHERE tag = ?",
			)?
			.query_map([tag_id], |row| {
				Ok((
					(row.get::<_, String>(0)?, row.get::<_, String>(1)?),
					row.get::<_, String>(2)?,
				))
			})?
			.collect::<rusqlite::Result<BTreeMap<(String, String), String>>>()?;

		if existing_values == new_values {
			drop(transaction);
			drop(connection);
			return Ok(false);
		}

		transaction.execute("DELETE FROM main.mod_tag_values WHERE tag = ?", [tag_id])?;

		let mut insert = transaction.prepare_cached(
			"INSERT OR REPLACE INTO main.mod_tag_values (tag, external_id_provider, external_id, value) VALUES ($1, $2, $3, $4)",
		)?;

		for ((external_id_provider, external_id), value) in new_values {
			insert.execute(rusqlite::params![
				tag_id,
				external_id_provider,
				external_id,
				value
			])?;
		}

		drop(insert);
		transaction.commit()?;
		drop(connection);

		Ok(true)
	}

	fn get_dynamic_tag_fetch_times(&self) -> Result<BTreeMap<String, i64>> {
		Ok(self
			.read_db()?
			.prepare_cached("SELECT tag, fetched_at FROM main.mod_tag_fetch_state")?
			.query_map([], |row| {
				Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
			})?
			.collect::<rusqlite::Result<BTreeMap<String, i64>>>()?)
	}

	fn set_dynamic_tag_fetch_time(&self, tag_id: &str, fetched_at: i64) -> Result {
		self.write_db()?
			.prepare_cached(
				"INSERT OR REPLACE INTO main.mod_tag_fetch_state (tag, fetched_at) VALUES ($1, $2)",
			)?
			.execute(rusqlite::params![tag_id, fetched_at])?;

		Ok(())
	}
}
