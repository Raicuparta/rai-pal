use std::{
	fmt,
	time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::{
	http,
	local_database::{
		app_database::Db, dynamic_tag_database::DynamicTagDatabase,
		dynamic_tag_database::DynamicTagValueEntry, mod_database::ModDatabase,
	},
	mods::{manifest::GameIds, mod_tag::ModTagDynamic},
	result::Result,
};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DynamicTagResponse {
	values: Vec<DynamicTagEntry>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DynamicTagEntry {
	game_ids: GameIds,
	value: Option<DynamicTagValue>,
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum DynamicTagValue {
	String(String),
	Number(serde_json::Number),
}

impl fmt::Display for DynamicTagValue {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::String(value) => formatter.write_str(value),
			Self::Number(value) => value.fmt(formatter),
		}
	}
}

pub async fn refresh_dynamic_tags(db: &Db, force: bool) -> Result<bool> {
	let tags = db.get_mod_tags()?;
	let mut fetch_times = db.get_dynamic_tag_fetch_times()?;
	let now = i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())?;
	let mut changed = false;

	for (tag_id, tag) in tags {
		let Some(dynamic) = tag.dynamic else {
			continue;
		};

		let interval = i64::from(3600 / dynamic.per_hour.max(1)).max(1);

		if !force
			&& fetch_times
				.get(&tag_id)
				.is_some_and(|last| now.saturating_sub(*last) < interval)
		{
			continue;
		}

		match fetch_dynamic_tag_values(&dynamic).await {
			Ok(values) => {
				changed |= db.replace_dynamic_tag_values(&tag_id, &values)?;
			}
			Err(err) => {
				log::warn!("Failed to refresh dynamic mod tag `{tag_id}`: {err}");
			}
		}

		db.set_dynamic_tag_fetch_time(&tag_id, now)?;
		fetch_times.insert(tag_id, now);
	}

	Ok(changed)
}

async fn fetch_dynamic_tag_values(dynamic: &ModTagDynamic) -> Result<Vec<DynamicTagValueEntry>> {
	let response = http::CLIENT
		.get(&dynamic.url)
		.timeout(Duration::from_secs(15))
		.send()
		.await?
		.error_for_status()?
		.json::<DynamicTagResponse>()
		.await?;

	let mut values = Vec::new();

	for entry in response.values {
		let Some(value) = entry.value else {
			continue;
		};

		let value = value.to_string();

		for (external_id_provider, external_ids) in entry.game_ids.0 {
			for external_id in external_ids {
				values.push(DynamicTagValueEntry {
					external_id_provider: external_id_provider.clone(),
					external_id,
					value: value.clone(),
				});
			}
		}
	}

	Ok(values)
}
