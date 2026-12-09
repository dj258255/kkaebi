//! 제어 소켓 서버. 줄 단위 JSON 요청을 받아 창 스레드에 넘기고 응답을 돌려준다(bt_core::proto)
//!
//! 유닉스는 사용자 전용 폴더(0700)의 유닉스 소켓, 윈도우는 이 사용자만 쓸 수 있는 이름 붙은 파이프(ADR-119).
//! 줄 읽기·요청 처리·`watch`는 두 쪽이 같은 코드를 쓴다

use std::io::{BufRead, BufReader, Read, Write};
#[cfg(all(unix, test))]
use std::os::unix::fs::MetadataExt;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use bt_core::proto::{Call, MAX_LINE, Request, Response};
#[cfg(unix)]
use bt_core::proto::{socket_dir, socket_path};
use winit::event_loop::EventLoopProxy;

use crate::app::UserEvent;
use crate::events::{HEARTBEAT, Hub};

/// 창 스레드가 답할 때까지 기다리는 상한
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
/// `watch` 연결에 한 줄을 쓰는 기한. 이 안에 못 받아 가는 느린 손님은 끊는다(#925)
const WATCH_WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// 쓰기에 기한을 거는 연결. 읽지 않는 손님이 이 스레드를 붙잡지 못하게 한다.
/// 윈도우 파이프에는 쓰기 기한이 없어 아무 일도 하지 않는다(ADR-119의 한계)
pub trait WriteDeadline {
    fn set_write_deadline(&self, d: Duration);
}

impl<T: WriteDeadline + ?Sized> WriteDeadline for &T {
    fn set_write_deadline(&self, d: Duration) {
        (**self).set_write_deadline(d)
    }
}

#[cfg(windows)]
impl WriteDeadline
    for interprocess::os::windows::named_pipe::DuplexPipeStream<interprocess::os::windows::named_pipe::pipe_mode::Bytes>
{
    fn set_write_deadline(&self, _: Duration) {}
}

#[cfg(unix)]
impl WriteDeadline for UnixStream {
    fn set_write_deadline(&self, d: Duration) {
        let _ = self.set_write_timeout(Some(d));
    }
}

/// 서버 손잡이. 떨어뜨리면 소켓 파일(윈도우는 파이프 이름을 적은 파일)을 지운다
pub struct ControlServer {
    pub path: PathBuf,
}

impl Drop for ControlServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(unix)]
pub fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// 윈도우에는 사용자 번호가 없다. 경로와 검사는 사용자 폴더(`%LOCALAPPDATA%`)와 파이프 보안 서술자가 맡는다
#[cfg(windows)]
pub fn uid() -> u32 {
    0
}

/// 소켓 폴더를 만든다. 이미 있으면 링크가 아니고, 내 것이고, 다른 사람의 권한이 없을 때만 쓴다.
/// 남이 먼저 만든 폴더(예: /tmp)에 소켓을 두면 그 사람이 소켓을 바꿔치기할 수 있다
#[cfg(unix)]
pub fn prepare_dir(dir: &Path, uid: u32) -> std::io::Result<()> {
    match std::fs::symlink_metadata(dir) {
        Ok(_) => bt_core::proto::check_private_dir(dir, uid),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::DirBuilder::new().mode(0o700).create(dir),
        Err(e) => Err(e),
    }
}

/// 윈도우: 폴더는 사용자 프로필 아래(`%LOCALAPPDATA%\\Kkaebi`)라 상속된 접근 권한이 그 사용자(와 관리자·SYSTEM)뿐이다.
/// 이미 있으면 링크(재분석 지점)가 아닌 폴더일 때만 쓴다
#[cfg(windows)]
pub fn prepare_dir(dir: &Path, uid: u32) -> std::io::Result<()> {
    match std::fs::symlink_metadata(dir) {
        Ok(_) => bt_core::proto::check_private_dir(dir, uid),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir_all(dir),
        Err(e) => Err(e),
    }
}

/// 소켓을 열고 받기 스레드를 띄운다
#[cfg(unix)]
pub fn start(proxy: EventLoopProxy<UserEvent>, hub: Hub) -> std::io::Result<ControlServer> {
    let dir = socket_dir(uid());
    prepare_dir(&dir, uid())?;
    let path = socket_path(&dir, std::process::id());
    // 같은 pid의 지난 소켓(앱이 죽은 뒤 pid가 다시 쓰인 경우)만 지운다
    if let Ok(meta) = std::fs::symlink_metadata(&path) {
        if meta.file_type().is_socket() {
            std::fs::remove_file(&path)?;
        }
    }
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    std::thread::Builder::new().name("bt-control".into()).spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let proxy = proxy.clone();
            let hub = hub.clone();
            let _ = std::thread::Builder::new()
                .name("bt-control-conn".into())
                .spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
                    serve(&stream, &stream, proxy, hub)
                });
        }
    })?;
    Ok(ControlServer { path })
}

