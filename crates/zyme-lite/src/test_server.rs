//! A throwaway HTTP server on 127.0.0.1 for the fetch's tests: one
//! connection at a time, each closed after its answer, every request's path
//! and the headers the tests look at kept.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// What a request asked, as far as the tests care.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The path, without its query.
    pub(crate) path: String,
    pub(crate) authorization: Option<String>,
    pub(crate) range: Option<String>,
}

/// An answer.
pub(crate) struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// Sends only this much of the body, the length claimed whole: a
    /// download cut off.
    cut: Option<usize>,
}

impl Reply {
    pub(crate) fn status(status: u16) -> Reply {
        Reply { status, headers: Vec::new(), body: Vec::new(), cut: None }
    }

    /// `body` whole, or from where the request's `Range: bytes=N-` asks (206).
    pub(crate) fn bytes(body: Vec<u8>, request: &Seen) -> Reply {
        let from = request
            .range
            .as_deref()
            .and_then(|range| range.strip_prefix("bytes="))
            .and_then(|range| range.strip_suffix('-'))
            .and_then(|from| from.parse::<usize>().ok());
        match from {
            Some(from) if from < body.len() => {
                let range = format!("bytes {from}-{}/{}", body.len() - 1, body.len());
                Reply {
                    status: 206,
                    headers: vec![("Content-Range".into(), range)],
                    body: body[from..].to_vec(),
                    cut: None,
                }
            }
            Some(_) => Reply::status(416),
            None => Reply { status: 200, headers: Vec::new(), body, cut: None },
        }
    }

    pub(crate) fn json(text: &str) -> Reply {
        Reply {
            status: 200,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: text.as_bytes().to_vec(),
            cut: None,
        }
    }

    pub(crate) fn redirect(location: &str) -> Reply {
        Reply { status: 302, headers: vec![("Location".into(), location.into())], body: Vec::new(), cut: None }
    }

    /// This answer, cut off after `bytes` of its body.
    pub(crate) fn cut_at(self, bytes: usize) -> Reply {
        Reply { cut: Some(bytes), ..self }
    }
}

type Handler = dyn Fn(&Seen) -> Reply + Send + Sync;

pub(crate) struct Server {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Server {
    /// Serves `handler` on a port of its own until the test process ends.
    pub(crate) fn start(handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("its address").port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        let handler: Arc<Handler> = Arc::new(handler);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream, handler.as_ref(), &kept);
            }
        });
        Server { port, seen }
    }

    pub(crate) fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub(crate) fn requests(&self) -> Vec<Seen> {
        self.seen.lock().map(|seen| seen.to_vec()).unwrap_or_default()
    }
}

fn serve(stream: TcpStream, handler: &Handler, seen: &Mutex<Vec<Seen>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let target = line.split_whitespace().nth(1).unwrap_or("/");
    let path = target.split('?').next().unwrap_or(target).to_owned();
    let (mut authorization, mut range) = (None, None);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            let value = Some(value.trim().to_owned());
            match name.trim().to_ascii_lowercase().as_str() {
                "authorization" => authorization = value,
                "range" => range = value,
                _ => {}
            }
        }
    }
    let request = Seen { path, authorization, range };
    let reply = handler(&request);
    if let Ok(mut seen) = seen.lock() {
        seen.push(request);
    }
    let mut out = stream;
    write!(out, "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n", reply.status, reply.body.len())?;
    for (name, value) in &reply.headers {
        write!(out, "{name}: {value}\r\n")?;
    }
    out.write_all(b"\r\n")?;
    let sent = reply.cut.map_or(reply.body.len(), |cut| cut.min(reply.body.len()));
    out.write_all(&reply.body[..sent])?;
    out.flush()
}
