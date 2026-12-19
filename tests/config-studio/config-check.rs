//! Real parser checks and a loopback-only SOCKS5 -> QUIC -> TCP echo smoke
//! test. Built in .cache by check-rust.rs; the TUIC checkout is read-only.
use std::{
	net::{IpAddr, Ipv4Addr, SocketAddr},
	path::{Path, PathBuf},
	time::Duration,
};

use eyre::{Result, ensure};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn server_config(path: PathBuf) -> Result<tuic_server::config::Config> {
	let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
	tuic_server::config::parse_config(
		tuic_server::config::Cli {
			config: Some(path),
			dir: None,
			init: false,
		},
		tuic_server::config::EnvState::default(),
	)
	.await
	.map_err(|_| eyre::eyre!("Server parser rejected {name}; config contents suppressed"))
}
fn client_config(path: PathBuf) -> Result<tuic_client::Config> {
	let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
	tuic_client::Config::parse(
		tuic_client::config::Cli { config: Some(path) },
		tuic_client::config::EnvState::default(),
	)
	.map_err(|_| eyre::eyre!("Client parser rejected {name}; config contents suppressed"))
}

#[tokio::main]
async fn main() -> Result<()> {
	let dir = PathBuf::from(
		std::env::args()
			.nth(1)
			.ok_or_else(|| eyre::eyre!("fixture directory required"))?,
	);
	let mut count = 0;
	for item in std::fs::read_dir(&dir)? {
		let path = item?.path();
		let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
		let windows = if name.starts_with("current-") {
			Some((20u64 << 20, 8u32 << 20))
		} else if name.starts_with("quiche-") {
			Some((4u64 << 20, 65536u32))
		} else {
			None
		};
		if name.contains("-server.") {
			let cfg = server_config(path.clone()).await?;
			if let Some((send, receive)) = windows {
				ensure!((cfg.backend.quinn.send_window, cfg.backend.quinn.receive_window) == (send, receive));
				ensure!((cfg.backend.quiche.send_window, cfg.backend.quiche.receive_window) == (send, receive.into()));
				let controller = if name.starts_with("quiche-") {
					cfg.backend.quiche.congestion_control.controller
				} else {
					cfg.backend.quinn.congestion_control.controller
				};
				ensure!(controller.effective_name() == "bbr3-lfn");
				ensure!((cfg.backend.mode == tuic_server::config::BackendMode::Quiche) == name.starts_with("quiche-"));
			}
			if name.starts_with("current-") {
				ensure!(cfg.experimental.early_auth && cfg.experimental.handshake_copy == Some(true));
				ensure!(
					cfg.experimental.handshake_copy_delay.is_zero() && cfg.security.drop_loopback && cfg.security.drop_private
				);
			}
			count += 1;
		} else if name.contains("-client.") {
			let cfg = client_config(path.clone())?;
			if let Some((send, receive)) = windows {
				ensure!((cfg.relay.send_window, cfg.relay.receive_window) == (send, receive));
				ensure!((cfg.relay.quiche.send_window, cfg.relay.quiche.receive_window) == (send, receive.into()));
				let controller = if name.starts_with("quiche-") {
					cfg.relay.quiche.congestion_control.controller
				} else {
					cfg.relay.congestion_control
				};
				ensure!(controller.effective_name() == "bbr3-lfn");
				ensure!((cfg.relay.backend_mode == tuic_client::config::BackendMode::Quiche) == name.starts_with("quiche-"));
			}
			if name.starts_with("quiche-") {
				ensure!(cfg.relay.disable_heartbeat && !cfg.relay.early_auth && !cfg.relay.idle_padding);
				ensure!(cfg.relay.quiche.max_idle_time == Duration::from_secs(300));
			}
			if name.starts_with("current-") {
				ensure!(cfg.relay.early_auth && cfg.relay.disable_heartbeat && cfg.relay.idle_padding);
				ensure!(cfg.relay.max_idle_time.is_zero());
			}
			count += 1;
		}
	}
	ensure!(count == 84, "expected 84 parser fixtures");
	println!("Real TUIC parsers accepted {count} generated configurations");
	let modes = if cfg!(target_arch = "loongarch64") {
		&["current"][..]
	} else {
		&["current", "quiche"][..]
	};
	for &client in modes {
		for &server in modes {
			tokio::time::timeout(Duration::from_secs(30), smoke(&dir, client, server)).await??;
		}
	}
	Ok(())
}

async fn smoke(dir: &Path, client_mode: &str, server_mode: &str) -> Result<()> {
	let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
	let mut cfg = server_config(dir.join(format!("{server_mode}-server.toml"))).await?;
	cfg.server = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
	// Only the in-memory test configuration allows the loopback echo target.
	cfg.security.drop_loopback = false;
	cfg.security.drop_private = false;
	let server = tuic_server::run(cfg).await?;
	let mut cfg = client_config(dir.join(format!("{client_mode}-client.toml")))?;
	cfg.relay.server = ("localhost".to_owned(), server.local_addr.port());
	cfg.relay.ip = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
	cfg.local.server = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
	let client = tuic_client::run(cfg).await?;

	let echo = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
	let target = echo.local_addr()?;
	let echo_task = tokio::spawn(async move {
		let (mut conn, _) = echo.accept().await?;
		let mut data = [0u8; 16];
		conn.read_exact(&mut data).await?;
		conn.write_all(&data).await?;
		Ok::<_, std::io::Error>(())
	});
	let mut socks = tokio::net::TcpStream::connect(client.socks5_addr).await?;
	socks.write_all(&[5, 1, 0]).await?;
	let mut greeting = [0u8; 2];
	socks.read_exact(&mut greeting).await?;
	ensure!(greeting == [5, 0], "SOCKS5 greeting failed");
	let mut request = vec![5, 1, 0, 1, 127, 0, 0, 1];
	request.extend_from_slice(&target.port().to_be_bytes());
	socks.write_all(&request).await?;
	let mut header = [0u8; 4];
	socks.read_exact(&mut header).await?;
	ensure!(header[0] == 5 && header[1] == 0, "SOCKS5 connect failed");
	let size = match header[3] {
		1 => 6,
		4 => 18,
		_ => return Err(eyre::eyre!("unexpected SOCKS5 address")),
	};
	socks.read_exact(&mut vec![0u8; size]).await?;
	let message = *b"rust-proxy-smoke";
	socks.write_all(&message).await?;
	let mut response = [0u8; 16];
	socks.read_exact(&mut response).await?;
	ensure!(response == message, "echo payload mismatch");
	echo_task.await??;
	client.shutdown().await;
	server.shutdown().await;
	println!("Loopback SOCKS5 / TUIC / TCP echo passed ({client_mode} -> {server_mode})");
	Ok(())
}
