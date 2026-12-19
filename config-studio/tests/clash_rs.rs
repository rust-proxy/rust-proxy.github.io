use config_studio::{model::build_configs, schema::document_for};
use serde_json::{Value, json};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn merge(template: &Value, overrides: Value) -> Value {
	let mut value = template.clone();
	for (key, item) in overrides.as_object().expect("overrides object") {
		value[key] = item.clone();
	}
	value
}

fn proxies(all: bool) -> Vec<(&'static str, &'static str, Value)> {
	let mut list = vec![
		("dir", "direct", json!({})),
		("rej", "reject", json!({})),
		(
			"s5",
			"socks5",
			json!({"server":"b.example.com","port":"1080","username":"user","password":"socks-pass","tls":true,"sni":"example.com","skipCert":true}),
		),
		(
			"vm",
			"vmess",
			json!({"server":"d.example.com","port":"443","uuid":"00000000-0000-4000-8000-000000000001","alterId":"0","cipher":"auto","tls":true,"serverName":"example.com","network":"ws"}),
		),
		(
			"vl",
			"vless",
			json!({"server":"e.example.com","port":"443","uuid":"00000000-0000-4000-8000-000000000002","tls":true,"sni":"example.com","network":"grpc","flow":"xtls-rprx-vision"}),
		),
		(
			"tr",
			"trojan",
			json!({"server":"f.example.com","port":"443","password":"trojan-pass","sni":"example.com","skipCert":true}),
		),
		(
			"hy",
			"hysteria2",
			json!({"server":"h.example.com","port":"443","password":"hy-pass","sni":"example.com","obfs":"salamander","obfsPassword":"obfs-pass","ports":"10000-10010","up":"50","down":"100"}),
		),
		(
			"at",
			"anytls",
			json!({"server":"i.example.com","port":"443","password":"anytls-pass","sni":"example.com","idleCheck":"30","idleTimeout":"300","minIdle":"2","clientFingerprint":"chrome"}),
		),
		(
			"sq",
			"shadowquic",
			json!({"server":"l.example.com","port":"443","username":"user","password":"sq-pass","serverName":"example.com","sqCongestion":"bbr","sqZeroRtt":true}),
		),
	];
	if all {
		list.extend([
			("ss1", "ss", json!({"server":"a.example.com","port":"8388","cipher":"aes-256-gcm","password":"ss-pass","udp":true})),
			("tu", "tuic", json!({"server":"g.example.com","port":"443","uuid":"00000000-0000-4000-8000-000000000003","password":"tuic-pass","sni":"example.com","congestion":"bbr","udpRelayMode":"native"})),
			("wg", "wireguard", json!({"server":"j.example.com","port":"51820","wgPrivateKey":"wg-private","wgPublicKey":"wg-public","wgPresharedKey":"wg-psk","wgIp":"10.0.0.2/32","wgIpv6":"fd86::2/128","wgMtu":"1420","wgRemoteDns":true})),
			("sh", "ssh", json!({"server":"k.example.com","port":"22","username":"user","password":"ssh-pass"})),
			("ts", "tailscale", json!({"tsAuthKey":"tskey","tsHostname":"clash-proxy","tsEphemeral":true})),
			("nv", "naive", json!({"server":"n.example.com","port":"443","username":"user","password":"naive-pass","sni":"example.com","naiveQuic":true,"concurrency":"4","caCert":"./ca.pem","cronetLibPath":"./libcronet.so","requestTimeout":"5000"})),
			("tor", "tor", json!({})),
		]);
	}
	list
}

