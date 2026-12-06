use std::path::{Component, Path, PathBuf};

use fs_err as fs;

use crate::{
	app_paths,
	result::{Error, Result},
};

const MAX_FILE_SIZE: usize = 1024 * 1024;

fn validate_component(value: &str, label: &str) -> Result {
	let mut components = Path::new(value).components();
	let valid = !value.is_empty()
		&& matches!(components.next(), Some(Component::Normal(_)))
		&& components.next().is_none();

	if !valid {
		return Err(Error::SharedModFile(format!("Invalid {label} `{value}`")));
	}

	Ok(())
}

fn file_path(mod_id: &str, file_name: &str) -> Result<PathBuf> {
	validate_component(mod_id, "mod ID")?;
	validate_component(file_name, "file name")?;
	Ok(app_paths::shared_mods_path()?.join(mod_id).join(file_name))
}

pub fn read(mod_id: &str, file_name: &str) -> Result<String> {
	let path = file_path(mod_id, file_name)?;
	let metadata = fs::metadata(&path)?;

	if metadata.len() > MAX_FILE_SIZE as u64 {
		return Err(Error::SharedModFile(format!(
			"File `{}` is too large",
			path.display()
		)));
	}

	let bytes = fs::read(&path)?;
	String::from_utf8(bytes)
		.map_err(|_| Error::SharedModFile(format!("File `{}` is not valid UTF-8", path.display())))
}

pub fn write(mod_id: &str, file_name: &str, contents: &str) -> Result {
	if contents.len() > MAX_FILE_SIZE {
		return Err(Error::SharedModFile(
			"File contents are too large".to_string(),
		));
	}

	let path = file_path(mod_id, file_name)?;
	if let Some(parent) = path.parent() {
		fs::create_dir_all(parent)?;
	}
	fs::write(path, contents)?;
	Ok(())
}
