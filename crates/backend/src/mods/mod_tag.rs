#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ModTag {
	pub title: String,
	pub description: String,
	pub filterable: Option<bool>,
	pub dynamic: Option<ModTagDynamic>,
}

impl ModTag {
	pub fn is_filterable(&self) -> bool {
		self.filterable == Some(true) || self.dynamic.is_some()
	}
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModTagDynamic {
	pub url: String,
	pub per_hour: u32,
}
