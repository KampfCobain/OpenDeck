use super::{ContextEvent, PayloadEvent};

use tauri::{Emitter, Manager};

use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct OpenUrlEvent {
	pub url: String,
}

pub async fn open_url(event: PayloadEvent<OpenUrlEvent>) -> Result<(), anyhow::Error> {
	log::debug!("Opening URL {}", event.payload.url);
	open::that_detached(event.payload.url)?;
	Ok(())
}

#[derive(Deserialize)]
pub struct LogMessageEvent {
	pub message: String,
}

pub async fn log_message(uuid: Option<&str>, mut event: PayloadEvent<LogMessageEvent>) -> Result<(), anyhow::Error> {
	if let Some(uuid) = uuid
		&& let Ok(manifest) = crate::plugins::manifest::read_manifest(&crate::shared::config_dir().join("plugins").join(uuid))
	{
		event.payload.message = format!("[{}] {}", manifest.name, event.payload.message);
	}
	log::info!("{}", event.payload.message.trim());
	Ok(())
}

pub async fn show_alert(event: ContextEvent) -> Result<(), anyhow::Error> {
	let app = crate::APP_HANDLE.get().unwrap();
	app.get_webview_window("main").unwrap().emit("show_alert", event.context)?;
	Ok(())
}

pub async fn show_ok(event: ContextEvent) -> Result<(), anyhow::Error> {
	let app = crate::APP_HANDLE.get().unwrap();
	app.get_webview_window("main").unwrap().emit("show_ok", event.context)?;
	Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SwitchProfileEvent {
	device: String,
	profile: String,
}

pub async fn switch_profile(event: SwitchProfileEvent) -> Result<(), anyhow::Error> {
	let app_handle = crate::APP_HANDLE.get().unwrap();
	app_handle.get_webview_window("main").unwrap().emit("switch_profile", event)?;
	Ok(())
}

#[derive(Deserialize)]
pub struct SwitchToProfilePayload {
	profile: Option<String>,
	page: Option<u32>,
}

/// The Elgato Stream Deck SDK's `switchToProfile` event, which plugins send to change the profile shown on a device.
#[derive(Deserialize)]
pub struct SwitchToProfileEvent {
	device: String,
	#[serde(default)]
	payload: Option<SwitchToProfilePayload>,
}

/// Maps an Elgato `switchToProfile` request onto an existing OpenDeck profile.
///
/// OpenDeck has no pages within a profile, so a request for page `n` (counted from 0) of profile `P`
/// switches to the OpenDeck profile `P/<n + 1>` (profile `n + 1` in folder `P`), falling back to `P` itself.
/// Nothing happens if no matching profile exists, so a plugin can never create empty profiles this way.
pub async fn switch_to_profile(uuid: &str, event: SwitchToProfileEvent) -> Result<(), anyhow::Error> {
	let Some(payload) = event.payload else { return Ok(()) };
	// Plugins may name a bundled profile by its path in the manifest (e.g. "profiles/My Profile"), so only the file name is used.
	let Some(profile) = payload
		.profile
		.map(|p| p.rsplit(['/', '\\']).next().unwrap_or_default().trim_end_matches(".streamDeckProfile").to_owned())
		.filter(|p| !p.is_empty())
	else {
		log::debug!("Plugin {} asked device {} to return to its previous profile, which OpenDeck does not support", uuid, event.device);
		return Ok(());
	};

	let mut candidates = vec![];
	if let Some(page) = payload.page {
		candidates.push(format!("{}/{}", profile, page + 1));
	}
	candidates.push(profile.clone());

	let existing = crate::store::profiles::get_device_profiles(&event.device)?;
	let Some(target) = candidates.into_iter().find(|c| existing.contains(c)) else {
		log::info!(
			"Plugin {} asked device {} to switch to profile \"{}\" page {:?}, but no matching OpenDeck profile exists (expected \"{}\")",
			uuid,
			event.device,
			profile,
			payload.page,
			payload.page.map(|p| format!("{}/{}", profile, p + 1)).unwrap_or(profile.clone())
		);
		return Ok(());
	};

	log::debug!("Plugin {} switched device {} to profile {}", uuid, event.device, target);
	switch_profile(SwitchProfileEvent {
		device: event.device,
		profile: target,
	})
	.await
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeviceBrightnessEvent {
	action: String,
	value: u8,
}

pub async fn device_brightness(event: DeviceBrightnessEvent) -> Result<(), anyhow::Error> {
	let app_handle = crate::APP_HANDLE.get().unwrap();
	app_handle.get_webview_window("main").unwrap().emit("device_brightness", event)?;
	Ok(())
}
