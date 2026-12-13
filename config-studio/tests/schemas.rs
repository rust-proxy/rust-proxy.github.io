use config_studio::{
	dsl::Document,
	model::build_configs,
	schema::{State, document_for, schemas},
};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

#[test]
fn embedded_application_schemas_are_independent() -> Result {
	let infos = schemas()?;
	assert_eq!(
		infos.iter().map(|info| info.name).collect::<Vec<_>>(),
		["tuic-server", "tuic-client", "clash-rs"]
	);
	assert!(
		infos[0]
			.labels
			.iter()
			.any(|(locale, label)| *locale == "zh-CN" && *label == "TUIC 服务端")
	);
	assert!(
		infos[0]
			.labels
			.iter()
			.any(|(locale, label)| *locale == "en" && *label == "TUIC server")
	);

	let server = document_for("tuic-server")?;
	assert!(server.ui.mode_field.is_none());
	assert_eq!(
		server.exports.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(),
		["server"]
	);
	assert!(server.fields.iter().any(|field| field.key == "listen"));
	assert!(!server.fields.iter().any(|field| field.key == "host"));

	let client = document_for("tuic-client")?;
	assert!(client.ui.mode_field.is_none());
	assert_eq!(
		client.exports.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(),
		["client"]
	);
	assert!(client.fields.iter().any(|field| field.key == "host"));
	assert!(!client.fields.iter().any(|field| field.key == "listen"));
	assert!(document_for("missing").is_err());
	Ok(())
}

#[test]
fn split_schemas_preserve_standalone_tuic_outputs() -> Result {
	let legacy = Document::parse(include_str!("fixtures/config.xml"))?;
	for (schema, mode, required, value, output) in [
		("tuic-server", "server", "hostname", "tuic.example.com", "server"),
		("tuic-client", "client", "host", "tuic.example.com", "client"),
	] {
		let current = document_for(schema)?;
		let mut current_state = current.defaults();
		current_state[required] = value.into();
		current_state["users"][0]["uuid"] = "00000000-0000-4000-8000-000000000001".into();
		current_state["users"][0]["password"] = "test-password".into();

		let mut legacy_state = legacy.defaults();
		legacy_state["mode"] = mode.into();
		legacy_state[required] = value.into();
		legacy_state["users"][0]["uuid"] = current_state["users"][0]["uuid"].clone();
		legacy_state["users"][0]["password"] = current_state["users"][0]["password"].clone();

		let mut expected = build_configs(&legacy, &legacy_state)?[output].clone();
		if mode == "server" {
			expected["security"] = expected
				.as_object_mut()
				.ok_or("legacy output")?
				.remove("experimental")
				.ok_or("legacy restrictions")?;
		} else {
			expected["experimental"] = serde_json::json!({
				"disable_heartbeat": false, "max_idle_time": "30s", "idle_padding": false
			});
		}
		expected["security"]["prefer-post-quantum"] = true.into();
		assert_eq!(build_configs(current, &current_state)?[output], expected);

		current_state["preferPostQuantum"] = false.into();
		expected["security"]["prefer-post-quantum"] = false.into();
		assert_eq!(build_configs(current, &current_state)?[output], expected);
	}
	Ok(())
}

#[test]
fn invalid_defaults_still_render_a_placeholder_preview() -> Result {
	for schema in ["tuic-server", "tuic-client"] {
		let document = document_for(schema)?;
		let state = State::new(document);
		assert!(!document.validate(&state.data).is_empty(), "{schema}");
		assert!(build_configs(document, &state.data).is_err(), "{schema}");
		let preview = document.project_preview(&state.data).ok_or("preview")?;
		for export in &document.exports {
			let Some(config) = preview.get(export.name.as_str()) else {
				continue;
			};
			let json = document
				.preview_lines(&export.name, config, "json")?
				.iter()
				.map(|line| line.text.clone())
				.collect::<Vec<_>>()
				.join("\n");
			assert!(
				json.contains("<placeholder>"),
				"{schema} {}: invalid defaults should surface placeholders",
				export.name
			);
		}
	}
	Ok(())
}

