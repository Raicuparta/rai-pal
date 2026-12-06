use std::{env, fmt, num, path::PathBuf, result, time::SystemTimeError};

use std::fmt::Write as _;

use lazy_regex::regex;

use crate::{
	game_engines::game_engine::EngineBrand, game_providers::game_provider::GameProviderId,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error(transparent)]
	Io(#[from] std::io::Error),

	#[error("{}", format_error_sources(.0))]
	Reqwest(#[from] reqwest::Error),

	#[error(transparent)]
	Zip(#[from] zip::result::ZipError),

	#[error(transparent)]
	Json(#[from] serde_json::Error),

	#[error(transparent)]
	ChronoParse(#[from] chrono::ParseError),

	#[error(transparent)]
	Rusql(#[from] rusqlite::Error),

	#[error(transparent)]
	Env(#[from] env::VarError),

	#[error(transparent)]
	UrlEncode(#[from] serde_urlencoded::ser::Error),

	#[error(transparent)]
	HeaderToStr(#[from] reqwest::header::ToStrError),

	#[error(transparent)]
	TryFromInt(#[from] num::TryFromIntError),

	#[error(transparent)]
	Regex(#[from] regex::Error),

	#[error(transparent)]
	SteamLocate(#[from] steamlocate::error::Error),

	#[error(transparent)]
	SystemTime(#[from] SystemTimeError),

	#[error(transparent)]
	ParseInt(#[from] num::ParseIntError),

	#[error(transparent)]
	Utf8(#[from] std::str::Utf8Error),

	#[error("Invalid type `{0}` in binary vdf for key {1}")]
	InvalidBinaryVdfType(u8, String),

	#[error("Failed to find app data folder")]
	AppDataNotFound(),

	#[error("Failed to parse path (possibly because is a non-UTF-8 string) `{0}`")]
	InvalidOsStr(String),

	#[error("Failed to get folder parent for path `{0}`")]
	PathParentNotFound(PathBuf),

	#[error("Tried to read empty file `{0}`")]
	EmptyFile(PathBuf),

	#[error(
		"Failed to find Steam cache file. **Try restarting Steam**. (Tried to read from `{0}`)"
	)]
	SteamAppInfoNotFound(PathBuf),

	#[error("Failed to find any Steam installation")]
	SteamDirNotFound(),

	#[error("Steam Proton handling error: {0}")]
	SteamProton(String),

	#[error("Itch handling error: {0}")]
	Itch(String),

	#[error("Failed to retrieve Unity version from asset `{0}`")]
	FailedToParseUnityVersionAsset(PathBuf),

	#[error(
		"Failed to install mod, because the known game information is insufficient. Missing information: `{0}`. Game: `{1}`"
	)]
	ModInstallInfoInsufficient(String, String),

	#[error("Local mod manifest in `{0}` defines 'download' section, makes no sense.")]
	LocalModCantDefineDownload(String),

	#[error("Failed to get game data from path `{0}`")]
	FailedToGetGameFromPath(PathBuf),

	#[error("This game has already been added before: `{0}`")]
	GameAlreadyAdded(PathBuf),

	#[error("Data entry not found: `{0}`")]
	DataEntryNotFound(String),

	#[error("Unity backend not known for mod `{0}`")]
	UnityBackendUnknown(String),

	#[error(
		"Provider ID {0} is invalid for this action, or not supported in the current platform."
	)]
	InvalidProviderId(String),

	#[error(
		"This operation requires game `{0}` to be installed, but the installed game wasn't found."
	)]
	GameNotInstalled(String),

	#[error("This operation requires mod `{0}` to be installed.")]
	ModNotInstalled(String),

	#[error("Game `{0}` is no longer in the local database. Refresh the games list and try again.")]
	GameNotFound(String),

	#[error("Game is missing an external ID for provider {0}.")]
	MissingGameExternalId(GameProviderId),

	#[error("Mod `{0}` is no longer in the local mod list. Refresh the mods and try again.")]
	ModNotFound(String),

	#[error("Failed to find game executable at `{0}`")]
	NoExecutableFound(PathBuf),

	#[error("Failed to acquire lock for database: `{0}`")]
	DatabaseLockFailed(String),

	#[error("Auth failed: `{0}`")]
	Auth(String),

	#[error("Shared mod file error: `{0}`")]
	SharedModFile(String),

	#[error("Failed to find mod manifest in path: `{0}`")]
	ManifestNotFound(String),

	#[error("Provider {0} doesn't support this operation: `{1}`")]
	UnsupportedProviderOperation(GameProviderId, String),

	#[error(
		"Can't launch game `{0}` with environment variables required by installed mod(s) `{2}`: {1} can't set them with how it launches this game. Launch the game another way, or uninstall the mod(s) that need them."
	)]
	UnsupportedGameEnvironment(String, GameProviderId, String),

	#[error("Game engine {0} doesn't support this operation: `{1}`")]
	UnsupportedEngineOperation(EngineBrand, String),

	#[error("Game engine detection missing for this operation: `{0}`")]
	OperationRequiresEngine(String),

	#[error("Required information for mod with ID `{0}` is missing. Expected `{1}`")]
	ModInfoMissing(String, String),

	#[error("No command fount for opening `{0}`")]
	NoCommandForOpen(String),

	#[error("Can't do this without a game. If possible, try it from the games tab instead.")]
	GameNeeded(),

	#[error("Wine prefix not initialized at `{0}`. Please start the game at least once first.")]
	WinePrefixNotInitialized(PathBuf),

	#[error(
		"Couldn't find the Wine user's AppData folder in the prefix at `{0}`. Please start the game at least once first."
	)]
	WineRoamingAppDataNotFound(PathBuf),

	#[error("{message}: {source}")]
	Context {
		message: String,
		#[source]
		source: Box<Self>,
	},
}

fn format_error_sources(error: &(impl std::error::Error + ?Sized)) -> String {
	let mut message = error.to_string();

	let mut source = std::error::Error::source(error);
	while let Some(err) = source {
		let _ = write!(message, ": {err}");
		source = std::error::Error::source(err);
	}

	message
}

pub trait ContextResult<T> {
	fn context(self, message: impl fmt::Display) -> Result<T>;
	fn with_context<C, F>(self, f: F) -> Result<T>
	where
		C: fmt::Display,
		F: FnOnce() -> C;
}

impl<T, E: Into<Error>> ContextResult<T> for std::result::Result<T, E> {
	fn context(self, message: impl fmt::Display) -> Result<T> {
		self.map_err(|error| Error::Context {
			message: message.to_string(),
			source: Box::new(error.into()),
		})
	}

	fn with_context<C, F>(self, f: F) -> Result<T>
	where
		C: fmt::Display,
		F: FnOnce() -> C,
	{
		self.map_err(|error| Error::Context {
			message: f().to_string(),
			source: Box::new(error.into()),
		})
	}
}

impl serde::Serialize for Error {
	fn serialize<S>(&self, serializer: S) -> result::Result<S::Ok, S::Error>
	where
		S: serde::ser::Serializer,
	{
		serializer.serialize_str(self.to_string().as_ref())
	}
}

pub type Result<T = ()> = result::Result<T, Error>;

pub trait LogErrExt<T, E> {
	fn ok_or_log(self, message: &str) -> Option<T>;
}

impl<T, E> LogErrExt<T, E> for result::Result<T, E>
where
	E: fmt::Display,
{
	fn ok_or_log(self, message: &str) -> Option<T> {
		match self {
			Ok(val) => Some(val),
			Err(err) => {
				log::warn!("{message}: {err}");
				None
			}
		}
	}
}