fn generate(all: bool) -> Result<String> {
	let doc = document_for("clash-rs")?;
	assert_eq!(doc.target_version, "0.13.0");
	let base = doc.defaults();
	let proxy_template = base["proxies"][0].clone();
	let group_template = base["groups"][0].clone();
	let mut state = base.clone();

	state["proxies"] = proxies(all)
		.into_iter()
		.map(|(name, kind, overrides)| merge(&proxy_template, merge(&json!({"name": name, "type": kind}), overrides)))
		.collect::<Vec<Value>>()
		.into();

	state["groups"] = [
		("Proxy", "select", json!({})),
		("Auto", "url-test", json!({"tolerance":"50"})),
		("Backup", "fallback", json!({})),
		("Balance", "load-balance", json!({"strategy":"round-robin"})),
		("Chain", "relay", json!({})),
		("Smart", "smart", json!({"maxRetries":"3"})),
	]
	.into_iter()
	.map(|(name, kind, overrides)| {
		merge(
			&group_template,
			merge(&json!({"name": name, "type": kind, "interval": "300"}), overrides),
		)
	})
	.collect::<Vec<Value>>()
	.into();

	state["groupMembers"] = json!([
		{ "group": "Proxy", "proxy": "ss1" },
		{ "group": "Proxy", "proxy": "DIRECT" },
		{ "group": "Auto", "proxy": "ss1" },
		{ "group": "Auto", "proxy": "vm" },
		{ "group": "Backup", "proxy": "tr" },
		{ "group": "Balance", "proxy": "ss1" },
		{ "group": "Chain", "proxy": "ss1" },
		{ "group": "Chain", "proxy": "tr" },
		{ "group": "Smart", "proxy": "ss1" }
	]);

	state["dnsEnable"] = true.into();
	state["dnsListen"] = "127.0.0.1:53".into();
	state["enhancedMode"] = "fake-ip".into();
	state["fakeIpFilter"] = json!([{ "pattern": "*.lan" }]);
	state["nameserver"] = json!([{ "server": "tls://1.1.1.1:853" }]);
	state["fallback"] = json!([{ "server": "https://8.8.4.4/dns-query" }]);
	state["fallbackIpcidr"] = json!([{ "cidr": "240.0.0.0/4" }]);
	state["fallbackDomain"] = json!([{ "domain": "+.google.com" }]);
	state["proxyServerNameserver"] = json!([{ "server": "8.8.8.8" }]);
	state["nameserverPolicy"] = json!([{ "domain": "+.corp.example", "server": "10.0.0.1" }]);
	state["ednsIpv4"] = "1.2.3.0/24".into();

	state["tunEnable"] = true.into();
	state["tunDeviceId"] = "dev://tun0".into();
	if all {
		state["allowLan"] = true.into();
		state["tunStack"] = "system".into();
		state["tunAutoRoute"] = true.into();
		state["tunStrictRoute"] = true.into();
		state["orderedFallback"] = true.into();
		state["fallbackRules"] = json!([{"rule":"DOMAIN-SUFFIX,example.com,fallback"}, {"rule":"MATCH,nameserver"}]);
	}
	state["tunGatewayV6"] = "fd00:fac::1/64".into();
	state["tunMtu"] = "1500".into();
	state["tunSoMark"] = "0".into();
	state["tunRouteTable"] = "2468".into();

	state["authentication"] = json!([{ "credential": "user:pass" }]);
	state["secret"] = "api-secret".into();
	state["externalUi"] = "public".into();
	state["externalUiUrl"] = "https://example.com/dashboard.zip".into();
	state["interface"] = "en0".into();
	state["routingMark"] = "6666".into();
	state["redirPort"] = "7893".into();
	state["tproxyPort"] = "7894".into();
	state["tcpBufferSize"] = "65536".into();
	state["mmdb"] = "Country.mmdb".into();
	state["mmdbDownloadUrl"] = "https://example.com/Country.mmdb".into();
	state["asnMmdb"] = "Country-asn.mmdb".into();
	state["asnMmdbDownloadUrl"] = "https://example.com/Country-asn.mmdb".into();
	state["geosite"] = "geosite.dat".into();
	state["geositeDownloadUrl"] = "https://example.com/geosite.dat".into();

	state["ruleProviders"] = json!([
		{ "name": "remote-rules", "type": "http", "url": "https://example.com/rules.yaml", "path": "./ruleset/remote.yaml", "interval": "86400", "behavior": "classical", "format": "yaml" },
		{ "name": "local-rules", "type": "file", "url": "", "path": "./ruleset/local.yaml", "interval": "86400", "behavior": "domain", "format": "yaml" }
	]);
	state["proxyProviders"] = json!([
		{ "name": "remote-proxies", "type": "http", "url": "https://example.com/subscription", "path": "./providers/remote.yaml", "interval": "86400" },
		{ "name": "local-proxies", "type": "file", "url": "", "path": "./proxies.yaml", "interval": "3600" }
	]);

	let listener_template = json!({
		"name": "x", "type": "http", "listen": "127.0.0.1", "port": "7890",
		"udp": true, "target": "", "cipher": "2022-blake3-aes-256-gcm", "password": "", "fwMark": "", "overrideLan": false, "listenerLan": false
	});
	state["listeners"] = if all {
		vec![
			json!({"name":"http-in","type":"http","listen":"127.0.0.1","port":"7890","overrideLan":true}),
			json!({"name":"socks-in","type":"socks","listen":"127.0.0.1","port":"7891","udp":true}),
			json!({"name":"mixed-in","type":"mixed","listen":"127.0.0.1","port":"7892","udp":true}),
			json!({"name":"tunnel-in","type":"tunnel","listen":"127.0.0.1","port":"7900","target":"192.168.1.1:80"}),
			json!({"name":"tproxy-in","type":"tproxy","listen":"0.0.0.0","port":"7893","udp":true}),
			json!({"name":"redir-in","type":"redir","listen":"0.0.0.0","port":"7894"}),
			json!({"name":"ss-in","type":"shadowsocks","listen":"0.0.0.0","port":"8388","udp":true,"cipher":"2022-blake3-aes-256-gcm","password":"ss-in-pass"}),
			json!({"name":"anytls-in","type":"anytls","listen":"0.0.0.0","port":"8443","udp":true,"password":"anytls-in-pass"})
		]
	} else {
		vec![
			json!({"name":"http-in","type":"http","listen":"127.0.0.1","port":"7890"}),
			json!({"name":"socks-in","type":"socks","listen":"127.0.0.1","port":"7891","udp":true}),
			json!({"name":"mixed-in","type":"mixed","listen":"127.0.0.1","port":"7892","udp":true}),
			json!({"name":"tunnel-in","type":"tunnel","listen":"127.0.0.1","port":"7900","target":"192.168.1.1:80"}),
			json!({"name":"anytls-in","type":"anytls","listen":"0.0.0.0","port":"8443","udp":true,"password":"anytls-in-pass"})
		]
	}
	.into_iter()
	.map(|overrides| merge(&listener_template, overrides))
	.collect::<Vec<Value>>()
	.into();

	state["hosts"] = json!([{ "host": "*.example.internal", "address": "192.168.1.100" }]);
	state["rules"] = json!([
		{ "rule": "DOMAIN-SUFFIX,example.com,Proxy" },
		{ "rule": "GEOIP,CN,DIRECT,no-resolve" },
		{ "rule": "MATCH,Proxy" }
	]);

	let configs = build_configs(doc, &state)?;
	let config = configs.get("config").ok_or("config")?;
	let yaml = doc
		.preview_lines("config", config, "yaml")?
		.iter()
		.map(|line| line.text.clone())
		.collect::<Vec<_>>()
		.join("\n");
	Ok(yaml)
}

