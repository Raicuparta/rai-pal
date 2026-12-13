use std::{
	collections::HashMap,
	path::{Path, PathBuf},
};

use crate::{
	app_paths,
	architecture::Architecture,
	game_engines::{
		game_engine::EngineBrand,
		gamemaker, godot,
		unity::{self, UnityBackend},
		unreal,
	},
	game_external_id::{ExternalIds, GameIdKind},
	game_providers::{
		game_provider::GameProviderId,
		provider_command::{ProviderCommand, ProviderCommandAction, ProviderCommandKind},
	},
	game_tag::GameTag,
	game_title::{get_normalized_titles, is_probably_demo, normalize_executable_name},
	operating_system::{self, OperatingSystem},
	path_extensions::PathExt,
	result::{Error, Result},
};

pub const EXE_SWAP_BACKUP_SUFFIX: &str = ".rai-pal-orig";

pub fn exe_swap_backup_path(exe_path: &Path) -> Option<PathBuf> {
	let file_name = exe_path.file_name()?.to_str()?;
	Some(exe_path.with_file_name(format!("{file_name}{EXE_SWAP_BACKUP_SUFFIX}")))
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct Game {
	pub provider_id: GameProviderId,
	pub game_id: String,
	pub external_ids: ExternalIds,
	pub display_title: String,
	pub title_discriminator: Option<String>,
	pub thumbnail_url: Option<String>,
	pub release_date_rfc3339: Option<String>,
	pub exe_path: Option<PathBuf>,
	pub engine_brand: Option<EngineBrand>,
	pub engine_version_major: Option<u32>,
	pub engine_version_minor: Option<u32>,
	pub engine_version_patch: Option<u32>,
	pub engine_version_display: Option<String>,
	pub unity_backend: Option<UnityBackend>,
	pub architecture: Option<Architecture>,
	pub executable_os: Option<OperatingSystem>,
	pub supported_os: Vec<OperatingSystem>,
	pub tags: Vec<GameTag>,
	pub provider_commands: Vec<ProviderCommand>,
}

impl Game {
	pub fn new(provider_id: GameProviderId, game_id: String, title: String) -> Self {
		let normalized_titles = get_normalized_titles(&title);
		let mut game = Self::new_internal(provider_id, game_id, title);

		game.external_ids.insert(provider_id, game.game_id.clone());
		game.external_ids
			.insert_all(GameIdKind::NormalizedTitle, normalized_titles);

		game
	}

	pub fn new_local_files(game_id: String, title: String) -> Self {
		Self::new_internal(GameProviderId::LocalFiles, game_id, title)
	}

	fn new_internal(provider_id: GameProviderId, game_id: String, title: String) -> Self {
		let mut game = Self {
			provider_id,
			game_id,
			external_ids: ExternalIds::default(),
			display_title: title,
			title_discriminator: None,
			thumbnail_url: None,
			release_date_rfc3339: None,
			exe_path: None,
			engine_brand: None,
			engine_version_major: None,
			engine_version_minor: None,
			engine_version_patch: None,
			engine_version_display: None,
			unity_backend: None,
			architecture: None,
			executable_os: None,
			supported_os: Vec::default(),
			tags: Vec::default(),
			provider_commands: Vec::default(),
		};

		if is_probably_demo(&game.display_title) {
			game.add_tag(GameTag::Demo);
		}

		game
	}

	pub fn open_game_folder(&self) -> Result {
		self.try_get_exe_path()?.open_folder_or_parent()
	}

	pub fn open_mods_folder(&self) -> Result {
		self.get_installed_mods_folder()?.open_folder_or_parent()
	}

	pub async fn delete_mods_folder(&self) -> Result {
		let folder = self.get_installed_mods_folder()?;
		fs_err::tokio::remove_dir_all(folder).await?;
		Ok(())
	}

	pub fn get_installed_mods_folder(&self) -> Result<PathBuf> {
		let installed_mods_folder = self.get_installed_mods_folder_path()?;
		fs_err::create_dir_all(&installed_mods_folder)?;

		Ok(installed_mods_folder)
	}

	pub fn mods_folder_exists(&self) -> bool {
		self.get_installed_mods_folder_path()
			.is_ok_and(|folder| folder.is_dir())
	}

	pub fn mods_folder_has_files(&self) -> bool {
		self.get_installed_mods_folder_path().is_ok_and(|folder| {
			fs_err::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some())
		})
	}

	pub fn get_installed_mods_folder_path(&self) -> Result<PathBuf> {
		Ok(app_paths::installed_mods_path()?.join(self.try_get_exe_path()?.hash_string()))
	}

	pub fn try_get_exe_path(&self) -> Result<&Path> {
		Ok(self
			.exe_path
			.as_ref()
			.ok_or_else(|| Error::GameNotInstalled(self.display_title.clone()))?)
	}

	// Sometimes we mess with the game exe (like for native Linux games, unless by the time you're reading this that process has changed and we don't do that anymore, in which case whoops tehe).
	// In those cases we sometimes need to get the original backup of the real game exe to do things like parsing the game engine stuff.
	pub fn original_exe_path(&self) -> PathBuf {
		let Some(exe_path) = self.exe_path.as_ref() else {
			return PathBuf::new();
		};

		exe_swap_backup_path(exe_path)
			.filter(|backup_path| backup_path.is_file())
			.unwrap_or_else(|| exe_path.clone())
	}

	pub fn try_get_exe_name(&self) -> Result<String> {
		let path = self.try_get_exe_path()?;
		path.file_name()
			.and_then(|file_name| file_name.to_str())
			.map(std::string::ToString::to_string)
			.ok_or_else(|| Error::InvalidOsStr(path.display().to_string()))
	}

	pub fn get_provider_external_id(&self) -> Option<&str> {
		self.external_ids.first(self.provider_id)
	}

	pub fn try_get_provider_external_id(&self) -> Result<&str> {
		self.get_provider_external_id()
			.ok_or(Error::MissingGameExternalId(self.provider_id))
	}

	pub fn add_provider_command(
		&mut self,
		action: ProviderCommandAction,
		kind: ProviderCommandKind,
	) -> &mut Self {
		let command = ProviderCommand { action, kind };

		if let Some(existing_command) = self
			.provider_commands
			.iter_mut()
			.find(|existing| existing.action == action)
		{
			*existing_command = command;
		} else {
			self.provider_commands.push(command);
			self.provider_commands.sort_by_key(|sorted| sorted.action);
		}

		self
	}

	pub fn get_provider_command(&self, action: ProviderCommandAction) -> Option<&ProviderCommand> {
		self.provider_commands
			.iter()
			.find(|command| command.action == action)
	}

	pub fn full_title(&self) -> String {
		self.title_discriminator.as_ref().map_or_else(
			|| self.display_title.clone(),
			|discriminator| format!("{} ({})", self.display_title, discriminator),
		)
	}

	pub fn add_supported_os(&mut self, os: OperatingSystem) -> &mut Self {
		if !self.supported_os.contains(&os) {
			self.supported_os.push(os);
		}

		self
	}

	pub fn add_tag(&mut self, tag: GameTag) -> &mut Self {
		if self.tags.contains(&tag) {
			return self;
		}

		self.tags.push(tag);
		self
	}

	pub fn set_executable(&mut self, exe_path: &Path) -> &mut Self {
		const VALID_EXTENSIONS: [&str; 3] = ["exe", "x86_64", "x86"];

		if !exe_path.is_file() {
			return self;
		}

		self.add_provider_command(
			ProviderCommandAction::StartViaExe,
			ProviderCommandKind::Path(exe_path.to_path_buf(), Vec::default()),
		);

		// We ignore games that don't have an extension.
		if let Some(extension) = exe_path.extension().and_then(|ext| ext.to_str()) {
			if !VALID_EXTENSIONS.contains(&extension.to_lowercase().as_str()) {
				return self;
			}

			self.exe_path = Some(exe_path.normalize());

			if let Some(normalized_executable_name) = exe_path
				.file_stem()
				.and_then(|file_stem| file_stem.to_str())
				.map(normalize_executable_name)
			{
				self.external_ids
					.map
					.remove(&GameIdKind::NormalizedExecutable);
				self.external_ids
					.insert(GameIdKind::NormalizedExecutable, normalized_executable_name);
			}

			self.executable_os = Some(operating_system::get_os_from_path(
				&self.original_exe_path(),
			));

			// Order matters here. We're checking all sequentially, so we should leave the most expensive ones last.
			let _ = unity::process_game(self)
				|| unreal::process_game(self)
				|| godot::process_game(self)
				|| gamemaker::process_game(self);
		}

		self
	}

	pub fn refresh_executable(&mut self) -> Result<&mut Self> {
		if let Some(exe_path) = self.exe_path.clone() {
			self.set_executable(&exe_path);
		} else {
			return Err(Error::GameNotInstalled(self.display_title.clone()));
		}
		Ok(self)
	}

	pub fn open_data_folder(&self) -> Result {
		if let Some(engine) = self.engine_brand {
			return match engine {
				EngineBrand::Unity => unity::open_data_folder(self),
				EngineBrand::Unreal => unreal::open_data_folder(self),
				EngineBrand::Godot => godot::open_data_folder(self),
				EngineBrand::GameMaker => Err(Error::UnsupportedEngineOperation(
					engine,
					"open_data_folder".to_string(),
				)),
			};
		}

		Err(Error::OperationRequiresEngine(
			"open_data_folder".to_string(),
		))
	}

	pub fn get_roaming_app_data(&self) -> Result<PathBuf> {
		#[cfg(target_os = "linux")]
		{
			use crate::{game_providers::game_provider, wine};

			let provider = game_provider::get_provider(self.provider_id)?;
			let prefix_path = provider.get_wine_prefix_path(self)?;

			wine::get_roaming_app_data(&prefix_path)
		}

		#[cfg(not(target_os = "linux"))]
		{
			Ok(app_paths::base_dirs()?.config_dir().to_owned())
		}
	}
}

