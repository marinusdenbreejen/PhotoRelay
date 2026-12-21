#[cfg(unix)]
mod linux {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use photorelay::*;
    use rustls::{server::WebPkiClientVerifier, ServerConfig, ServerConnection, StreamOwned};
    use sha2::{Digest, Sha256};
    use std::{
        collections::HashMap,
        fs,
        io::{self, BufRead, Read},
        net::{TcpListener, TcpStream},
        os::unix::net::{UnixListener, UnixStream},
        sync::{
            atomic::{AtomicUsize, Ordering},
            mpsc, Arc, Mutex,
        },
        thread,
        time::Duration,
    };
    const SOCKET: &str = "/run/photorelay/send.sock";
    type Job = (Arc<Vec<u8>>, mpsc::Sender<bool>);
    type Clients = Arc<Mutex<HashMap<String, (usize, mpsc::SyncSender<Job>)>>>;
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    const WAIT: Duration = Duration::from_secs(30);

    fn desktop(mut tcp: TcpStream, config: Arc<ServerConfig>, clients: Clients) -> Result<()> {
        tcp.set_read_timeout(Some(Duration::from_secs(8)))?;
        tcp.set_write_timeout(Some(WAIT))?;
        let mut conn = ServerConnection::new(config)?;
        while conn.is_handshaking() {
            conn.complete_io(&mut tcp)?;
        }
        let id = format!(
            "{:x}",
            Sha256::digest(&conn.peer_certificates().ok_or("no cert")?[0])
        );
        let allowed = format!("allowed/{id}");
        if !std::path::Path::new(&allowed).exists() {
            return Err("unknown".into());
        }
        let mut stream = StreamOwned::new(conn, tcp);
        let (tx, rx) = mpsc::sync_channel::<Job>(1);
        let num = NEXT.fetch_add(1, Ordering::Relaxed);
        clients.lock().unwrap().insert(id.clone(), (num, tx));
        while std::path::Path::new(&allowed).exists() {
            let job = match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(j) => Some(j),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            };
            let payload = job.as_ref().map_or(&[][..], |j| j.0.as_slice());
            let mut ack = [0u8];
            if send(&mut stream, payload)
                .and_then(|_| stream.read_exact(&mut ack))
                .is_err()
            {
                break;
            }
            if let Some((_, answer)) = job {
                let _ = answer.send(ack[0] == 1);
            }
        }
        let mut map = clients.lock().unwrap();
        if map.get(&id).map(|p| p.0) == Some(num) {
            map.remove(&id);
        }
        Ok(())
    }
    fn upload(mut socket: UnixStream, clients: &Clients) -> Result<()> {
        socket.set_read_timeout(Some(WAIT))?;
        socket.set_write_timeout(Some(WAIT))?;
        let data = Arc::new(receive(&mut socket)?);
        extension(&data)?;
        let (ack, answers) = mpsc::channel();
        let count = {
            let map = clients.lock().unwrap();
            for (_, out) in map.values() {
                let _ = out.try_send((data.clone(), ack.clone()));
            }
            map.len()
        };
        drop(ack);
        let mut n = 0;
        while let Ok(ok) = answers.recv_timeout(WAIT) {
            if ok {
                n += 1;
            }
        }
        let msg = if count == 0 {
            "Geen computer online".to_string()
        } else {
            format!("Opgeslagen op {n} van {count} computer(s)")
        };
        send(&mut socket, msg.as_bytes())?;
        Ok(())
    }
    fn submit() -> Result<()> {
        let mut line = Vec::new();
        let mut input = io::stdin().lock();
        let mut total = 0;
        loop {
            line.clear();
            if input
                .by_ref()
                .take((MAX * 4 / 3 + 3) as u64)
                .read_until(b'\n', &mut line)?
                == 0
            {
                break;
            }
            while matches!(line.last(), Some(b'\n' | b'\r')) {
                line.pop();
            }
            if line.is_empty() {
                continue;
            }
            total += 1;
            if total > 50 {
                return Err("maximaal 50".into());
            }
            let data = STANDARD.decode(&line)?;
            extension(&data)?;
            let mut s = UnixStream::connect(SOCKET)?;
            s.set_read_timeout(Some(Duration::from_secs(65)))?;
            send(&mut s, &data)?;
            println!("{}", String::from_utf8(receive(&mut s)?)?);
        }
        if total == 0 {
            return Err("geen invoer".into());
        }
        Ok(())
    }
    pub fn run() -> Result<()> {
        if std::env::args().nth(1).as_deref() == Some("update") {
            if update()? {
                println!("updated")
            }
            return Ok(());
        }
        if std::env::args().nth(1).as_deref() == Some("send") {
            return submit();
        }
        let verifier = WebPkiClientVerifier::builder(Arc::new(roots()?)).build()?;
        let config = Arc::new(
            ServerConfig::builder()
                .with_client_cert_verifier(verifier)
                .with_single_cert(vec![cert("device.der")?], key()?)?,
        );
        let clients = Clients::default();
        let _ = fs::remove_file(SOCKET);
        let local = UnixListener::bind(SOCKET)?;
        let c = clients.clone();
        thread::spawn(move || {
            for s in local.incoming().flatten() {
                let _ = upload(s, &c);
            }
        });
        let active = Arc::new(AtomicUsize::new(0));
        for tcp in TcpListener::bind("0.0.0.0:49222")?.incoming().flatten() {
            if active.load(Ordering::Relaxed) >= 12 {
                continue;
            }
            let (cfg, c, a) = (config.clone(), clients.clone(), active.clone());
            a.fetch_add(1, Ordering::Relaxed);
            thread::spawn(move || {
                let _ = desktop(tcp, cfg, c);
                a.fetch_sub(1, Ordering::Relaxed);
            });
        }
        Ok(())
    }
}
#[cfg(unix)]
fn main() {
    if let Err(e) = linux::run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
#[cfg(not(unix))]
fn main() {}
