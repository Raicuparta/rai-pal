use rai_pal_backend::{
	architecture::Architecture,
	game::Game,
	game_engines::game_engine::{EngineBrand, EngineVersionNumbers, EngineVersionRange},
	mods::manifest::Mod,
	operating_system::OperatingSystem,
};

pub fn game_engine_text(game: &Game) -> String {
	let mut parts = Vec::new();

	if let Some(engine) = game.engine_brand {
		parts.push(engine.to_string());
	}

	if let Some(major) = game.engine_version_major {
		parts.push(display_version(
			major,
			game.engine_version_minor,
			game.engine_brand,
		));
	}

	if let Some(unity_backend) = game.unity_backend {
		parts.push(unity_backend.to_string());
	}

	let platform = platform_text(game.executable_os, game.architecture);
	if !platform.is_empty() {
		parts.push(platform);
	}

	parts.join(" ")
}

pub fn mod_engine_text(game_mod: &Mod) -> String {
	let mut parts = Vec::new();

	if let Some(engine) = game_mod.engine {
		parts.push(engine.to_string());
	}

	if let Some(range) = &game_mod.engine_version_range
		&& let Some(range) = version_range(range, game_mod.engine)
	{
		parts.push(range);
	}

	if let Some(unity_backend) = game_mod.unity_backend {
		parts.push(unity_backend.to_string());
	}

	let platform = platform_text(game_mod.game_os, game_mod.architecture);
	if !platform.is_empty() {
		parts.push(platform);
	}

	parts.join(" ")
}

fn display_version(major: u32, minor: Option<u32>, engine: Option<EngineBrand>) -> String {
	let major = display_major(major, engine);

	minor.map_or_else(|| major.to_string(), |minor| format!("{major}.{minor}"))
}

fn version_range(range: &EngineVersionRange, engine: Option<EngineBrand>) -> Option<String> {
	let versions = [range.minimum.as_ref(), range.maximum.as_ref()]
		.into_iter()
		.flatten()
		.map(|version| version_numbers(version, engine))
		.collect::<Vec<_>>();

	if versions.is_empty() {
		None
	} else {
		Some(versions.join(" - "))
	}
}

fn version_numbers(version: &EngineVersionNumbers, engine: Option<EngineBrand>) -> String {
	display_version(version.major, version.minor, engine)
}

fn display_major(major: u32, engine: Option<EngineBrand>) -> u32 {
	if engine == Some(EngineBrand::Unity) && major > 5000 {
		major / 1000
	} else {
		major
	}
}

fn platform_text(os: Option<OperatingSystem>, architecture: Option<Architecture>) -> String {
	[
		os.map(|os| os.to_string()),
		architecture.map(|architecture| architecture.to_string()),
	]
	.into_iter()
	.flatten()
	.collect::<Vec<_>>()
	.join(" ")
}