pub fn compute_title_discriminators(games: &mut [Game]) {
	let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
	for (idx, game) in games.iter().enumerate() {
		if game.exe_path.is_some() {
			groups
				.entry(game.display_title.clone())
				.or_default()
				.push(idx);
		}
	}

	for indices in groups.values() {
		if indices.len() <= 1 {
			continue;
		}

		let parents: Vec<Option<PathBuf>> = indices
			.iter()
			.map(|&idx| {
				games[idx]
					.exe_path
					.as_deref()
					.and_then(Path::parent)
					.map(Path::to_path_buf)
			})
			.collect();

		let all_same_folder = parents.windows(2).all(|pair| pair[0] == pair[1]);
		let folder_discriminators = if all_same_folder {
			vec![None; indices.len()]
		} else {
			folder_discriminators(&parents)
		};
		let file_discriminators = file_name_discriminators(games, indices, &parents);

		for (i, &idx) in indices.iter().enumerate() {
			let discriminator = match (&folder_discriminators[i], &file_discriminators[i]) {
				(Some(folder), Some(file)) => Some(format!("{folder} / {file}")),
				(Some(folder), None) => Some(folder.clone()),
				(None, Some(file)) => Some(file.clone()),
				(None, None) => None,
			};
			games[idx].title_discriminator = discriminator;
		}
	}
}

