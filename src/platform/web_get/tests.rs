//! Fetches from a server of the test's own, on this PC only.

// -- Std Imports --
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;

// -- Crate Imports --
use super::{MOST_SMALL_BYTES, WebGetError, file, file_error, parsed, small, web_get_file, web_get_small};
use crate::config::scratch::ScratchDirectory;

/// A fetch nobody stops.
fn go() -> bool {
    false
}

type Reply = Box<dyn FnOnce(&mut TcpStream) + Send>;

/// Answer one request with each reply in turn; the server's address, and the
/// requests heard once every reply went out.
fn serve(replies: Vec<Reply>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("bound"));
    let server = std::thread::spawn(move || {
        let mut heard = Vec::new();
        for reply in replies {
            let (mut stream, _) = listener.accept().expect("a request");
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).expect("read") == 1 {
                request.push(byte[0]);
            }
            heard.push(String::from_utf8(request).expect("text"));
            reply(&mut stream);
        }
        heard
    });
    (address, server)
}

fn send(head: &str, body: &[u8]) -> Reply {
    let bytes = [format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n").as_bytes(), body].concat();
    // The client hangs up on an answer it refuses, so a failed write is no fault.
    Box::new(move |stream| drop(stream.write_all(&bytes)))
}

fn sized(body: &[u8]) -> Reply {
    send(&format!("200 OK\r\nContent-Length: {}", body.len()), body)
}

fn get(address: &str) -> Result<Vec<u8>, WebGetError> {
    small(&parsed(&format!("{address}/update.txt"), true)?, &go)
}

fn get_file(address: &str, path: &Path, size: u64, received: &AtomicU64) -> Result<(), WebGetError> {
    file(&parsed(&format!("{address}/setup.exe"), true)?, path, size, received, &go)
}

#[test]
fn a_small_answer_is_read_and_the_request_names_hexway_alone() {
    let (address, server) = serve(vec![sized(b"hello")]);
    assert_eq!(get(&address), Ok(b"hello".to_vec()));
    let request = server.join().unwrap().remove(0);
    let mut lines: Vec<&str> = request.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(lines.remove(0), "GET /update.txt HTTP/1.1");
    lines.sort_unstable();
    let host = address.replacen("http://", "Host: ", 1);
    assert_eq!(lines, ["Connection: Keep-Alive", &host, "User-Agent: Hexway"]);
}

#[test]
fn a_build_without_the_rehearsal_variable_fetches_nothing_over_plain_http() {
    if !super::REHEARSAL {
        assert_eq!(web_get_small("http://127.0.0.1:1/update.txt", &go), Err(WebGetError::BadAddress));
        let nowhere = Path::new("never made.exe");
        let refused = web_get_file("http://127.0.0.1:1/setup.exe", nowhere, 1, &AtomicU64::new(0), &go);
        assert_eq!(refused, Err(WebGetError::BadAddress));
    }
}

#[test]
fn an_answer_may_fill_the_limit_and_not_pass_it() {
    let full = vec![b'a'; MOST_SMALL_BYTES];
    let over = vec![b'a'; MOST_SMALL_BYTES + 1];
    let (address, _) = serve(vec![sized(&full), sized(&over), send("200 OK", &over)]);
    assert_eq!(get(&address), Ok(full));
    assert_eq!(get(&address), Err(WebGetError::TooLarge), "said by its length");
    assert_eq!(get(&address), Err(WebGetError::TooLarge), "no length said");
}

#[test]
fn any_status_but_200_is_an_error() {
    let (address, _) = serve(vec![
        send("404 Not Found\r\nContent-Length: 0", b""),
        send("204 No Content", b""),
        send("407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"x\"\r\nContent-Length: 0", b""),
    ]);
    assert_eq!(get(&address), Err(WebGetError::Status(404)));
    assert_eq!(get(&address), Err(WebGetError::Status(204)));
    assert_eq!(get(&address), Err(WebGetError::ProxyPassword));
}

#[test]
fn five_redirects_are_followed_without_a_cookie_and_a_sixth_is_not() {
    let redirect = || send("302 Found\r\nLocation: /next\r\nSet-Cookie: id=1; Path=/\r\nContent-Length: 0", b"");
    let mut replies: Vec<Reply> = (0..5).map(|_| redirect()).collect();
    replies.push(sized(b"here"));
    let (address, server) = serve(replies);
    assert_eq!(get(&address), Ok(b"here".to_vec()));
    let heard = server.join().unwrap();
    assert!(heard[5].starts_with("GET /next "));
    assert!(heard.iter().all(|request| !request.to_lowercase().contains("cookie")), "{heard:?}");

    let (address, _) = serve((0..6).map(|_| redirect()).collect());
    let refused = get(&address);
    assert!(matches!(refused, Err(WebGetError::Failed(_))), "{refused:?}");
}

#[test]
fn an_answer_cut_short_is_an_error_and_a_closed_port_is_no_network() {
    let (address, server) = serve(vec![send("200 OK\r\nContent-Length: 10", b"half")]);
    assert_eq!(get(&address), Err(WebGetError::Cut));
    server.join().unwrap();
    let refused = get(&address);
    assert!(matches!(refused, Err(WebGetError::NoNetwork(_))), "{refused:?}");
}

#[test]
fn a_file_lands_whole_and_a_wrong_size_leaves_nothing() {
    let scratch = ScratchDirectory::new("web_get_file");
    let path = scratch.path.join("setup.exe");
    let received = AtomicU64::new(7);
    let bytes: Vec<u8> = (0..300_000u32).map(|index| (index % 251) as u8).collect();
    let size = bytes.len() as u64;

    let (address, _) = serve(vec![sized(&bytes), sized(&bytes)]);
    assert_eq!(get_file(&address, &path, size, &received), Ok(()));
    assert_eq!(received.load(Ordering::Relaxed), size);
    assert!(std::fs::read(&path).unwrap() == bytes);
    let taken = get_file(&address, &path, size, &received);
    assert!(matches!(taken, Err(WebGetError::File(_))), "{taken:?}");
    assert!(std::fs::read(&path).unwrap() == bytes, "a file already there stays");

    for (reply, expected, error) in [
        (sized(&bytes), size - 1, WebGetError::TooLarge),
        (send("200 OK", &bytes), size - 1, WebGetError::TooLarge),
        (sized(&bytes), size + 1, WebGetError::Cut),
        (send("200 OK", &bytes), size + 1, WebGetError::Cut),
    ] {
        let other = scratch.path.join("other.exe");
        let (address, _) = serve(vec![reply]);
        assert_eq!(get_file(&address, &other, expected, &received), Err(error));
        assert!(!other.exists());
    }
}

#[test]
fn a_stop_in_the_middle_ends_the_fetch_and_removes_the_file() {
    let scratch = ScratchDirectory::new("web_get_stop");
    let path = scratch.path.join("setup.exe");
    let stop = Arc::new(AtomicBool::new(false));
    let set = Arc::clone(&stop);
    let (address, _) = serve(vec![Box::new(move |stream| {
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2000000\r\n\r\n").unwrap();
        stream.write_all(&[1; 1000]).unwrap();
        set.store(true, Ordering::Relaxed);
        let _ = stream.write_all(&[2; 1_999_000]);
    })]);
    let address = parsed(&format!("{address}/setup.exe"), true).unwrap();
    let received = AtomicU64::new(0);
    assert_eq!(file(&address, &path, 2_000_000, &received, &|| stop.load(Ordering::Relaxed)), Err(WebGetError::Stopped));
    assert!(!path.exists());
    assert_eq!(small(&address, &|| stop.load(Ordering::Relaxed)), Err(WebGetError::Stopped), "nothing is asked once stopped");
}

#[test]
fn a_full_disk_is_known_from_its_error_and_before_anything_is_asked() {
    for code in [112, 39] {
        assert_eq!(file_error(&std::io::Error::from_raw_os_error(code)), WebGetError::DiskFull);
    }
    assert_eq!(file_error(&std::io::Error::from_raw_os_error(5)), WebGetError::File(5));
    let scratch = ScratchDirectory::new("web_get_full");
    let path = scratch.path.join("setup.exe");
    let too_much = 1 << 43;
    assert_eq!(get_file("http://127.0.0.1:1", &path, too_much, &AtomicU64::new(0)), Err(WebGetError::DiskFull));
    assert!(!path.exists());
}