/// 윈도우: 이 사용자만 붙을 수 있는 파이프를 연다. 접근 권한은 `PIPE_SDDL`(소유자만), 원격 클라이언트는 거부
/// (PIPE_REJECT_REMOTE_CLIENTS), 처음 만드는 인스턴스에는 FIRST_PIPE_INSTANCE가 붙어 같은 이름을 먼저 차지한 파이프가 있으면 실패한다
#[cfg(windows)]
fn create_listener(
    name: &str,
) -> std::io::Result<
    interprocess::os::windows::named_pipe::PipeListener<
        interprocess::os::windows::named_pipe::pipe_mode::Bytes,
        interprocess::os::windows::named_pipe::pipe_mode::Bytes,
    >,
> {
    use interprocess::os::windows::named_pipe::{PipeListenerOptions, pipe_mode};
    use interprocess::os::windows::security_descriptor::SecurityDescriptor;
    use widestring::U16CString;

    let sddl = U16CString::from_str(bt_core::proto::PIPE_SDDL).map_err(std::io::Error::other)?;
    let mut options = PipeListenerOptions::new().path(name.to_string()).accept_remote(false);
    options.security_descriptor = Some(SecurityDescriptor::deserialize(&sddl)?);
    options.create_duplex::<pipe_mode::Bytes>()
}

/// 이름 붙은 파이프를 열고 받기 스레드를 띄운다(ADR-119). 파이프 이름은 `kkaebi-<pid>-<무작위 128비트>`이고, 이름을 적은
/// 파일(`<pid>.sock`)을 사용자 폴더에 둔다
#[cfg(windows)]
pub fn start(proxy: EventLoopProxy<UserEvent>, hub: Hub) -> std::io::Result<ControlServer> {
    use bt_core::proto::{pipe_name, socket_dir, socket_path};

    let dir = socket_dir(uid());
    prepare_dir(&dir, uid())?;
    let path = socket_path(&dir, std::process::id());
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|e| std::io::Error::other(e.to_string()))?;
    let name = pipe_name(std::process::id(), &nonce);
    let listener = create_listener(&name)?;
    // 파일은 파이프를 만든 뒤에 쓴다: 파일이 보이면 붙을 수 있다
    std::fs::write(&path, name.as_bytes())?;
    std::thread::Builder::new().name("bt-control".into()).spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let proxy = proxy.clone();
            let hub = hub.clone();
            let _ = std::thread::Builder::new()
                .name("bt-control-conn".into())
                .spawn(move || serve(&stream, &stream, proxy, hub));
        }
    })?;
    Ok(ControlServer { path })
}

/// 연결 하나를 맡는다. 읽기와 쓰기는 번갈아 하므로 같은 연결의 공유 참조 둘(`&stream, &stream`)을 받는다.
/// `for<'a> &'a S: Read` 꼴로 묶으면 macOS에서 objc2 `Retained`의 일반 구현 때문에 타입 검사가 넘친다(E0275)
fn serve<R: Read, W: Write + WriteDeadline>(reader: R, mut writer: W, proxy: EventLoopProxy<UserEvent>, hub: Hub) {
    let mut reader = BufReader::new(reader);
    loop {
        let mut line = Vec::new();
        // 상한은 읽기 전에 건다: 한 바이트 더 읽혔으면 넘은 것이다
        match (&mut reader).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if line.len() > MAX_LINE {
            let _ = reply(&mut writer, &Response::err(0, "요청이 너무 깁니다"));
            return;
        }
        let response = match serde_json::from_slice::<Request>(&line) {
            // 구독은 앱 스레드를 거치지 않는다: 이 연결 스레드가 큐를 읽어 쓴다(#925)
            Ok(Request { id, call: Call::Watch }) => {
                watch(&mut writer, id, &hub, HEARTBEAT);
                return;
            }
            Ok(req) => dispatch(req, &proxy),
            Err(e) => Response::err(0, format!("요청을 읽지 못했습니다: {e}")),
        };
        if reply(&mut writer, &response).is_err() {
            return;
        }
    }
}

