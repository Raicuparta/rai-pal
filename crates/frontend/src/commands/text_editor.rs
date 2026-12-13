use std::{
	cell::RefCell,
	io::{Read, Seek, SeekFrom},
	path::{Path, PathBuf},
	sync::{
		Arc,
		atomic::{AtomicU64, Ordering},
		mpsc,
	},
	thread,
	time::Duration,
};

use notify::{EventKind, RecursiveMode, Watcher};
use rai_pal_backend::{open_better::open_detached_better, path_extensions::PathExt};
use slint::ComponentHandle;

use crate::{
	ActionKind, MainWindow, MessageContext, TextEditorState, action_state, notifications, runtime,
};

use super::{CommandHandler, on_command};

const MAX_EDITOR_BYTES: u64 = 256 * 1024;

#[derive(Default)]
pub struct TextEditor {
	open: RefCell<Option<OpenTextEditor>>,
	generation: Arc<AtomicU64>,
}

struct OpenTextEditor {
	target: TextEditorTarget,
	title: String,
	read_only: bool,
	truncated: bool,
	_watcher: Option<notify::RecommendedWatcher>,
}

#[derive(Clone)]
struct TextEditorTarget {
	path: PathBuf,
}

struct EditorText {
	text: String,
	truncated: bool,
}

impl EditorText {
	fn read(path: &Path) -> std::io::Result<Self> {
		let mut file = fs_err::File::open(path)?;
		let len = file.metadata()?.len();
		let truncated = len > MAX_EDITOR_BYTES;
		let mut bytes = Vec::new();

		if truncated {
			file.seek(SeekFrom::Start(len - MAX_EDITOR_BYTES))?;
			file.read_to_end(&mut bytes)?;

			if let Some(newline) = bytes.iter().position(|byte| *byte == b'\n')
				&& newline + 1 < bytes.len()
			{
				bytes.drain(..=newline);
			}
		} else {
			file.read_to_end(&mut bytes)?;
		}

		Ok(Self {
			text: String::from_utf8_lossy(&bytes).into_owned(),
			truncated,
		})
	}
}

impl TextEditor {
	fn open(&self, path: PathBuf, title: String, read_only: bool, text: EditorText) {
		let watch_id = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
		self.open.borrow_mut().take();

		let truncated = text.truncated;
		let watcher = watch_editor_file(path.clone(), text, Arc::clone(&self.generation), watch_id);

		self.open.replace(Some(OpenTextEditor {
			target: TextEditorTarget { path },
			title,
			read_only,
			truncated,
			_watcher: watcher,
		}));
	}

	fn target(&self) -> Option<TextEditorTarget> {
		self.open.borrow().as_ref().map(|open| open.target.clone())
	}

	fn base(&self) -> Option<(String, bool)> {
		self.open
			.borrow()
			.as_ref()
			.map(|open| (open.title.clone(), open.read_only))
	}

	fn set_truncated(&self, truncated: bool) {
		if let Some(open) = self.open.borrow_mut().as_mut() {
			open.truncated = truncated;
		}
	}

	fn is_truncated(&self) -> bool {
		self.open
			.borrow()
			.as_ref()
			.is_some_and(|open| open.truncated)
	}

	fn close(&self) {
		self.generation.fetch_add(1, Ordering::Relaxed);
		self.open.borrow_mut().take();
	}
}

fn apply_editor_text(
	window: &MainWindow,
	title: &str,
	read_only: bool,
	text: &str,
	truncated: bool,
	reset_scroll: bool,
) {
	let state = window.global::<TextEditorState>();

	state.set_title(title.into());
	state.set_read_only(read_only || truncated);
	state.set_truncated(truncated);
	state.set_wrap(truncated);

	if reset_scroll {
		state.set_text(text.into());
		state.set_reset_scroll_revision(state.get_reset_scroll_revision() + 1);
	} else {
		state.set_scroll_revision(state.get_scroll_revision() + 1);
		state.set_text(text.into());
	}
}

impl CommandHandler {
	pub fn open_text_editor(&self, path: PathBuf, title: String) {
		self.open_text_file(path, title, false);
	}

	pub fn view_text_file(&self, path: PathBuf, title: String) {
		self.open_text_file(path, title, true);
	}

	fn open_text_file(&self, path: PathBuf, title: String, read_only: bool) {
		let window = self.window();
		let read_path = path.clone();

		thread::spawn(move || {
			let result = EditorText::read(&read_path);

			runtime::with_ui_window(&window, move |window| {
				let Some(handler) = Self::current() else {
					return;
				};

				match result {
					Ok(text) => handler.show_text_editor(&window, path, title, text, read_only),
					Err(err) => notifications::error(
						&window,
						notifications::data(MessageContext::None, &err),
					),
				}
			});
		});
	}

