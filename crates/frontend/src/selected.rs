use slint::ComponentHandle as _;

use rai_pal_backend::game::Game;

use crate::{
	GameRowData, ProviderActionData,
	commands::CommandHandler,
	fetch,
	model::{self, apply_game_to_row},
};

impl CommandHandler {
	pub fn show_game_details(&self, game: &Game, mut row: GameRowData) {
		let Some(window) = self.ui() else {
			return;
		};

		apply_game_to_row(&mut row, game, &model::load_mod_tags(&self.database, game));

		let provider_actions = game
			.provider_commands
			.iter()
			.map(|provider_command| ProviderActionData {
				action: provider_command.action.into(),
				action_id: provider_command.action.to_string().into(),
			})
			.collect();

		let thumbnail_url = row.thumbnail_url.to_string();
		let needs_thumbnail = !model::apply_cached_thumbnail(&mut row) && !thumbnail_url.is_empty();

		window.set_selected_game_row(row);
		let state = window.global::<crate::GameDetailsState>();
		state.set_provider_name(game.provider_id.display_name().into());
		state.set_show_wine_folders(cfg!(target_os = "linux"));
		model::sync_vec_model(&self.models.game_details.provider_actions, provider_actions);
		window.set_game_selected(true);

		if needs_thumbnail {
			fetch::fetch_selected_thumbnail(self.window(), thumbnail_url);
		}
	}

	pub fn hide_game_details(&self) {
		self.clear_selected_game();
		self.models.game_details.clear();

		let Some(window) = self.ui() else {
			return;
		};

		window.set_game_selected(false);
		window.set_selected_game_row(GameRowData::default());
		let state = window.global::<crate::GameDetailsState>();
		state.set_provider_name("".into());
		state.set_show_wine_folders(false);
	}
}