fn write_fixture(name: &str, yaml: &str) -> Result {
	if std::env::var_os("CLASH_RS_FIXTURE").is_none() {
		return Ok(());
	}
	std::fs::create_dir_all("../.cache")?;
	std::fs::write(format!("../.cache/{name}"), yaml)?;
	Ok(())
}

#[test]
fn clash_rs_full_config_has_expected_structure() -> Result {
	let yaml = generate(true)?;
	write_fixture("clash-rs-full.yaml", &yaml)?;
	for key in [
		"proxy-groups:",
		"proxies:",
		"proxy-providers:",
		"rule-providers:",
		"listeners:",
		"tun:",
		"hosts:",
	] {
		assert!(yaml.contains(key), "missing {key}");
	}
	for proxy_type in [
		"direct",
		"reject",
		"ss",
		"socks5",
		"vmess",
		"vless",
		"trojan",
		"tuic",
		"hysteria2",
		"anytls",
		"wireguard",
		"ssh",
		"shadowquic",
		"tailscale",
		"tor",
		"naive",
	] {
		assert!(yaml.contains(&format!("type: \"{proxy_type}\"")), "missing {proxy_type}");
	}
	assert!(yaml.contains("congestion-controller: \"bbr\""));
	assert!(yaml.contains("preshared-key: \"wg-psk\""));
	assert!(yaml.contains("private-key: \"wg-private\""));
	assert!(yaml.contains("allow-lan: true"));
	assert!(yaml.contains("allow-lan: false"));
	assert_eq!(yaml.matches("allow-lan:").count(), 2);
	assert!(yaml.contains("strict-route: true"));
	assert!(yaml.contains("MATCH,nameserver"));
	assert!(!yaml.contains("geoip-code:"));
	assert!(yaml.contains("idle-session-timeout: 300"));
	assert!(yaml.contains("min-idle-session: 2"));
	assert!(yaml.contains("quic: true"));
	assert!(yaml.contains("concurrency: 4"));
	assert!(yaml.contains("ca-cert: \"./ca.pem\""));
	assert!(yaml.contains("cronet-lib-path: \"./libcronet.so\""));
	assert!(yaml.contains("request-timeout: 5000"));
	assert!(!yaml.contains(": \"\""), "empty scalar leaked into the projection");
	Ok(())
}

#[test]
fn clash_rs_supported_config_has_expected_structure() -> Result {
	let yaml = generate(false)?;
	write_fixture("clash-rs-supported.yaml", &yaml)?;
	assert!(yaml.contains("geoip-code:"));
	assert!(!yaml.contains("strict-route:"));
	assert!(!yaml.contains("MATCH,nameserver"));
	assert!(!yaml.contains("type: \"ss\""));
	assert!(yaml.contains("type: \"shadowquic\""));
	Ok(())
}