	fn show_text_editor(
		&self,
		window: &MainWindow,
		path: PathBuf,
		title: String,
		text: EditorText,
		read_only: bool,
	) {
		apply_editor_text(window, &title, read_only, &text.text, text.truncated, true);

		let state = window.global::<TextEditorState>();
		state.set_dirty(false);
		state.set_open(true);

		self.text_editor.open(path, title, read_only, text);
	}

	pub fn save_text_editor(&self) {
		if self.text_editor.is_truncated() {
			return;
		}
		let Some(target) = self.text_editor.target() else {
			return;
		};
		let Some(window) = self.ui() else {
			return;
		};
		let content = window.global::<TextEditorState>().get_text();
		let action_id = action_state::key(
			ActionKind::SaveTextEditor,
			window.global::<TextEditorState>().get_title(),
		);
		let dirty_window = window.as_weak();

		self.spawn_action(action_id, MessageContext::None, move || {
			fs_err::write(&target.path, content.as_str())?;

			crate::runtime::invoke_on_ui(move || {
				if let Some(upgraded_window) = dirty_window.upgrade() {
					upgraded_window.global::<TextEditorState>().set_dirty(false);
				}
			});

			Ok::<(), std::io::Error>(())
		});
	}

	pub fn open_text_editor_path(&self, open_folder: bool) {
		let Some(target) = self.text_editor.target() else {
			return;
		};
		let Some(window) = self.ui() else {
			return;
		};

		let result = if open_folder || !target.path.is_file() {
			target.path.open_folder_or_parent()
		} else {
			open_detached_better(&target.path)
		};

		if let Err(err) = result {
			notifications::error(&window, notifications::data(MessageContext::None, &err));
		}
	}

	pub fn close_text_editor(&self) {
		self.text_editor.close();
	}

	pub fn mark_text_editor_dirty(&self) {
		let Some(window) = self.ui() else {
			return;
		};

		window.global::<TextEditorState>().set_dirty(true);
	}

	fn apply_external_text_editor_content(&self, text: EditorText) {
		let Some(window) = self.ui() else {
			return;
		};
		let Some((title, read_only)) = self.text_editor.base() else {
			return;
		};

		self.text_editor.set_truncated(text.truncated);
		apply_editor_text(
			&window,
			&title,
			read_only,
			&text.text,
			text.truncated,
			false,
		);
	}
}

fn watch_editor_file(
	path: PathBuf,
	last_text: EditorText,
	generation: Arc<AtomicU64>,
	watch_id: u64,
) -> Option<notify::RecommendedWatcher> {
	let mut last_content = last_text.text;
	let mut last_truncated = last_text.truncated;
	let (sender, receiver) = mpsc::channel();
	let mut watcher = match notify::recommended_watcher(move |event| {
		let _ = sender.send(event);
	}) {
		Ok(watcher) => watcher,
		Err(err) => {
			log::warn!("Failed to create editor file watcher: {err}");
			return None;
		}
	};

	let parent = path.parent()?;

	if let Err(err) = watcher.watch(parent, RecursiveMode::NonRecursive) {
		log::warn!("Failed to watch editor file: {err}");
		return None;
	}

	thread::spawn(move || {
		loop {
			match receiver.recv() {
				Ok(Ok(event)) => {
					if matches!(event.kind, EventKind::Access(_)) {
						continue;
					}
				}
				Ok(Err(err)) => {
					log::warn!("Editor file watcher error: {err}");
					continue;
				}
				Err(_) => return,
			}

			if generation.load(Ordering::Relaxed) != watch_id {
				return;
			}

			while receiver.recv_timeout(Duration::from_millis(250)).is_ok() {}

			if generation.load(Ordering::Relaxed) != watch_id {
				return;
			}

			let Ok(contents) = EditorText::read(&path) else {
				continue;
			};

			if contents.text == last_content && contents.truncated == last_truncated {
				continue;
			}
			last_content.clone_from(&contents.text);
			last_truncated = contents.truncated;

			let result = slint::invoke_from_event_loop({
				let generation = Arc::clone(&generation);
				move || {
					if generation.load(Ordering::Relaxed) != watch_id {
						return;
					}
					let Some(handler) = CommandHandler::current() else {
						return;
					};
					handler.apply_external_text_editor_content(contents);
				}
			});

			if result.is_err() {
				return;
			}
		}
	});

	Some(watcher)
}

pub fn register(window: &MainWindow) {
	on_command!(window, TextEditorState, on_request_save, || handler => {
		handler.save_text_editor();
	});
	on_command!(window, TextEditorState, on_text_changed, |_text| handler => {
		handler.mark_text_editor_dirty();
	});
	on_command!(window, TextEditorState, on_request_open_file, || handler => {
		handler.open_text_editor_path(false);
	});
	on_command!(window, TextEditorState, on_request_open_folder, || handler => {
		handler.open_text_editor_path(true);
	});
	on_command!(window, TextEditorState, on_closed, || handler => {
		handler.close_text_editor();
	});
}
