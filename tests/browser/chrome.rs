//! Chrome with one window, used as a person uses it: its mouse and keyboard, not a script's `click()`, which Chrome
//! tells apart where it matters here. It is driven over the `DevTools` protocol.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

/// How long anything is given to happen.
const PATIENCE: Duration = Duration::from_secs(10);

/// How long Chrome has to start: the first few on a CI runner read it from a cold disk.
const START: Duration = Duration::from_secs(60);

/// Chrome's processes and their profile, for as long as the test has them.
struct Running {
    keeper: Child,
    /// The group that the processes are in.
    group: u32,
    profile: PathBuf,
}

/// Starts what it is given in its own group, and kills all of that once its input ends: as the test lets go of it, or
/// ends in any way, whether by a panic, a signal or Ctrl-C. Killing Chrome alone leaves the processes it has started,
/// which go on for minutes. Its crash handler alone is in no such group, and goes by itself once Chrome has.
const KEEPER: &str = "\"$@\" & read _; kill -KILL 0";

pub struct Chrome {
    running: Running,
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    session: Option<String>,
    asked: u64,
    /// What scripts threw.
    thrown: Vec<String>,
}

/// `CHROME`, or where one is usually installed.
fn program() -> PathBuf {
    let usual = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
    ];
    let named = std::env::var_os("CHROME").map(PathBuf::from);
    named
        .or_else(|| usual.map(PathBuf::from).into_iter().find(|p| p.exists()))
        .expect("Chrome is installed, or CHROME says where it is")
}

async fn socket_of(profile: &Path) -> String {
    let since = Instant::now();
    loop {
        if let Ok(said) = std::fs::read_to_string(profile.join("DevToolsActivePort"))
            && let Some((port, path)) = said.split_once('\n')
            && !path.is_empty()
        {
            return format!("ws://127.0.0.1:{port}{path}");
        }
        assert!(since.elapsed() < START, "Chrome did not start");
        sleep(Duration::from_millis(20)).await;
    }
}

