#![allow(non_camel_case_types)]

use serde_json::Value;
use std::cell::RefCell;
use std::ffi::{c_char, c_void, CString};
use std::slice;

pub const BS_ABI_VERSION: u32 = 2;

pub const BS_TYPE_NIL: u32 = 0;
pub const BS_TYPE_NUMBER: u32 = 1;
pub const BS_TYPE_BOOL: u32 = 2;
pub const BS_TYPE_STRING: u32 = 3;
pub const BS_TYPE_ERROR: u32 = 4;
pub const BS_TYPE_LIST: u32 = 5;
pub const BS_TYPE_DICT: u32 = 6;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BS_String {
    pub data: *const c_char,
    pub length: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union BS_As {
    pub number: f64,
    pub boolean: i32,
    pub string: BS_String,
    pub list: BS_List,
    pub dict: BS_Dict,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BS_List {
    pub items: *const BS_Value,
    pub length: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BS_Dict {
    pub entries: *const BS_Pair,
    pub length: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BS_Pair {
    pub key: BS_String,
    pub value: BS_Value,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BS_Value {
    pub r#type: u32,
    pub reserved: u32,
    pub r#as: BS_As,
}

pub type BS_NativeFunction =
    unsafe extern "C" fn(args: *const BS_Value, arg_count: usize, user_data: *mut c_void) -> BS_Value;

pub type BS_RegisterFunction = unsafe extern "C" fn(
    context: *mut c_void,
    name: *const c_char,
    function: BS_NativeFunction,
    user_data: *mut c_void,
) -> i32;

#[repr(C)]
pub struct BS_API {
    pub abi_version: u32,
    pub struct_size: u32,
    pub context: *mut c_void,
    pub register_function: Option<BS_RegisterFunction>,
}

thread_local! {
    static RET_BUF: RefCell<CString> = RefCell::new(CString::default());
}

fn bs_nil() -> BS_Value {
    BS_Value { r#type: BS_TYPE_NIL, reserved: 0, r#as: BS_As { number: 0.0 } }
}

fn bs_number(n: f64) -> BS_Value {
    BS_Value { r#type: BS_TYPE_NUMBER, reserved: 0, r#as: BS_As { number: n } }
}

fn bs_bool(b: bool) -> BS_Value {
    BS_Value { r#type: BS_TYPE_BOOL, reserved: 0, r#as: BS_As { boolean: if b { 1 } else { 0 } } }
}

fn bs_string(s: &str) -> BS_Value {
    RET_BUF.with(|buf| {
        let cstr = CString::new(s).unwrap_or_default();
        let ptr = cstr.as_ptr();
        let len = cstr.as_bytes().len();
        *buf.borrow_mut() = cstr;
        BS_Value {
            r#type: BS_TYPE_STRING,
            reserved: 0,
            r#as: BS_As { string: BS_String { data: ptr, length: len } },
        }
    })
}

fn bs_error(msg: &str) -> BS_Value {
    let mut v = bs_string(msg);
    v.r#type = BS_TYPE_ERROR;
    v
}

unsafe fn get_str_arg<'a>(val: &'a BS_Value) -> Option<&'a str> {
    if val.r#type != BS_TYPE_STRING {
        return None;
    }
    unsafe {
        let raw = val.r#as.string;
        if raw.data.is_null() {
            return Some("");
        }
        let bytes = slice::from_raw_parts(raw.data as *const u8, raw.length);
        std::str::from_utf8(bytes).ok()
    }
}

// Memory of the last returned list/dictionary; cleared on the next json_parse.
#[derive(Default)]
struct Arena {
    strings: Vec<Box<[u8]>>,
    lists: Vec<Box<[BS_Value]>>,
    dicts: Vec<Box<[BS_Pair]>>,
}

thread_local! {
    static ARENA: RefCell<Arena> = RefCell::new(Arena::default());
}

impl Arena {
    fn string(&mut self, s: &str) -> BS_String {
        let mut bytes = s.as_bytes().to_vec();
        bytes.push(0);
        let bytes = bytes.into_boxed_slice();
        let out = BS_String { data: bytes.as_ptr() as *const c_char, length: s.len() };
        self.strings.push(bytes);
        out
    }

    fn value(&mut self, v: &Value) -> BS_Value {
        match v {
            Value::Null => bs_nil(),
            Value::Bool(b) => bs_bool(*b),
            Value::Number(n) => bs_number(n.as_f64().unwrap_or(0.0)),
            Value::String(s) => {
                let string = self.string(s);
                BS_Value { r#type: BS_TYPE_STRING, reserved: 0, r#as: BS_As { string } }
            }
            Value::Array(a) => {
                let items: Box<[BS_Value]> = a.iter().map(|x| self.value(x)).collect();
                let list = BS_List { items: items.as_ptr(), length: items.len() };
                self.lists.push(items);
                BS_Value { r#type: BS_TYPE_LIST, reserved: 0, r#as: BS_As { list } }
            }
            Value::Object(o) => {
                let entries: Box<[BS_Pair]> = o
                    .iter()
                    .map(|(k, x)| BS_Pair { key: self.string(k), value: self.value(x) })
                    .collect();
                let dict = BS_Dict { entries: entries.as_ptr(), length: entries.len() };
                self.dicts.push(entries);
                BS_Value { r#type: BS_TYPE_DICT, reserved: 0, r#as: BS_As { dict } }
            }
        }
    }
}

// The interpreter already limits depth and size of the arguments.
unsafe fn to_json(v: &BS_Value) -> Value {
    unsafe {
        match v.r#type {
            BS_TYPE_BOOL => Value::Bool(v.r#as.boolean != 0),
            BS_TYPE_NUMBER => {
                let n = v.r#as.number;
                // Keep whole numbers as integers: 1 instead of 1.0.
                if n.fract() == 0.0 && n.abs() < 9e15 {
                    serde_json::json!(n as i64)
                } else {
                    serde_json::json!(n)
                }
            }
            BS_TYPE_STRING => Value::String(get_str_arg(v).unwrap_or("").to_string()),
            BS_TYPE_LIST => {
                let l = v.r#as.list;
                let items = if l.length == 0 { &[][..] } else { slice::from_raw_parts(l.items, l.length) };
                Value::Array(items.iter().map(|x| to_json(x)).collect())
            }
            BS_TYPE_DICT => {
                let d = v.r#as.dict;
                let entries = if d.length == 0 { &[][..] } else { slice::from_raw_parts(d.entries, d.length) };
                Value::Object(
                    entries
                        .iter()
                        .map(|p| {
                            let key = slice::from_raw_parts(p.key.data as *const u8, p.key.length);
                            (String::from_utf8_lossy(key).into_owned(), to_json(&p.value))
                        })
                        .collect(),
                )
            }
            _ => Value::Null,
        }
    }
}

unsafe extern "C" fn json_parse(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    if count != 1 || args.is_null() {
        return bs_error("json_parse(texto) espera uma string");
    }
    let Some(text) = (unsafe { get_str_arg(&*args) }) else {
        return bs_error("json_parse(texto) espera uma string");
    };
    let Ok(root) = serde_json::from_str::<Value>(text) else {
        return bs_error("json_parse: JSON inválido");
    };
    ARENA.with(|arena| {
        let mut arena = arena.borrow_mut();
        *arena = Arena::default();
        arena.value(&root)
    })
}

unsafe extern "C" fn json_stringify(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    if count != 1 || args.is_null() {
        return bs_error("json_stringify(valor) espera 1 argumento");
    }
    bs_string(&unsafe { to_json(&*args) }.to_string())
}

fn navigate<'a>(mut current: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(current);
    }
    for part in path.split('.') {
        if let Some(bracket_pos) = part.find('[') {
            let key = &part[..bracket_pos];
            if !key.is_empty() {
                current = current.get(key)?;
            }
            let mut rest = &part[bracket_pos..];
            while let Some(end_pos) = rest.find(']') {
                let idx_str = &rest[1..end_pos];
                let idx: usize = idx_str.parse().ok()?;
                current = current.get(idx)?;
                rest = &rest[end_pos + 1..];
            }
        } else {
            current = current.get(part)?;
        }
    }
    Some(current)
}

unsafe extern "C" fn json_valid(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    let slice = if count == 0 || args.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(args, count) }
    };
    let Some(text) = slice.first().and_then(|v| unsafe { get_str_arg(v) }) else {
        return bs_error("json_valid(texto) espera uma string");
    };
    bs_bool(serde_json::from_str::<Value>(text).is_ok())
}

unsafe extern "C" fn json_get(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    let slice = if count == 0 || args.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(args, count) }
    };
    if slice.len() != 2 {
        return bs_error("json_get(json, caminho) espera 2 strings");
    }
    let (Some(json_str), Some(path)) =
        (unsafe { get_str_arg(&slice[0]) }, unsafe { get_str_arg(&slice[1]) })
    else {
        return bs_error("json_get(json, caminho) espera 2 strings");
    };

    let Ok(root) = serde_json::from_str::<Value>(json_str) else {
        return bs_error("json_get: JSON inválido");
    };

    match navigate(&root, path) {
        None | Some(Value::Null) => bs_nil(),
        Some(Value::Bool(b)) => bs_bool(*b),
        Some(Value::Number(n)) => bs_number(n.as_f64().unwrap_or(0.0)),
        Some(Value::String(s)) => bs_string(s),
        Some(other) => bs_string(&other.to_string()),
    }
}

unsafe extern "C" fn json_len(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    let slice = if count == 0 || args.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(args, count) }
    };
    if slice.is_empty() || slice.len() > 2 {
        return bs_error("json_len(json, [caminho]) espera 1 ou 2 strings");
    }
    let Some(json_str) = (unsafe { get_str_arg(&slice[0]) }) else {
        return bs_error("json_len: primeiro argumento deve ser string");
    };
    let path = if slice.len() == 2 {
        unsafe { get_str_arg(&slice[1]) }.unwrap_or("")
    } else {
        ""
    };

    let Ok(root) = serde_json::from_str::<Value>(json_str) else {
        return bs_error("json_len: JSON inválido");
    };

    match navigate(&root, path) {
        Some(Value::Array(arr)) => bs_number(arr.len() as f64),
        Some(Value::Object(map)) => bs_number(map.len() as f64),
        Some(Value::String(s)) => bs_number(s.chars().count() as f64),
        _ => bs_number(0.0),
    }
}

