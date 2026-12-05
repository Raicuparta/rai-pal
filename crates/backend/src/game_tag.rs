use crate::filter_views::FilterValueLabel;
use rai_pal_proc_macros::serde_enum;

#[serde_enum]
pub enum GameTag {
	VR,
	Demo,
}

impl GameTag {
	pub const fn label(&self) -> FilterValueLabel {
		match self {
			Self::VR => FilterValueLabel::TagVr,
			Self::Demo => FilterValueLabel::TagDemo,
		}
	}
}
