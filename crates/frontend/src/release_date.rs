use rai_pal_backend::{mods::manifest::Mod, result::LogErrExt};

pub fn mod_release_date(game_mod: &Mod) -> String {
	display(game_mod.release_date())
}

pub fn display(date: Option<&str>) -> String {
	let Some(date) = date else {
		return String::new();
	};

	let date = date.get(0..10).unwrap_or(date);
	let mut parts = date.split('-');
	let year = parts.next().unwrap_or_default();
	let month = parts.next().map_or(0, |month| {
		month
			.parse::<u32>()
			.ok_or_log(&format!("Failed to parse release month {month}"))
			.unwrap_or_default()
	});
	let day = parts.next().unwrap_or_default();

	if year.is_empty() {
		return String::new();
	}

	let mut display_parts = Vec::new();

	let month = month_name(month);
	if !month.is_empty() {
		display_parts.push(month);
	}

	if !day.is_empty() {
		display_parts.push(day);
	}

	if display_parts.is_empty() {
		return year.to_string();
	}

	format!("{}, {}", display_parts.join(" "), year)
}

const MONTHS: [&str; 12] = [
	"January",
	"February",
	"March",
	"April",
	"May",
	"June",
	"July",
	"August",
	"September",
	"October",
	"November",
	"December",
];

fn month_name(month: u32) -> &'static str {
	match usize::try_from(month) {
		Ok(month) if (1..=MONTHS.len()).contains(&month) => MONTHS[month - 1],
		_ => "",
	}
}
