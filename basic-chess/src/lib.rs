// basic-chess: xadrez para o Basic Script (ABI v2).
mod rules;
use rules::{Pos, START};
use std::{cell::RefCell, ffi::{c_char, c_void}, slice};

const STRING: u32 = 3;
const ERROR: u32 = 4;
const LIST: u32 = 5;

#[repr(C)] #[derive(Clone, Copy)] pub struct Str { data: *const u8, length: usize }
#[repr(C)] #[derive(Clone, Copy)] pub struct List { items: *const Value, length: usize }
// A lista tem o mesmo tamanho da string, o maior membro usado aqui.
#[repr(C)] #[derive(Clone, Copy)] pub union Data { number: f64, string: Str, list: List }
#[repr(C)] #[derive(Clone, Copy)] pub struct Value { kind: u32, reserved: u32, data: Data }

type Native = unsafe extern "C" fn(*const Value, usize, *mut c_void) -> Value;
#[repr(C)]
pub struct Api {
    abi_version: u32, struct_size: u32, context: *mut c_void,
    register: Option<unsafe extern "C" fn(*mut c_void, *const c_char, Native, *mut c_void) -> i32>,
}

// Memória do último retorno: continua válida até a próxima chamada.
#[derive(Default)]
struct Ret { text: Vec<String>, items: Vec<Value> }
thread_local!(static RET: RefCell<Ret> = RefCell::default());

enum Out { Text(String), List(Vec<String>) }

fn string(kind: u32, s: &str) -> Value {
    Value { kind, reserved: 0, data: Data { string: Str { data: s.as_ptr(), length: s.len() } } }
}

fn give(result: Result<Out, String>) -> Value {
    RET.with(|r| {
        let mut r = r.borrow_mut();
        let (kind, text) = match result {
            Ok(Out::Text(t)) => (STRING, vec![t]),
            Ok(Out::List(l)) => (LIST, l),
            Err(e) => (ERROR, vec![e]),
        };
        r.text = text;
        if kind == LIST {
            r.items = r.text.iter().map(|s| string(STRING, s)).collect();
            let list = List { items: r.items.as_ptr(), length: r.items.len() };
            Value { kind, reserved: 0, data: Data { list } }
        } else {
            string(kind, &r.text[0])
        }
    })
}

unsafe fn texts(args: *const Value, count: usize, expected: usize) -> Result<Vec<String>, String> {
    let bad = || format!("esperava {expected} string(s)");
    if count != expected { return Err(bad()); }
    if count == 0 { return Ok(Vec::new()); }
    unsafe {
        slice::from_raw_parts(args, count).iter().map(|v| {
            if v.kind != STRING { return Err(bad()); }
            let s = v.data.string;
            Ok(String::from_utf8_lossy(slice::from_raw_parts(s.data, s.length)).into_owned())
        }).collect()
    }
}

fn position(fen: &str) -> Result<Pos, String> {
    Pos::from_fen(fen).ok_or_else(|| "FEN inválida".into())
}

macro_rules! native {
    ($name:ident, $n:expr, $a:ident, $body:expr) => {
        unsafe extern "C" fn $name(args: *const Value, count: usize, _: *mut c_void) -> Value {
            give(unsafe { texts(args, count, $n) }.and_then(|$a| $body))
        }
    };
}

native!(new, 0, _a, Ok(Out::Text(START.into())));
native!(moves, 1, a, Ok(Out::List(position(&a[0])?.legal().iter().map(|m| m.text()).collect())));
native!(play, 2, a, {
    let p = position(&a[0])?;
    let m = p.legal().into_iter().find(|m| m.text() == a[1]).ok_or(format!("lance ilegal: {}", a[1]))?;
    Ok(Out::Text(p.apply(m).fen()))
});
native!(board, 1, a, {
    let p = position(&a[0])?;
    let mut rows: Vec<String> = p.b.chunks(8).enumerate().map(|(y, row)| {
        let cells: Vec<String> = row.iter().map(|&c| (c as char).to_string()).collect();
        format!("{}  {}", 8 - y, cells.join(" "))
    }).collect();
    rows.push("   a b c d e f g h".into());
    Ok(Out::List(rows))
});
native!(status, 1, a, Ok(Out::Text(position(&a[0])?.status().into())));

#[no_mangle]
pub extern "C" fn bs_module_name() -> *const c_char { b"chesslib\0".as_ptr().cast() }
#[no_mangle]
pub extern "C" fn bs_module_abi_version() -> u32 { 2 }

/// # Safety
/// `api` precisa vir do interpretador.
#[no_mangle]
pub unsafe extern "C" fn bs_module_init(api: *const Api) {
    let Some(api) = (unsafe { api.as_ref() }) else { return };
    let (2, Some(register)) = (api.abi_version, api.register) else { return };
    let table: [(&[u8], Native); 5] = [(b"chess_new\0", new), (b"chess_moves\0", moves),
        (b"chess_move\0", play), (b"chess_board\0", board), (b"chess_status\0", status)];
    for (name, f) in table {
        unsafe { register(api.context, name.as_ptr().cast(), f, std::ptr::null_mut()) };
    }
}