#[test]
fn generated_tuic_configs_are_annotated_across_formats() -> Result {
	for (schema, required, value, marker) in [
		("tuic-server", "hostname", "tuic.example.com", "凭据"),
		("tuic-client", "host", "tuic.example.com", "密码"),
	] {
		let document = document_for(schema)?;
		let mut state = State::new(document);
		state.data[required] = value.into();
		state.data["users"][0]["uuid"] = "00000000-0000-4000-8000-000000000001".into();
		state.data["users"][0]["password"] = "test-password".into();
		let configs = build_configs(document, &state.data)?;
		for export in &document.exports {
			let Some(config) = configs.get(export.name.as_str()) else {
				continue;
			};
			let yaml = document.preview_lines(&export.name, config, "yaml")?;
			assert!(
				yaml.iter().filter(|line| !line.description.is_empty()).count() > 5,
				"{schema} {}: generated config is not annotated",
				export.name
			);
			assert!(
				yaml.iter().any(|line| line.description.contains(marker)),
				"{schema} {}: documented descriptions are missing",
				export.name
			);
			let toml_text = document
				.preview_lines(&export.name, config, "toml")?
				.iter()
				.map(|line| line.text.clone())
				.collect::<Vec<_>>()
				.join("\n");
			assert_eq!(serde_json::to_value(toml::from_str::<toml::Value>(&toml_text)?)?, *config);
			let json_text = document
				.preview_lines(&export.name, config, "json")?
				.iter()
				.map(|line| line.text.clone())
				.collect::<Vec<_>>()
				.join("\n");
			assert_eq!(serde_json::from_str::<serde_json::Value>(&json_text)?, *config);
		}
	}
	Ok(())
}

#[test]
fn tuic_experimental_options_follow_handshake_and_backend() -> Result {
	for side in ["client", "server"] {
		let doc = document_for(&format!("tuic-{side}"))?;
		let mut state = doc.defaults();
		state[if side == "client" { "host" } else { "hostname" }] = "tuic.example.com".into();
		state["users"][0]["uuid"] = "00000000-0000-4000-8000-000000000001".into();
		state["users"][0]["password"] = "test-password".into();
		state["zeroRtt"] = true.into();
		let enabled = &build_configs(doc, &state)?[side]["experimental"];
		assert_eq!(enabled["handshake_buffer"], true);
		assert_eq!(enabled["fast_handshake_recovery"], true);
		assert_eq!(enabled["early_auth"], false);
		assert!(enabled.get("handshake_copy").is_none());
		state["earlyAuth"] = true.into();
		if side == "server" {
			state["handshakeCopy"] = true.into();
			state["handshakeCopyDelay"] = "0".into();
			state["quinnMaxIdleTime"] = "0".into();
			let cfg = &build_configs(doc, &state)?[side];
			assert_eq!(cfg["experimental"]["handshake_copy_delay"], "0ms");
			assert_eq!(cfg["backend"]["quinn"]["max_idle_time"], "0s");
			state["backendMode"] = "quiche".into();
			assert!(build_configs(doc, &state)?[side].get("experimental").is_none());
		} else {
			state["disableHeartbeat"] = true.into();
			state["idlePadding"] = true.into();
			state["idlePaddingThreshold"] = "0".into();
			assert!(build_configs(doc, &state).is_err());
			state["idlePaddingThreshold"] = "12".into();
			let cfg = &build_configs(doc, &state)?[side];
			assert!(cfg.get("heartbeat").is_none());
			assert_eq!(cfg["experimental"]["idle_padding_threshold"], "12s");
			state["idlePadding"] = false.into();
			state["zeroRtt"] = false.into();
			let hidden = &build_configs(doc, &state)?[side]["experimental"];
			for key in [
				"early_auth",
				"fast_handshake_recovery",
				"handshake_buffer",
				"idle_padding_threshold",
			] {
				assert!(hidden.get(key).is_none(), "{key}");
			}
		}
	}
	Ok(())
}