impl Chrome {
    pub async fn open(url: &str) -> Self {
        static STARTED: AtomicU32 = AtomicU32::new(0);
        let nth = STARTED.fetch_add(1, Ordering::Relaxed);
        let profile = std::env::temp_dir().join(format!("askamastar-{}-{nth}", std::process::id()));
        let keeper = Command::new("/bin/sh")
            .args(["-c", KEEPER, "sh"])
            .arg(program())
            .args([
                "--headless=new",
                "--remote-debugging-port=0",
                "--no-first-run",
                "--disable-extensions",
                "--disable-background-networking",
                "--window-size=1000,800",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let running = Running {
            group: keeper.id().unwrap(),
            keeper,
            profile,
        };
        let (socket, _) = connect_async(socket_of(&running.profile).await)
            .await
            .unwrap();
        let mut chrome = Self {
            running,
            socket,
            session: None,
            asked: 0,
            thrown: Vec::new(),
        };
        let target = json!({"url": "about:blank"});
        let target = chrome.ask("Target.createTarget", target).await;
        let attach = json!({"targetId": target["targetId"], "flatten": true});
        let session = chrome.ask("Target.attachToTarget", attach).await;
        chrome.session = session["sessionId"].as_str().map(str::to_owned);
        chrome.ask("Runtime.enable", json!({})).await;
        chrome.ask("Page.enable", json!({})).await;
        chrome.load(url).await;
        chrome
    }

    /// Loads `url` in place of what is open, which is marked since it may be at `url` too, and waits until all of it is
    /// there. Before its stylesheet is, what is on it is somewhere else, and a press lands beside it.
    pub async fn load(&mut self, url: &str) {
        self.read("window.is_left = true").await;
        self.ask("Page.navigate", json!({"url": url})).await;
        self.until("!window.is_left && document.readyState == 'complete' && !!document.body.visit")
            .await;
    }

    /// What the protocol answers.
    pub async fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let mut said = json!({"id": self.asked, "method": method, "params": params});
        if let Some(session) = &self.session {
            said["sessionId"] = json!(session);
        }
        let said = Message::text(said.to_string());
        self.socket.send(said).await.unwrap();
        loop {
            let heard = self.socket.next().await.expect("Chrome is open").unwrap();
            let Ok(heard) = serde_json::from_str::<Value>(heard.to_text().unwrap_or_default())
            else {
                continue;
            };
            if heard["method"] == "Runtime.exceptionThrown" {
                self.thrown.push(heard["params"].to_string());
            }
            if heard["id"] == self.asked {
                return heard["result"].clone();
            }
        }
    }

    /// What `expression` is on the page, or null where it has no value or the page is on its way to another.
    pub async fn read(&mut self, expression: &str) -> Value {
        let params = json!({"expression": expression, "returnByValue": true});
        self.ask("Runtime.evaluate", params).await["result"]["value"].clone()
    }

    /// Waits for `expression` to be true.
    pub async fn until(&mut self, expression: &str) {
        let since = Instant::now();
        while self.read(expression).await != json!(true) {
            if since.elapsed() > PATIENCE {
                let page = self.read("location.href + '\\n' + document.body.outerHTML.slice(0, 200) + '\\n' + document.body.innerText.slice(0, 900)").await;
                let page = page.as_str().unwrap_or_default();
                panic!("never came to be: {expression}\n{page}\n{:?}", self.thrown);
            }
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// Checks that `expression` comes to be true, and is still for longer than anything on its way takes to arrive.
    pub async fn settles(&mut self, expression: &str) {
        self.until(expression).await;
        for _ in 0..20 {
            sleep(Duration::from_millis(50)).await;
            let holds = self.read(expression).await;
            assert_eq!(holds, json!(true), "no longer: {expression}");
        }
    }

    /// Presses the middle of what `selector` finds.
    pub async fn press(&mut self, selector: &str) {
        let place = format!(
            "(at => [at.x + at.width / 2, at.y + at.height / 2])((el => (el.scrollIntoViewIfNeeded(), \
             el.getBoundingClientRect()))(document.querySelector({})))",
            json!(selector)
        );
        let at = self.read(&place).await;
        assert!(at.is_array(), "there is no {selector}");
        for (kind, button) in [
            ("mouseMoved", "none"),
            ("mousePressed", "left"),
            ("mouseReleased", "left"),
        ] {
            let event =
                json!({"type": kind, "x": at[0], "y": at[1], "button": button, "clickCount": 1});
            self.ask("Input.dispatchMouseEvent", event).await;
        }
    }

    /// Types `text` where `selector` is, a letter at a time.
    pub async fn write(&mut self, selector: &str, text: &str) {
        self.press(selector).await;
        for letter in text.chars() {
            self.ask("Input.insertText", json!({"text": letter.to_string()}))
                .await;
        }
    }

    /// Presses Enter, wherever the focus is.
    pub async fn enter(&mut self) {
        self.key("Enter", "\r", 13).await;
    }

    /// Presses the space bar, wherever the focus is.
    pub async fn space(&mut self) {
        self.key(" ", " ", 32).await;
    }

    async fn key(&mut self, key: &str, text: &str, code: u32) {
        for kind in ["keyDown", "keyUp"] {
            let event =
                json!({"type": kind, "key": key, "text": text, "windowsVirtualKeyCode": code});
            self.ask("Input.dispatchKeyEvent", event).await;
        }
    }

    /// Goes `by` entries through the history, without waiting for the page to be shown.
    pub async fn go(&mut self, by: i64) {
        let history = self.ask("Page.getNavigationHistory", json!({})).await;
        let to = history["currentIndex"].as_i64().unwrap() + by;
        let to = usize::try_from(to).unwrap();
        let entry = &history["entries"][to]["id"];
        self.ask("Page.navigateToHistoryEntry", json!({"entryId": entry}))
            .await;
        // The index is where Chrome is going, which a page that is busy has yet to do. Until then, going to where the page
        // still is does nothing.
        loop {
            let history = self.ask("Page.getNavigationHistory", json!({})).await;
            let at = self.read("location.href").await;
            if history["currentIndex"] == to && history["entries"][to]["url"] == at {
                break;
            }
            sleep(Duration::from_millis(5)).await;
        }
    }

    /// Checks that no script failed, and closes it.
    pub async fn close(mut self) {
        self.read("1").await;
        assert!(self.thrown.is_empty(), "{:#?}", self.thrown);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        drop(self.keeper.stdin.take());
        let since = Instant::now();
        // One that is still there may write in the profile as it is removed.
        while (matches!(self.keeper.try_wait(), Ok(None)) || self.is_there())
            && since.elapsed() < PATIENCE
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

impl Running {
    /// Whether any process is left in the group.
    fn is_there(&self) -> bool {
        let mut ask = std::process::Command::new("/bin/kill");
        ask.args(["-s", "0", "--", &format!("-{}", self.group)]);
        ask.stderr(Stdio::null())
            .status()
            .is_ok_and(|said| said.success())
    }
}

/// Neither a process nor the profile, also where the test that had it panicked.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn nothing_is_left_of_it() {
    const PAGE: &str = "data:text/html,<body><script>document.body.visit = true</script>";
    let (send, profile) = tokio::sync::oneshot::channel();
    let test = tokio::spawn(async move {
        let chrome = Chrome::open(PAGE).await;
        send.send(chrome.running.profile.clone()).unwrap();
        panic!("as a test that fails does");
    });
    let profile = profile.await.unwrap();
    assert!(test.await.unwrap_err().is_panic());
    assert!(!profile.exists());
    let mut all = std::process::Command::new("ps");
    let all = all.args(["-axww", "-o", "command="]);
    let all = String::from_utf8(all.output().unwrap().stdout).unwrap();
    let named = profile.display().to_string();
    let left: Vec<_> = all.lines().filter(|line| line.contains(&named)).collect();
    assert!(left.is_empty(), "{left:#?}");
}
