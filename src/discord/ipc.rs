// Discord's local IPC protocol. A frame starts with two little-endian u32s:
// opcode and payload length. Only SET_ACTIVITY needs to be sent after READY.
use super::APPLICATION_ID;
use anyhow::{Result, bail, ensure};
use serde_json::{Value, json};
#[cfg(unix)]
use std::{
    env,
    os::unix::{fs::MetadataExt, net::UnixStream},
    path::PathBuf,
};
use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    time::Duration,
};
#[cfg(unix)]
type Stream = UnixStream;
#[cfg(windows)]
use super::pipe::Pipe as Stream;

pub(super) struct Client {
    socket: BufReader<Stream>,
    nonce: u64,
}

#[cfg(unix)]
fn sockets() -> impl Iterator<Item = PathBuf> {
    let mut dirs = Vec::new();
    for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        if let Some(dir) = env::var_os(var).map(PathBuf::from)
            && dir.is_absolute()
            && !dirs.contains(&dir)
        {
            dirs.push(dir);
        }
    }
    if let Some(runtime) = dirs::runtime_dir() {
        for sub in [
            "app/com.discordapp.Discord",
            "app/com.discordapp.DiscordCanary",
            "snap.discord",
        ] {
            dirs.push(runtime.join(sub));
        }
    }
    dirs.push("/tmp".into());
    dirs.into_iter()
        .flat_map(|d| (0..10).map(move |n| d.join(format!("discord-ipc-{n}"))))
}

impl Client {
    #[cfg(unix)]
    pub fn connect() -> Option<Self> {
        // Shared temp directories can contain another login's Discord socket.
        // SAFETY: geteuid has no arguments or preconditions.
        let uid = unsafe { libc::geteuid() };
        sockets()
            .filter(|path| path.metadata().is_ok_and(|meta| meta.uid() == uid))
            .filter_map(|path| UnixStream::connect(path).ok())
            .find_map(|s| Self::handshake(s).ok())
    }

    #[cfg(windows)]
    pub fn connect() -> Option<Self> {
        (0..10)
            .filter_map(|index| Stream::open(index).ok())
            .find_map(|s| Self::handshake(s).ok())
    }

    fn handshake(stream: Stream) -> Result<Self> {
        #[cfg(unix)]
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut client = Self {
            socket: BufReader::new(stream),
            nonce: 0,
        };
        client.send(
            0,
            &serde_json::to_vec(&json!({"v":1,"client_id":APPLICATION_ID}))?,
        )?;
        ensure!(client.read()?["evt"] == "READY", "Discord handshake failed");
        Ok(client)
    }
    fn send(&mut self, opcode: u32, data: &[u8]) -> Result<()> {
        let socket = self.socket.get_mut();
        socket.write_all(&opcode.to_le_bytes())?;
        socket.write_all(&(data.len() as u32).to_le_bytes())?;
        socket.write_all(data)?;
        Ok(())
    }
    fn read(&mut self) -> Result<Value> {
        let mut header = [0; 8];
        self.socket.read_exact(&mut header)?;
        let op = u32::from_le_bytes(header[..4].try_into().unwrap());
        let len = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        ensure!(len <= 1024 * 1024, "Oversized Discord frame");
        let mut data = vec![0; len];
        self.socket.read_exact(&mut data)?;
        match op {
            1 => Ok(serde_json::from_slice(&data)?),
            3 => {
                self.send(4, &data)?;
                Ok(Value::Null)
            }
            4 => Ok(Value::Null),
            _ => bail!("Discord closed the session"),
        }
    }
    // Drain replies and pings even if the same song plays for hours.
    pub fn poll(&mut self) -> Result<()> {
        self.socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(5)))?;
        match self.socket.fill_buf() {
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Ok(());
            }
            Err(e) => return Err(e.into()),
            Ok([]) => bail!("Discord disconnected"),
            Ok(_) => {}
        }
        self.socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_secs(1)))?;
        let frame = self.read()?;
        ensure!(frame["evt"] != "ERROR", "Discord rejected the activity");
        Ok(())
    }

    pub fn publish(&mut self, activity: Value) -> Result<()> {
        self.nonce += 1;
        let command = json!({
            "cmd":"SET_ACTIVITY",
            "nonce":self.nonce.to_string(),
            "args":{"pid":std::process::id(),"activity":activity}
        });
        self.send(1, &serde_json::to_vec(&command)?)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn handshake_publish_ping_and_clear() {
        let (local, remote) = UnixStream::pair().unwrap();
        remote
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let server = thread::spawn(move || {
            let mut peer = Client {
                socket: BufReader::new(remote),
                nonce: 0,
            };
            let mut header = [0; 8];
            peer.socket.read_exact(&mut header).unwrap();
            assert_eq!(header[..4], [0; 4]);
            let len = u32::from_le_bytes(header[4..].try_into().unwrap());
            let mut data = vec![0; len as usize];
            peer.socket.read_exact(&mut data).unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&data).unwrap(),
                json!({"v":1,"client_id":"1584360934338728018"})
            );
            peer.send(1, br#"{"evt":"READY"}"#).unwrap();
            let command = peer.read().unwrap();
            assert_eq!(command["cmd"], "SET_ACTIVITY");
            assert_eq!(command["args"]["pid"], std::process::id());
            assert_eq!(command["args"]["activity"]["type"], 2);
            peer.send(3, b"ping").unwrap();
            let mut pong = [0; 12];
            peer.socket.read_exact(&mut pong).unwrap();
            assert_eq!(&pong, b"\x04\0\0\0\x04\0\0\0ping");
            let clear = peer.read().unwrap();
            assert_ne!(command["nonce"], clear["nonce"]);
            assert_eq!(
                clear["args"],
                json!({"pid":std::process::id(),"activity":null})
            );
        });
        let mut rpc = Client::handshake(local).unwrap();
        rpc.publish(json!({"type":2})).unwrap();
        rpc.read().unwrap();
        rpc.publish(Value::Null).unwrap();
        server.join().unwrap();
    }
}
