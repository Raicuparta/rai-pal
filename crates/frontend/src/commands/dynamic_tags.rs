use std::{
	sync::{
		Arc,
		atomic::{AtomicBool, Ordering},
	},
	thread,
	time::Duration,
};

use rai_pal_backend::{
	local_database::{app_database::Db, game_database::GameDatabase},
	mods::dynamic_tags::refresh_dynamic_tags,
};

use crate::{
	commands::{CommandHandler, query::ScrollBehavior},
	runtime,
};

const CHECK_INTERVAL: Duration = Duration::from_secs(30);

static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn start(database: Arc<Db>) {
	thread::spawn(move || {
		loop {
			refresh(&database);
			thread::sleep(CHECK_INTERVAL);
		}
	});
}

fn refresh(database: &Db) {
	if RUNNING.swap(true, Ordering::SeqCst) {
		return;
	}

	let changed = match runtime::block_on(refresh_dynamic_tags(database, false)) {
		Ok(changed) => changed,
		Err(err) => {
			log::error!("Failed to refresh dynamic tag values: {err}");
			RUNNING.store(false, Ordering::SeqCst);
			return;
		}
	};

	if changed && let Err(err) = database.refresh_game_mod_tags() {
		log::error!("Failed to refresh game mod tags after dynamic tag update: {err}");
		RUNNING.store(false, Ordering::SeqCst);
		return;
	}

	RUNNING.store(false, Ordering::SeqCst);

	if !changed {
		return;
	}

	runtime::invoke_on_ui(move || {
		if let Some(handler) = CommandHandler::current() {
			handler.start_query(Duration::ZERO, ScrollBehavior::Keep);
			handler.reload_selected_game();
		}
	});
}
