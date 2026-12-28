use anyhow::{Context as _, Result};
use config::{Config as ConfigBuilder, File, FileFormat};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const CONFIG_FILE: &str = "config.toml";
const APP_NAME: &str = "psu";

#[derive(Deserialize, Serialize, Debug)]
pub struct Config {
	pub path: PathBuf,
	pub fields: Fields,
}

#[derive(Deserialize, Default, Serialize, Debug)]
pub struct Fields {
	input: String,
	login: String,
	service: String,
}

impl Config {
	pub const fn new(path: PathBuf, fields: Fields) -> Self {
		Self { path, fields }
	}

	pub fn gen_config() -> Result<()> {
		let dir = Self::get_app_data_dir().context("Failed to obtain config directory.")?;

		if !dir.exists() {
			fs::create_dir_all(&dir).context("Failed create config dirs")?;
		}

		let conf = toml::to_string_pretty(&Self::default()).context("Failed to parse configuration.")?;
		fs::write(dir.join(CONFIG_FILE), conf).context("Failed write config.")?;

		Ok(())
	}

	pub fn load() -> anyhow::Result<Self> {
		let Some(dir) = Self::get_app_data_dir() else {
			return Ok(Self::default());
		};

		let path = dir.join(CONFIG_FILE);
		if !path.exists() {
			Self::gen_config()?;
		}

		Self::build(path)
	}

	fn replace_tilde(&mut self) -> anyhow::Result<()> {
		let path_str = self.path.to_string_lossy();
		let canon_path = dunce::canonicalize(shellexpand::tilde(&path_str).as_ref())?;
		self.path = canon_path;

		Ok(())
	}

	fn get_app_data_dir() -> Option<PathBuf> {
		Some(dirs::config_dir()?.join(APP_NAME))
	}

	fn build(path: PathBuf) -> anyhow::Result<Self> {
		let mut build: Self = ConfigBuilder::builder()
			.add_source(File::from(path).format(FileFormat::Toml))
			.build()?
			.try_deserialize()?;

		build.replace_tilde()?;
		Ok(build)
	}
}

impl Default for Config {
	fn default() -> Self {
		Self {
			path: dirs::home_dir().unwrap_or_default(),
			fields: Fields::default(),
		}
	}
}

#[cfg(test)]
mod test_config {
	use super::Config;

	#[test]
	fn rep_tilde() {
		let home = dirs::home_dir().unwrap();
		let mut conf = Config {
			path: "~/Downloads".into(),
			..Default::default()
		};
		conf.replace_tilde().unwrap();
		assert_eq!(conf.path, home.join("Downloads"))
	}
}
