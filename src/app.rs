use crate::{conf::Config, ui::TableColors};
use anyhow::{Context as _, Result};
use clipboard::{ClipboardContext, ClipboardProvider as _};
use csv::Writer;
use ratatui::{
	style::palette::tailwind,
	widgets::{ScrollbarState, TableState},
};
use serde::{Deserialize, Serialize};
use std::{
	borrow::Borrow,
	error::Error,
	fmt::Display,
	fs::{self, File},
	path::Path,
};
use tui_input::Input;

pub const PASSWORD_FILE: &str = "psu.csv";
pub const TEMP_FILE: &str = "psu.csv.temp";
pub const ITEM_HEIGHT: usize = 3;

#[derive(Debug, Default, PartialEq, Eq)]
pub enum CurrentScreen {
	#[default]
	Main,
	Popup(Kind),
	Error,
	Help,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Kind {
	#[default]
	Add,
	Edit,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum InputMode {
	#[default]
	Service,
	Login,
	Password,
}

#[derive(Default)]
pub struct PasswordTable {
	// Table
	pub table_state: TableState,
	// Scroll state table
	pub scroll_state: ScrollbarState,
	// Pallette for table
	pub colors: TableColors,
}

#[derive(Default)]
pub struct App {
	pub config: Config,
	// User form
	pub input: UserInput,
	// Vector with passwords
	pub items: Vec<Password>,
	// Current field
	pub input_mode: InputMode,
	// Save errors
	pub error_message: String,
	// Scroll
	pub error_scroll: u16,
	// Scroll state errors
	pub error_scrollbar: ScrollbarState,
	// Table app
	pub table: PasswordTable,
	// Current input mode
	pub current_screen: CurrentScreen,
}

impl App {
	pub fn new(config: Config) -> Self {
		let items = Self::read(config.path.join(PASSWORD_FILE)).unwrap_or_default();

		Self {
			config,
			table: PasswordTable {
				table_state: TableState::default().with_selected(0),
				scroll_state: ScrollbarState::new(items.len().saturating_sub(ITEM_HEIGHT)),
				colors: TableColors::new(&tailwind::GRAY),
			},
			items,
			..Default::default()
		}
	}

	pub fn show_error(&mut self, error: impl Display) {
		self.error_message = error.to_string();
		self.error_scroll = 0;
		self.error_scrollbar = ScrollbarState::new(self.error_message.lines().count().max(1)).position(0);
		self.current_screen = CurrentScreen::Error;
	}

	pub const fn next_row(&mut self) {
		let i = match self.table.table_state.selected() {
			Some(i) => {
				if i >= self.items.len() - 1 {
					0
				} else {
					i + 1
				}
			}
			None => 0,
		};
		self.table.table_state.select(Some(i));
		self.table.scroll_state = self.table.scroll_state.position(i * ITEM_HEIGHT);
	}

	pub const fn previous_row(&mut self) {
		let i = match self.table.table_state.selected() {
			Some(i) => {
				if i == 0 {
					self.items.len() - 1
				} else {
					i - 1
				}
			}
			None => 0,
		};
		self.table.table_state.select(Some(i));
		self.table.scroll_state = self.table.scroll_state.position(i * ITEM_HEIGHT);
	}

	pub const fn next_input_mode(&mut self) {
		self.input_mode = match self.input_mode {
			InputMode::Login => InputMode::Password,
			InputMode::Password => InputMode::Service,
			InputMode::Service => InputMode::Login,
		};
	}

	pub const fn prev_input_mode(&mut self) {
		self.input_mode = match self.input_mode {
			InputMode::Login => InputMode::Service,
			InputMode::Password => InputMode::Login,
			InputMode::Service => InputMode::Password,
		};
	}

	pub fn nex_column(&mut self) {
		self.table.table_state.select_next_column();
	}

	pub fn previous_column(&mut self) {
		self.table.table_state.select_previous_column();
	}

	pub fn add_password(&mut self) {
		let (service, login, password) = self.input.ref_array().into();
		let data = Password::new(service, login, password);

		self.items.push(data);
	}

	pub fn edit_password(&mut self) -> anyhow::Result<()> {
		let (service, login, password) = self.input.ref_array().into();

		let index = self.table.table_state.selected().context("No row selected")?;
		let data = &mut self.items[index];

		data.login = login.into();
		data.password = password.into();
		data.service = service.into();

		Ok(())
	}

	// Write password to PASSWORD_FILE
	pub fn write(&mut self) -> Result<()> {
		let final_path = self.config.path.join(PASSWORD_FILE);
		let temp_path = self.config.path.join(TEMP_FILE);

		create_csv_file(&temp_path)?;
		let mut wtr = get_writer(&temp_path)?;

		for password in &self.items {
			wtr.write_record(password.ref_array())?;
		}

		wtr.flush()?;

		fs::rename(temp_path, final_path)?;
		Ok(())
	}

	pub fn read<T>(path: T) -> anyhow::Result<Vec<Password>> where T: AsRef<Path> {
		let mut wtr = csv::Reader::from_path(&path)
			.map_err(|e| anyhow::anyhow!("failed to open {:?}: {e}", path.as_ref().display()))?;
		let vec: Vec<Password> = wtr.deserialize::<Password>().flatten().collect();

		Ok(vec)
	}

	pub fn delete(&mut self) {
		if let Some(index) = self.table.table_state.selected() {
			self.items.remove(index);
		}
	}

	pub fn modify(&mut self) {
		if let Some(index) = self.table.table_state.selected() {
			let data = &self.items[index];
			self.input = data.into();
		}
	}

	pub fn clip_row(&self) -> anyhow::Result<(), Box<dyn Error>> {
		if let Some(index) = self.table.table_state.selected() {
			let mut ctx = ClipboardContext::new()?;
			let password = self.items.get(index).context("No get Password.")?;

			ctx.set_contents(password.to_string())?;
		}

		Ok(())
	}

	pub fn clip_password(&self) -> anyhow::Result<(), Box<dyn Error>> {
		if let Some(index) = self.table.table_state.selected() {
			let mut ctx = ClipboardContext::new()?;
			let password = self.items.get(index).context("No get Password.")?;

			ctx.set_contents(password.password().into())?;
		}

		Ok(())
	}

	pub fn clip_column(&self) -> anyhow::Result<(), Box<dyn Error>> {
		if let Some(index) = self.table.table_state.selected() {
			let mut ctx = ClipboardContext::new()?;
			let password = self.items.get(index).context("No get Password.")?;

			let data = match self.table.table_state.selected_column() {
				Some(1) => password.login(),
				Some(0) => password.service(),
				_ => password.password(),
			};

			ctx.set_contents(data.into())?;
		}

		Ok(())
	}
}

fn get_writer<T>(path: T) -> Result<Writer<File>> where T: AsRef<Path> {
	Ok(csv::WriterBuilder::new()
		.delimiter(b',')
		.quote_style(csv::QuoteStyle::NonNumeric)
		.from_writer(std::fs::OpenOptions::new().create(true).append(true).open(path)?))
}

fn create_csv_file<T>(path: T) -> Result<()> where T: AsRef<Path> {
	let mut wtr = get_writer(path)?;
	wtr.write_record(["Service", "Login", "Password"])?;
	wtr.flush()?;

	Ok(())
}

pub trait Data {
	fn login(&self) -> &str;
	fn password(&self) -> &str;
	fn service(&self) -> &str;
}

#[derive(Clone, Debug, Default)]
pub struct UserInput {
	pub service: Input,
	pub login: Input,
	pub password: Input,
}

impl UserInput {
	pub fn reset_data(&mut self) {
		self.login.reset();
		self.password.reset();
		self.service.reset();
	}

	pub fn ref_array(&self) -> [&str; 3] {
		[self.service(), self.login(), self.password()]
	}

	pub fn from_array<T>(value: impl Borrow<[T; 3]>) -> Self where T: AsRef<str> {
		let value = value.borrow();
		Self {
			service: value[0].as_ref().into(),
			login: value[1].as_ref().into(),
			password: value[2].as_ref().into(),
		}
	}
}

impl Data for UserInput {
	fn login(&self) -> &str {
		self.login.value()
	}

	fn password(&self) -> &str {
		self.password.value()
	}

	fn service(&self) -> &str {
		self.service.value()
	}
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Password {
	pub service: String,
	pub login: String,
	pub password: String,
}

impl Password {
	pub fn new<T>(service: T, login: T, password: T) -> Self where T: AsRef<str> {
		Self {
			service: service.as_ref().into(),
			login: login.as_ref().into(),
			password: password.as_ref().into(),
		}
	}

	pub fn ref_array(&self) -> [&str; 3] {
		[self.service(), self.login(), self.password()]
	}
}

impl Display for Password {
	fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
		write!(f, "{}   {}   {}", self.service, self.login, self.password)
	}
}

impl Data for Password {
	fn login(&self) -> &str {
		&self.login
	}
	fn password(&self) -> &str {
		&self.password
	}

	fn service(&self) -> &str {
		&self.service
	}
}

impl<T: Borrow<Password>> From<T> for UserInput {
	fn from(value: T) -> Self {
		let value = value.borrow();
		Self {
			service: value.service().into(),
			login: value.login().into(),
			password: value.password().into(),
		}
	}
}

#[cfg(test)]
mod test_app {}
