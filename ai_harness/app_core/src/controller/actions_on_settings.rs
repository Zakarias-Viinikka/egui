//! API key and system prompt: reads, locations, and saving.

use super::core::{Controller, Status};
use crate::settings;

impl Controller {
    pub fn has_api_key(&self) -> bool {
        self.api_key.is_some()
    }

    pub fn api_key_location(&self) -> String {
        settings::api_key_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(unknown)".to_string())
    }

    pub fn system_prompt(&self) -> &str {
        &self.system_prompt
    }

    pub fn system_prompt_location(&self) -> String {
        settings::system_prompt_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(unknown)".to_string())
    }

    pub fn save_system_prompt(&mut self, text: &str) -> Result<(), String> {
        settings::save_system_prompt(text)?;
        self.system_prompt = text.to_string();
        Ok(())
    }

    pub fn save_api_key(&mut self, key: &str) -> Result<(), String> {
        settings::save_api_key(key)?;
        self.api_key = Some(key.trim().to_string());
        if matches!(self.status, Status::Failed(_)) {
            self.status = Status::Idle;
        }
        Ok(())
    }
}