fn folder_discriminators(parents: &[Option<PathBuf>]) -> Vec<Option<String>> {
	let components: Vec<Vec<String>> = parents
		.iter()
		.map(|parent| {
			parent.as_deref().map_or_else(Vec::new, |parent| {
				parent
					.components()
					.rev()
					.map(|component| component.as_os_str().to_string_lossy().into_owned())
					.collect()
			})
		})
		.collect();

	let mut discriminators = vec![None; parents.len()];

	for level in 0.. {
		let mut seen: HashMap<&str, Vec<usize>> = HashMap::new();
		for (i, components) in components.iter().enumerate() {
			if let Some(component) = components.get(level) {
				seen.entry(component.as_str()).or_default().push(i);
			}
		}

		if seen.len() > 1 {
			for (component, member_indices) in &seen {
				for &member_idx in member_indices {
					discriminators[member_idx] = Some(component.to_string());
				}
			}
			break;
		}

		if seen.is_empty() {
			break;
		}
	}

	discriminators
}

fn file_name_discriminators(
	games: &[Game],
	indices: &[usize],
	parents: &[Option<PathBuf>],
) -> Vec<Option<String>> {
	let mut discriminators = vec![None; indices.len()];
	let mut folder_groups: HashMap<&Option<PathBuf>, Vec<usize>> = HashMap::new();
	for (i, parent) in parents.iter().enumerate() {
		folder_groups.entry(parent).or_default().push(i);
	}

	for group in folder_groups.values() {
		if group.len() <= 1 {
			continue;
		}

		let file_names: Vec<String> = group
			.iter()
			.map(|&i| {
				games[indices[i]]
					.exe_path
					.as_deref()
					.and_then(Path::file_name)
					.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
			})
			.collect();
		let file_stems: Vec<String> = group
			.iter()
			.map(|&i| {
				games[indices[i]]
					.exe_path
					.as_deref()
					.and_then(Path::file_stem)
					.map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
			})
			.collect();

		let same_stem = file_stems.windows(2).all(|pair| pair[0] == pair[1]);

		for (j, &i) in group.iter().enumerate() {
			discriminators[i] = if same_stem {
				games[indices[i]]
					.exe_path
					.as_deref()
					.and_then(Path::extension)
					.map(|extension| extension.to_string_lossy().into_owned())
					.or_else(|| Some(file_names[j].clone()))
			} else {
				Some(file_names[j].clone())
			};
		}
	}

	discriminators
}
