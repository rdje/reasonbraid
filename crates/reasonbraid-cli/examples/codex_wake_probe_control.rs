//! Connect the isolated stock-daemon probe to its App Server Unix socket.

#[cfg(unix)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use async_tungstenite::{tokio::client_async, tungstenite::Message};
    use futures_util::StreamExt;
    use serde_json::Value;
    use std::io::{self, Write};
    use tokio::net::UnixStream;

    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected the probe socket")?;
    let socket = UnixStream::connect(path).await?;
    let (mut socket, _) = client_async("ws://localhost", socket).await?;
    let mut output = io::stdout().lock();
    for line in io::stdin().lines() {
        let line = line?;
        let request: Value = serde_json::from_str(&line)?;
        socket.send(Message::text(line)).await?;
        let Some(id) = request.get("id") else {
            continue;
        };
        loop {
            let frame = socket.next().await.ok_or("probe socket closed")??;
            if let Message::Text(text) = frame {
                let reply: Value = serde_json::from_str(&text)?;
                if reply.get("id") == Some(id) {
                    writeln!(output, "{text}")?;
                    output.flush()?;
                    break;
                }
            }
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("The stock-daemon wake probe requires Unix sockets.");
    std::process::ExitCode::FAILURE
}