unsafe extern "C" fn json_set(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    let slice = if count == 0 || args.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(args, count) }
    };
    if slice.len() != 3 {
        return bs_error("json_set(json, chave, valor) espera 3 argumentos");
    }
    let (Some(json_str), Some(key)) =
        (unsafe { get_str_arg(&slice[0]) }, unsafe { get_str_arg(&slice[1]) })
    else {
        return bs_error("json_set: json e chave devem ser strings");
    };

    let mut root: Value = if json_str.trim().is_empty() {
        serde_json::json!({})
    } else {
        match serde_json::from_str(json_str) {
            Ok(v) => v,
            Err(_) => return bs_error("json_set: JSON base inválido"),
        }
    };

    let new_val = match slice[2].r#type {
        BS_TYPE_NIL => Value::Null,
        BS_TYPE_BOOL => Value::Bool(unsafe { slice[2].r#as.boolean } != 0),
        BS_TYPE_NUMBER => serde_json::json!(unsafe { slice[2].r#as.number }),
        BS_TYPE_STRING => {
            let s = unsafe { get_str_arg(&slice[2]) }.unwrap_or("");
            if (s.starts_with('{') && s.ends_with('}')) || (s.starts_with('[') && s.ends_with(']')) {
                serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.to_string()))
            } else {
                Value::String(s.to_string())
            }
        }
        BS_TYPE_LIST | BS_TYPE_DICT => unsafe { to_json(&slice[2]) },
        _ => Value::Null,
    };

    if let Some(obj) = root.as_object_mut() {
        obj.insert(key.to_string(), new_val);
        bs_string(&root.to_string())
    } else {
        bs_error("json_set: o JSON raiz precisa ser um objeto {}")
    }
}

