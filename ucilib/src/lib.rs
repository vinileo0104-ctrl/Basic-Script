// ucilib: conversa com uma engine UCI a partir do Basic Script (ABI v2).
use std::ffi::{c_char, c_void};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::{slice, sync::Mutex};

const NUMBER: u32 = 1;
const STRING: u32 = 3;
const ERROR: u32 = 4;

#[repr(C)] #[derive(Clone, Copy)] pub struct Str { data: *const u8, length: usize }
#[repr(C)] #[derive(Clone, Copy)] pub union Data { number: f64, string: Str }
#[repr(C)] #[derive(Clone, Copy)] pub struct Value { kind: u32, reserved: u32, data: Data }

type Native = unsafe extern "C" fn(*const Value, usize, *mut c_void) -> Value;
#[repr(C)]
pub struct Api {
    abi_version: u32, struct_size: u32, context: *mut c_void,
    register: Option<unsafe extern "C" fn(*mut c_void, *const c_char, Native, *mut c_void) -> i32>,
}

struct Engine { child: Child, input: ChildStdin, output: BufReader<ChildStdout> }

impl Engine {
    fn send(&mut self, line: &str) -> Result<(), String> {
        writeln!(self.input, "{line}").and_then(|_| self.input.flush())
            .map_err(|e| format!("a engine não está respondendo: {e}"))
    }
    // Lê até a linha cuja primeira palavra é `word`; devolve a linha e o "id name".
    fn wait(&mut self, word: &str) -> Result<(String, Option<String>), String> {
        let mut name = None;
        let mut line = Vec::new();
        loop {
            line.clear();
            let n = self.output.read_until(b'\n', &mut line).map_err(|e| e.to_string())?;
            if n == 0 { return Err("a engine fechou inesperadamente".into()); }
            let text = String::from_utf8_lossy(&line).trim().to_string();
            if let Some(score) = parse_score(&text) { *SCORE.lock().unwrap() = score; }
            if let Some(n) = text.strip_prefix("id name ") { name = Some(n.to_string()); }
            if text.split_whitespace().next() == Some(word) { return Ok((text, name)); }
        }
    }
}

static SCORE: Mutex<String> = Mutex::new(String::new());

// Lê "score cp N" ou "score mate N" de uma linha info (ponto de vista da engine).
fn parse_score(line: &str) -> Option<String> {
    let mut words = line.split_whitespace().skip_while(|w| *w != "score").skip(1);
    let kind = words.next()?;
    let n: i32 = words.next()?.parse().ok()?;
    match kind {
        "cp" => Some(format!("{:+.2}", f64::from(n) / 100.0)),
        "mate" => Some(format!("mate em {n}")),
        _ => None,
    }
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
static RETURNED: Mutex<String> = Mutex::new(String::new());

fn quit() {
    if let Some(mut e) = ENGINE.lock().unwrap().take() {
        let _ = e.send("quit");
        let _ = e.child.kill();
        let _ = e.child.wait();
    }
}

fn start(path: &str) -> Result<String, String> {
    quit();
    let mut child = Command::new(path).stdin(Stdio::piped()).stdout(Stdio::piped())
        .spawn().map_err(|e| format!("não consegui abrir '{path}': {e}"))?;
    let input = child.stdin.take().ok_or("sem stdin")?;
    let output = BufReader::new(child.stdout.take().ok_or("sem stdout")?);
    let mut engine = Engine { child, input, output };
    engine.send("uci")?;
    let (_, name) = engine.wait("uciok")?;
    engine.send("ucinewgame")?;
    engine.send("isready")?;
    engine.wait("readyok")?;
    *ENGINE.lock().unwrap() = Some(engine);
    Ok(name.unwrap_or_else(|| "engine sem nome".into()))
}

fn bestmove(fen: &str, ms: f64) -> Result<String, String> {
    if fen.contains(['\n', '\r']) { return Err("FEN inválida".into()); }
    let mut guard = ENGINE.lock().unwrap();
    let engine = guard.as_mut().ok_or("chame uci_start antes")?;
    SCORE.lock().unwrap().clear();
    engine.send(&format!("position fen {fen}"))?;
    engine.send(&format!("go movetime {}", ms.max(1.0) as u64))?;
    let (line, _) = engine.wait("bestmove")?;
    line.split_whitespace().nth(1).map(str::to_string).ok_or("bestmove vazio".into())
}

fn give(result: Result<String, String>) -> Value {
    let mut text = RETURNED.lock().unwrap();
    let kind = match result {
        Ok(s) => { *text = s; STRING }
        Err(e) => { *text = e; ERROR }
    };
    Value { kind, reserved: 0, data: Data { string: Str { data: text.as_ptr(), length: text.len() } } }
}

unsafe fn args<'a>(p: *const Value, n: usize) -> &'a [Value] {
    if n == 0 { &[] } else { unsafe { slice::from_raw_parts(p, n) } }
}
unsafe fn text(v: Option<&Value>) -> Result<String, String> {
    match v {
        Some(v) if v.kind == STRING => unsafe {
            let s = v.data.string;
            Ok(String::from_utf8_lossy(slice::from_raw_parts(s.data, s.length)).into_owned())
        },
        _ => Err("esperava uma string".into()),
    }
}

unsafe extern "C" fn uci_start(p: *const Value, n: usize, _: *mut c_void) -> Value {
    give(unsafe { text(args(p, n).first()) }.and_then(|path| start(&path)))
}
unsafe extern "C" fn uci_bestmove(p: *const Value, n: usize, _: *mut c_void) -> Value {
    let a = unsafe { args(p, n) };
    give(match a {
        [fen, ms] if ms.kind == NUMBER => unsafe { text(Some(fen)) }.and_then(|f| bestmove(&f, unsafe { ms.data.number })),
        _ => Err("uso: uci_bestmove(fen, milissegundos)".into()),
    })
}
unsafe extern "C" fn uci_score(_: *const Value, _: usize, _: *mut c_void) -> Value {
    let score = SCORE.lock().unwrap().clone();
    give(Ok(score))
}
unsafe extern "C" fn uci_quit(_: *const Value, _: usize, _: *mut c_void) -> Value {
    quit();
    Value { kind: 0, reserved: 0, data: Data { number: 0.0 } }
}

#[no_mangle]
pub extern "C" fn bs_module_name() -> *const c_char { b"ucilib\0".as_ptr().cast() }
#[no_mangle]
pub extern "C" fn bs_module_abi_version() -> u32 { 2 }

/// # Safety
/// `api` precisa vir do interpretador.
#[no_mangle]
pub unsafe extern "C" fn bs_module_init(api: *const Api) {
    let Some(api) = (unsafe { api.as_ref() }) else { return };
    let (2, Some(register)) = (api.abi_version, api.register) else { return };
    let table: [(&[u8], Native); 4] =
        [(b"uci_start\0", uci_start), (b"uci_bestmove\0", uci_bestmove), (b"uci_quit\0", uci_quit), (b"uci_score\0", uci_score)];
    for (name, f) in table {
        unsafe { register(api.context, name.as_ptr().cast(), f, std::ptr::null_mut()) };
    }
}
