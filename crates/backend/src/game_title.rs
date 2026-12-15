use std::collections::HashSet;

use lazy_regex::{regex, regex_replace_all};
use unicode_normalization::UnicodeNormalization;

static DEMO_REGEX: &lazy_regex::Lazy<regex::Regex> = regex!(r"(?i)[\((\s+)]demo\)?$");
static BRACKETS_REGEX: &lazy_regex::Lazy<regex::Regex> = regex!(r"\[.*?\]|\(.*?\)|\{.*?\}|<.*?>");
static SEPARATORS_REGEX: &lazy_regex::Lazy<regex::Regex> = regex!(r"\s-\s.+");
static EDITION_REGEX: &lazy_regex::Lazy<regex::Regex> =
	regex!(r"\b(?:standard|pc|deluxe|collectors|ultimate|definitive)\s+edition.*$");

// Titles given by the game providers can have all sorts of trash.
// But we want to be able to use the titles to match some local and remote games.
// So we need to normalize the titles.
// Some ways of normalizing the titles work for some games/providers, some work for others.
// So we have a list of different normalization methods, so we can try each one later.
// The remote DB mostly stores primary normalized titles, so generating all these
// variants here is what lets a local title like "Game - DLC" match the base game.
pub fn get_normalized_titles(title: &str) -> Vec<String> {
	// Order is important here. First items will be attempted first.
	let mut normalized_titles = vec![
		normalize_title(title),
		normalize_title(&DEMO_REGEX.replace_all(title, "")),
		normalize_title(&BRACKETS_REGEX.replace_all(title, "")),
		normalize_title(&SEPARATORS_REGEX.replace_all(title, "")),
		normalize_title(&EDITION_REGEX.replace_all(title, "")),
	];

	let mut seen = HashSet::new();

	// Remove duplicates without affecting the original order:
	normalized_titles.retain(|normalized_title| {
		!normalized_title.is_empty() && seen.insert(normalized_title.clone())
	});

	normalized_titles
}

const MAX_NORMALIZED_EXECUTABLE_BYTES: usize = 128;

pub fn normalize_executable_name(name: &str) -> String {
	let normalized = normalize_title(name);
	let mut end = normalized.len().min(MAX_NORMALIZED_EXECUTABLE_BYTES);
	while end > 0 && !normalized.is_char_boundary(end) {
		end -= 1;
	}
	normalized[..end].to_string()
}

fn normalize_title(title: &str) -> String {
	let decomposed = title.nfkd().collect::<String>();
	let normalized = regex_replace_all!(
		r"(\p{Script=Latin}|\p{Script=Greek}|\p{Script=Cyrillic})\p{M}+",
		&decomposed,
		"$1"
	);

	regex_replace_all!(r"[^\p{L}\p{N}\p{M}]+", &normalized, "").to_lowercase()
}

pub fn is_probably_demo(title: &str) -> bool {
	DEMO_REGEX.is_match(title)
}