unsafe extern "C" fn json_pretty(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    let slice = if count == 0 || args.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(args, count) }
    };
    let Some(json_str) = slice.first().and_then(|v| unsafe { get_str_arg(v) }) else {
        return bs_error("json_pretty(json) espera uma string");
    };
    match serde_json::from_str::<Value>(json_str) {
        Ok(v) => bs_string(&serde_json::to_string_pretty(&v).unwrap_or_default()),
        Err(_) => bs_error("json_pretty: JSON inválido"),
    }
}

unsafe extern "C" fn json_minify(args: *const BS_Value, count: usize, _ud: *mut c_void) -> BS_Value {
    let slice = if count == 0 || args.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(args, count) }
    };
    let Some(json_str) = slice.first().and_then(|v| unsafe { get_str_arg(v) }) else {
        return bs_error("json_minify(json) espera uma string");
    };
    match serde_json::from_str::<Value>(json_str) {
        Ok(v) => bs_string(&v.to_string()),
        Err(_) => bs_error("json_minify: JSON inválido"),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bs_module_name() -> *const c_char {
    b"jsonlib\0".as_ptr() as *const c_char
}

#[unsafe(no_mangle)]
pub extern "C" fn bs_module_abi_version() -> u32 {
    BS_ABI_VERSION
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bs_module_init(api: *const BS_API) {
    if api.is_null() {
        return;
    }
    unsafe {
        if (*api).abi_version != BS_ABI_VERSION {
            return;
        }
        if let Some(register) = (*api).register_function {
            let ctx = (*api).context;
            register(ctx, b"json_parse\0".as_ptr() as *const c_char, json_parse, std::ptr::null_mut());
            register(ctx, b"json_stringify\0".as_ptr() as *const c_char, json_stringify, std::ptr::null_mut());
            register(ctx, b"json_valid\0".as_ptr() as *const c_char, json_valid, std::ptr::null_mut());
            register(ctx, b"json_get\0".as_ptr() as *const c_char, json_get, std::ptr::null_mut());
            register(ctx, b"json_len\0".as_ptr() as *const c_char, json_len, std::ptr::null_mut());
            register(ctx, b"json_set\0".as_ptr() as *const c_char, json_set, std::ptr::null_mut());
            register(ctx, b"json_pretty\0".as_ptr() as *const c_char, json_pretty, std::ptr::null_mut());
            register(ctx, b"json_minify\0".as_ptr() as *const c_char, json_minify, std::ptr::null_mut());
        }
    }
}