/// `watch` 연결: 구독을 열고 첫 답을 쓴 뒤, 끊길 때까지 이벤트를 한 줄씩 쓴다. 구독자가 너무 많으면 오류 답 하나로 끝낸다.
/// 쓰기에 기한을 걸어(`WATCH_WRITE_TIMEOUT`) 읽지 않는 손님이 이 스레드를 붙잡지 못하게 한다
fn watch<W: Write + WriteDeadline>(writer: &mut W, id: u64, hub: &Hub, heartbeat: Duration) {
    writer.set_write_deadline(WATCH_WRITE_TIMEOUT);
    let sub = match hub.subscribe() {
        Ok(s) => s,
        Err(why) => {
            let _ = reply(writer, &Response::err(id, why));
            return;
        }
    };
    if reply(writer, &Response::ok(id, serde_json::json!({ "watching": true }))).is_err() {
        return;
    }
    sub.pump(writer, heartbeat);
}

fn dispatch(req: Request, proxy: &EventLoopProxy<UserEvent>) -> Response {
    let id = req.id;
    let wait = req.call.reply_timeout();
    let (tx, rx): (SyncSender<Response>, _) = sync_channel(1);
    if proxy.send_event(UserEvent::Control(req, tx)).is_err() {
        return Response::err(id, "터미널이 끝나는 중입니다");
    }
    rx.recv_timeout(wait.max(REPLY_TIMEOUT))
        .unwrap_or_else(|_| Response::err(id, "터미널이 답하지 않습니다"))
}

fn reply(w: &mut impl Write, r: &Response) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(r).unwrap_or_default();
    line.push(b'\n');
    w.write_all(&line)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bt-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        let _ = std::fs::remove_file(&p);
        p
    }

    fn pair() -> (UnixStream, UnixStream) {
        UnixStream::pair().unwrap()
    }

    fn read_line(r: &mut BufReader<UnixStream>) -> String {
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        l
    }

    /// #925: watch는 첫 답 뒤에 이벤트를 한 줄 JSON씩 흘린다(소켓 쌍만 쓰고 PTY는 열지 않는다)
    #[test]
    fn watch_answers_then_streams_event_lines() {
        let hub = Hub::default();
        let (mut srv, cli) = pair();
        cli.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let h = hub.clone();
        let t = std::thread::spawn(move || watch(&mut srv, 7, &h, Duration::from_secs(60)));
        let mut r = BufReader::new(cli);
        let first: Response = serde_json::from_str(&read_line(&mut r)).unwrap();
        assert!(first.ok && first.id == 7);
        hub.publish(bt_core::proto::Event::TabOpened { tab: 9 });
        assert_eq!(read_line(&mut r), "{\"event\":\"tab_opened\",\"tab\":9}\n");
        // 손님이 끊으면 다음 쓰기에서 알아채고 스레드가 끝난다
        drop(r);
        hub.publish(bt_core::proto::Event::TabOpened { tab: 10 });
        hub.publish(bt_core::proto::Event::TabOpened { tab: 11 });
        t.join().unwrap();
        assert_eq!(hub.subscribers(), 0);
    }

    #[test]
    fn watch_refuses_when_too_many_subscribers() {
        let hub = Hub::default();
        let _held: Vec<_> = (0..crate::events::MAX_SUBSCRIBERS)
            .map(|_| hub.subscribe().unwrap())
            .collect();
        let (mut srv, cli) = pair();
        watch(&mut srv, 3, &hub, Duration::from_secs(60));
        let mut r = BufReader::new(cli);
        let resp: Response = serde_json::from_str(&read_line(&mut r)).unwrap();
        assert!(!resp.ok && resp.error.unwrap().contains("너무 많"));
    }

    /// 읽지 않는 손님을 끊으려면 쓰기에 기한이 걸려 있어야 한다(버퍼가 찬 소켓의 write가 영원히 기다리지 않게).
    /// 구독자 수가 찬 경우처럼 곧바로 끝나는 길에서도 기한을 먼저 걸어 둔다
    #[test]
    fn watch_sets_a_write_deadline_before_anything_else() {
        let hub = Hub::default();
        let _held: Vec<_> = (0..crate::events::MAX_SUBSCRIBERS)
            .map(|_| hub.subscribe().unwrap())
            .collect();
        let (mut srv, _cli) = pair();
        assert_eq!(srv.write_timeout().unwrap(), None);
        watch(&mut srv, 1, &hub, Duration::from_secs(60));
        assert_eq!(srv.write_timeout().unwrap(), Some(WATCH_WRITE_TIMEOUT));
    }

    #[test]
    fn creates_private_dir_and_rejects_open_or_linked_ones() {
        let me = uid();
        let d = tmp("dir");
        prepare_dir(&d, me).unwrap();
        assert_eq!(std::fs::metadata(&d).unwrap().mode() & 0o777, 0o700);
        // 다시 불러도 된다
        prepare_dir(&d, me).unwrap();

        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(prepare_dir(&d, me).is_err(), "다른 사람에게 열린 폴더는 쓰지 않는다");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).unwrap();

        assert!(prepare_dir(&d, me + 1).is_err(), "주인이 다르면 쓰지 않는다");

        let link = tmp("link");
        std::os::unix::fs::symlink(&d, &link).unwrap();
        assert!(prepare_dir(&link, me).is_err(), "링크는 따라가지 않는다");
        std::fs::remove_file(&link).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
}

