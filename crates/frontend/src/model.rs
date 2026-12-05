use std::{collections::HashMap, rc::Rc};

use rai_pal_backend::{
	game::Game,
	game_providers::game_provider::GameProviderId,
	local_database::{
		app_database::Db,
		game_database::{GameDatabase, GameId, GameModTag},
	},
};

use slint::Model as _;

use crate::{
	EngineId, FilterValueLabel, GameRowData, GameTag, engine_display, image_cache, release_date,
};

pub fn make_row(game_id: &GameId) -> GameRowData {
	let mut row = GameRowData {
		provider: game_id.provider_id.into(),
		game_id: game_id.game_id.clone().into(),
		..GameRowData::default()
	};
	reset_row(&mut row);
	row
}

pub fn make_rows(game_ids: &[GameId]) -> Vec<GameRowData> {
	game_ids.iter().map(make_row).collect()
}

pub fn sync_rows(model: &slint::VecModel<GameRowData>, game_ids: &[GameId]) {
	let mut reusable: HashMap<(GameProviderId, String), GameRowData> = (0..model.row_count())
		.filter_map(|index| model.row_data(index))
		.filter_map(|row| {
			let provider = Option::<GameProviderId>::from(row.provider)?;
			Some(((provider, row.game_id.to_string()), row))
		})
		.collect();

	let rows = game_ids
		.iter()
		.map(|game_id| {
			reusable
				.remove(&(game_id.provider_id, game_id.game_id.clone()))
				.map_or_else(
					|| make_row(game_id),
					|mut row| {
						row.loaded = false;
						row
					},
				)
		})
		.collect::<Vec<_>>();

	sync_vec_model(model, rows);
}

pub fn sync_vec_model<T: Clone + 'static>(model: &slint::VecModel<T>, items: Vec<T>) {
	let row_count = model.row_count();
	let item_count = items.len();

	for (index, item) in items.into_iter().enumerate() {
		if index < row_count {
			model.set_row_data(index, item);
		} else {
			model.push(item);
		}
	}

	while model.row_count() > item_count {
		model.remove(model.row_count() - 1);
	}
}

pub fn apply_cached_thumbnail(row: &mut GameRowData) -> bool {
	if row.has_thumbnail {
		return true;
	}

	let Some(image) = image_cache::load_memory(&row.thumbnail_url) else {
		return false;
	};

	row.thumbnail = image;
	row.has_thumbnail = true;
	true
}

pub fn reset_row(row: &mut GameRowData) {
	row.title = "...".into();
	row.thumbnail = slint::Image::default();
	row.thumbnail_url = "".into();
	row.has_thumbnail = false;
	row.installed = false;
	row.tags = slint::ModelRc::default();
	row.loaded = false;
	row.engine = EngineId::None;
	row.engine_text = "".into();
	row.release_date = "".into();
}

pub fn apply_game_to_row(row: &mut GameRowData, game: &Game, mod_tags: &[GameModTag]) {
	let mut tags = game
		.tags
		.iter()
		.map(|tag| GameTag {
			title: tag.to_string().into(),
			label: tag.label().into(),
			dynamic: false,
			value: "".into(),
		})
		.collect::<Vec<_>>();
	tags.extend(mod_tags.iter().map(|tag| GameTag {
		title: tag.title.as_str().into(),
		label: FilterValueLabel::None,
		value: tag.value.as_deref().unwrap_or_default().into(),
		dynamic: tag.dynamic,
	}));

	let release_date = release_date::display(game.release_date_rfc3339.as_deref());

	row.title = game.full_title().into();
	row.thumbnail_url = game.thumbnail_url.clone().unwrap_or_default().into();
	row.installed = game.exe_path.is_some();
	row.tags = tag_model(tags);
	row.engine = game.engine_brand.into();
	row.engine_text = engine_display::game_engine_text(game).into();
	row.release_date = release_date.into();
	row.loaded = true;
}

fn tag_model(mut tags: Vec<GameTag>) -> slint::ModelRc<GameTag> {
	tags.sort_by(|a, b| a.title.cmp(&b.title).then(b.dynamic.cmp(&a.dynamic)));
	tags.dedup_by(|a, b| a.title == b.title);
	tags.sort_by_key(|tag| !tag.dynamic);

	Rc::new(slint::VecModel::from(tags)).into()
}

pub fn load_mod_tags(database: &Db, game: &Game) -> Vec<GameModTag> {
	database
		.get_game_mod_tags(&game.provider_id, &game.game_id)
		.unwrap_or_else(|err| {
			log::error!(
				"Failed to load mod tags for game {}:{}: {err}",
				game.provider_id,
				game.game_id
			);
			Vec::new()
		})
}
