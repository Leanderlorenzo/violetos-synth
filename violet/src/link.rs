use ring::digest::{digest, SHA256};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpStream},
    sync::{
        mpsc::{self, Receiver, Sender, SyncSender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
type Packet = (u8, Vec<u8>);
type Tls = StreamOwned<ClientConnection, TcpStream>;
const LIMIT: usize = 2 * 1024 * 1024;
pub struct Link {
    pub tx: Sender<Packet>,
    pub rx: Receiver<Packet>,
}
impl Link {
    pub fn connect(ip: Ipv4Addr, identity: String) -> Self {
        let (tx, input) = mpsc::channel();
        let (out, rx) = mpsc::sync_channel(6);
        thread::spawn(move || {
            if let Err(e) = run(ip, &identity, &out, input) {
                let msg = match e.kind() {
                    io::ErrorKind::PermissionDenied => "Network access needed",
                    io::ErrorKind::ConnectionRefused => "Start Violet Apps on the Mac",
                    io::ErrorKind::TimedOut => "Check Wi-Fi and the Mac address",
                    _ => "Could not reach the Mac",
                };
                #[cfg(test)]
                eprintln!("link: {e}");
                let _ = out.send((b'E', msg.as_bytes().to_vec()));
            }
        });
        Self { tx, rx }
    }
    pub fn send(&self, k: u8, bytes: Vec<u8>) {
        let _ = self.tx.send((k, bytes));
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        self.send(b'Q', vec![]);
    }
}
fn push(t: &mut Tls, k: u8, p: &[u8]) -> io::Result<()> {
    let mut head = [k; 5];
    head[1..].copy_from_slice(&(p.len() as u32).to_be_bytes());
    t.conn.writer().write_all(&head)?;
    // Keep each pending TLS record small even for camera frames.
    t.write_all(p)?;
    t.flush()
}
fn run(
    ip: Ipv4Addr,
    key: &str,
    out: &SyncSender<Packet>,
    input: Receiver<Packet>,
) -> io::Result<()> {
    if !ip.is_private() && !ip.is_loopback() {
        return Err(io::Error::other("Use a local address"));
    }
    if !super::allow("net") {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut sock = TcpStream::connect_timeout(&(ip, 7849).into(), Duration::from_secs(6))?;
    let _ = sock.set_nodelay(true);
    sock.set_read_timeout(Some(Duration::from_secs(8)))?;
    sock.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut l = [0; 2];
    sock.read_exact(&mut l)?;
    let len = u16::from_be_bytes(l) as usize;
    if !(200..=4096).contains(&len) {
        return Err(io::Error::other("Bad certificate"));
    }
    let mut cert = vec![0; len];
    sock.read_exact(&mut cert)?;
    let pin = digest(&SHA256, &cert)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let token = match key.split_once(' ') {
        Some((saved, t)) if saved == pin => t,
        _ => "",
    };
    let mut roots = RootCertStore::empty();
    roots.add(cert.into()).map_err(io::Error::other)?;
    let config =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(io::Error::other)?
            .with_root_certificates(roots)
            .with_no_client_auth();
    let conn = ClientConnection::new(Arc::new(config), "violet.local".try_into().unwrap())
        .map_err(io::Error::other)?;
    let mut stream = StreamOwned::new(conn, sock);
    push(
        &mut stream,
        b'H',
        format!("{} {token}", env!("CARGO_PKG_NAME")).as_bytes(),
    )?;
    let material = stream
        .conn
        .export_keying_material([0u8; 4], b"EXPORTER-VioletApps", None)
        .map_err(io::Error::other)?;
    let code = format!("{:06}", u32::from_be_bytes(material) % 1_000_000);
    stream
        .sock
        .set_read_timeout(Some(Duration::from_millis(7)))?;
    let mut buf = vec![0u8; 32768];
    let mut pending = Vec::with_capacity(96000);
    let mut last = Instant::now();
    let mut ping = Instant::now();
    let mut paired = !token.is_empty();
    let mut approved = false;
    let mut announced = false;
    let mut awaiting = false;
    let mut pending_key = None;
    loop {
        while let Ok((kind, data)) = input.try_recv() {
            if kind == b'Y' && announced {
                approved = true;
                if let Some(new) = pending_key.take() {
                    paired = true;
                    if out.send((b'K', new)).is_err() {
                        return Ok(());
                    }
                }
                continue;
            }
            if kind == b'Q' {
                let _ = push(&mut stream, b'Q', &[]);
                return Ok(());
            }
            if paired {
                push(&mut stream, kind, &data)?
            }
        }
        if last.elapsed() > Duration::from_secs(if awaiting { 90 } else { 22 }) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if ping.elapsed() > Duration::from_secs(3) {
            push(&mut stream, b'I', &[])?;
            ping = Instant::now()
        }
        match stream.read(&mut buf) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                pending.extend_from_slice(&buf[..n]);
                last = Instant::now()
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::Interrupted
                        | io::ErrorKind::TimedOut
                ) =>
            {
                continue
            }
            Err(e) => return Err(e),
        }
        let mut at = 0;
        while pending.len() - at >= 5 {
            let k = pending[at];
            let n = u32::from_be_bytes(pending[at + 1..at + 5].try_into().unwrap()) as usize;
            if n > LIMIT {
                return Err(io::Error::other("Frame too large"));
            }
            if pending.len() - at < n + 5 {
                break;
            }
            let body = &pending[at + 5..at + 5 + n];
            at += 5 + n;
            let deliver = match k {
                b'P' if !announced => {
                    paired = false;
                    awaiting = true;
                    announced = true;
                    approved = false;
                    code.clone().into_bytes()
                }
                b'K' if announced && n == 64 && body.iter().all(|c| c.is_ascii_hexdigit()) => {
                    let record = format!("{} {}", pin, String::from_utf8_lossy(body)).into_bytes();
                    if !approved {
                        pending_key = Some(record);
                        continue;
                    }
                    paired = true;
                    record
                }
                b'E' => {
                    let _ = out.send((b'E', body[..n.min(64)].to_vec()));
                    return Ok(());
                }
                b'F' if !paired => {
                    push(&mut stream, b'A', &[])?;
                    continue;
                }
                b'X' | b'F' | b'S' | b'R' | b'L' | b'C' | b'D' | b'B' | b'b' | b'c' if paired => {
                    awaiting = false;
                    body.to_vec()
                }
                _ => continue,
            };
            if out.send((k, deliver)).is_err() {
                return Ok(());
            }
        }
        pending.drain(..at);
    }
}