/// 윈도우 제어 파이프 시험(ADR-119). 이 Mac에서는 돌지 않는다: CI의 windows 작업이 돈다
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use interprocess::os::windows::named_pipe::{DuplexPipeStream, pipe_mode};

    type Stream = DuplexPipeStream<pipe_mode::Bytes>;

    fn unique_name(tag: &str) -> String {
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).unwrap();
        bt_core::proto::pipe_name(std::process::id(), &nonce).replace("kkaebi-", &format!("kkaebi-test-{tag}-"))
    }

    /// (서버 쪽, 손님 쪽). 보호된 접근 권한(소유자만)으로 연 파이프에 같은 사용자의 손님이 붙는지가 시험의 핵심이다
    fn pair(tag: &str) -> (Stream, Stream) {
        let name = unique_name(tag);
        let listener = create_listener(&name).unwrap();
        let n = name.clone();
        let client = std::thread::spawn(move || Stream::connect_by_path(n).unwrap());
        let server = listener.accept().unwrap();
        (server, client.join().unwrap())
    }

    fn read_line(r: &mut BufReader<&Stream>) -> String {
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        l
    }

    #[test]
    fn same_user_client_connects_and_server_pid_is_this_process() {
        let (server, client) = pair("pid");
        assert_eq!(client.server_process_id().unwrap(), std::process::id());
        assert_eq!(server.client_process_id().unwrap(), std::process::id());
    }

    #[test]
    fn lines_flow_both_ways_on_the_same_handle() {
        let (server, client) = pair("lines");
        (&client).write_all(b"{\"id\":1,\"method\":\"ping\"}\n").unwrap();
        let mut r = BufReader::new(&server);
        assert_eq!(read_line(&mut r), "{\"id\":1,\"method\":\"ping\"}\n");
        reply(&mut &server, &Response::ok(1, serde_json::json!({}))).unwrap();
        let mut c = BufReader::new(&client);
        let resp: Response = serde_json::from_str(&read_line(&mut c)).unwrap();
        assert!(resp.ok && resp.id == 1);
    }

    #[test]
    fn watch_answers_then_streams_event_lines_over_a_pipe() {
        let hub = Hub::default();
        let (server, client) = pair("watch");
        let h = hub.clone();
        let t = std::thread::spawn(move || watch(&mut &server, 7, &h, Duration::from_secs(60)));
        let mut r = BufReader::new(&client);
        let first: Response = serde_json::from_str(&read_line(&mut r)).unwrap();
        assert!(first.ok && first.id == 7);
        hub.publish(bt_core::proto::Event::TabOpened { tab: 9 });
        assert_eq!(read_line(&mut r), "{\"event\":\"tab_opened\",\"tab\":9}\n");
        drop(r);
        drop(client);
        hub.publish(bt_core::proto::Event::TabOpened { tab: 10 });
        hub.publish(bt_core::proto::Event::TabOpened { tab: 11 });
        t.join().unwrap();
        assert_eq!(hub.subscribers(), 0);
    }

    /// 같은 이름을 두 번 열 수 없다(FIRST_PIPE_INSTANCE): 남이 먼저 차지한 이름 위에 서버를 세우지 않는다
    #[test]
    fn second_server_on_the_same_name_is_refused() {
        let name = unique_name("first");
        let _first = create_listener(&name).unwrap();
        assert!(create_listener(&name).is_err());
    }
}
