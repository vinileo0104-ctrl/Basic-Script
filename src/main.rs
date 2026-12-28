use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    ffi::{CString, CStr, c_char, c_void},
    process,
};

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
    fn GetLastError() -> u32;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

#[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
#[link(name = "dl")]
extern "C" {
    fn dlopen(filename: *const c_char, flags: i32) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> i32;
    fn dlerror() -> *const c_char;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

#[cfg(target_os = "macos")]
extern "C" {
    fn dlopen(filename: *const c_char, flags: i32) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> i32;
    fn dlerror() -> *const c_char;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {

    Ident(String),
    Num(f64),
    Str(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    Bang,
    BangEq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Colon,
    Comma,
    Newline,
    Eof,
}
#[derive(Clone, Debug)]
struct Token {
    kind: Tok,
    line: usize,
}

fn lex(src: &str) -> Result<Vec<Token>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = 1;
    let mut out = Vec::new();
    let mut depth = 0usize;
    while i < c.len() {
        let ch = c[i];
        if ch == ' ' || ch == '\t' || ch == '\r' {
            i += 1;
            continue;
        }
        if ch == '\n' || ch == ';' {
            // Dentro de (), [] e {} a quebra de linha é só espaço.
            if depth == 0 {
                out.push(Token { kind: Tok::Newline, line });
            }
            if ch == '\n' {
                line += 1;
            }
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < c.len() && c[i + 1] == '/' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let start = i;
        let kind = match ch {
            '[' => { i += 1; Tok::LBracket }
            ']' => { i += 1; Tok::RBracket }
            '{' => { i += 1; Tok::LBrace }
            '}' => { i += 1; Tok::RBrace }
            ':' => { i += 1; Tok::Colon }
            '(' => { i += 1; Tok::LParen }
            ')' => {
                i += 1;
                Tok::RParen
            }
            ',' => {
                i += 1;
                Tok::Comma
            }
            '+' => {
                i += 1;
                Tok::Plus
            }
            '-' => {
                i += 1;
                Tok::Minus
            }
            '*' => {
                i += 1;
                Tok::Star
            }
            '/' => {
                i += 1;
                Tok::Slash
            }
            '%' => {
                i += 1;
                Tok::Percent
            }
            '=' => {
                i += 1;
                if i < c.len() && c[i] == '=' {
                    i += 1;
                    Tok::EqEq
                } else {
                    Tok::Eq
                }
            }
            '!' => {
                i += 1;
                if i < c.len() && c[i] == '=' {
                    i += 1;
                    Tok::BangEq
                } else {
                    Tok::Bang
                }
            }
            '<' => {
                i += 1;
                if i < c.len() && c[i] == '=' {
                    i += 1;
                    Tok::Lte
                } else {
                    Tok::Lt
                }
            }
            '>' => {
                i += 1;
                if i < c.len() && c[i] == '=' {
                    i += 1;
                    Tok::Gte
                } else {
                    Tok::Gt
                }
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    if c[i] == '\\' && i + 1 < c.len() {
                        i += 1;
                        s.push(match c[i] {
                            'n' => '\n',
                            't' => '\t',
                            '"' => '"',
                            '\\' => '\\',
                            x => x,
                        });
                    } else {
                        s.push(c[i]);
                    }
                    i += 1;
                }
                if i >= c.len() {
                    return Err(format!("Linha {line}: string não terminada"));
                }
                i += 1;
                Tok::Str(s)
            }
            d if d.is_ascii_digit() => {
                i += 1;
                while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                    i += 1;
                }
                let n: String = c[start..i].iter().collect();
                Tok::Num(
                    n.parse()
                        .map_err(|_| format!("Linha {line}: número inválido"))?,
                )
            }
            a if a.is_alphabetic() || a == '_' => {
                i += 1;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                    i += 1;
                }
                Tok::Ident(c[start..i].iter().collect())
            }
            _ => return Err(format!("Linha {line}: caractere inesperado '{ch}'")),
        };
        out.push(Token { kind, line });
    }
    out.push(Token {
        kind: Tok::Eof,
        line,
    });
    Ok(out)
}

// `define let = "create"` makes `create` an alias for the reserved word `let`.
fn resolve_aliases(tokens: Vec<Token>) -> Result<Vec<Token>, String> {
    let mut aliases: HashMap<String, String> = HashMap::new();
    let mut kept = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if matches!(&tokens[i].kind,Tok::Ident(s) if s=="define") {
            let line = tokens[i].line;
            if i + 3 >= tokens.len() {
                return Err(format!("Linha {line}: definição de alias incompleta"));
            }
            let key = match &tokens[i + 1].kind {
                Tok::Ident(s) => s.clone(),
                _ => {
                    return Err(format!(
                        "Linha {line}: esperado nome de palavra-chave após define"
                    ))
                }
            };
            if tokens[i + 2].kind != Tok::Eq {
                return Err(format!("Linha {line}: esperado '=' na definição de alias"));
            }
            let alias = match &tokens[i + 3].kind {
                Tok::Str(s) => s.clone(),
                _ => return Err(format!("Linha {line}: o alias deve ser uma string")),
            };
            if alias.is_empty()
                || !alias.chars().next().unwrap().is_alphabetic()
                || !alias.chars().all(|x| x.is_alphanumeric() || x == '_')
            {
                return Err(format!(
                    "Linha {line}: alias deve ser um identificador válido"
                ));
            }
            if ["define", "start", "end", "else"].contains(&alias.as_str()) {
                return Err(format!(
                    "Linha {line}: '{alias}' é uma palavra reservada estrutural"
                ));
            }
            if aliases.insert(alias.clone(), key.clone()).is_some() {
                return Err(format!(
                    "Linha {line}: alias '{alias}' definido mais de uma vez"
                ));
            }
            i += 4;
            if i < tokens.len() && tokens[i].kind == Tok::Newline {
                i += 1;
            }
            continue;
        }
        kept.push(tokens[i].clone());
        i += 1;
    }
    for t in &mut kept {
        if let Tok::Ident(s) = &t.kind {
            if let Some(original) = aliases.get(s) {
                t.kind = Tok::Ident(original.clone());
            }
        }
    }
    Ok(kept)
}

#[derive(Clone, Debug)]
enum Expr {
    Val(Value),
    Var(String),
    Unary(Tok, Box<Expr>),
    Binary(Box<Expr>, Tok, Box<Expr>),
    Call(String, Vec<Expr>),
    Array(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Index(Box<Expr>, Box<Expr>),
}
#[derive(Clone, Debug)]
enum Stmt {
    Let(String, Expr),
    Assign(String, Expr),
    SetIndex(String, Expr, Expr),
    Print(Expr),
    Expr(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    For(String, Expr, Vec<Stmt>),
    Fn(String, Vec<String>, Vec<Stmt>),
    Import(String),
    Return(Expr),
    Break,
    Continue,
}
#[derive(Clone, Debug, PartialEq)]
enum Flow { Return(Value), Break, Continue, Normal }
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Num(f64),
    Str(String),
    Bool(bool),
    Nil,
    Array(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<HashMap<String, Value>>>),
}
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Num(n) => {
                if n.fract() == 0.0 {
                    write!(f, "{}", *n as i64)
                } else {
                    write!(f, "{n}")
                }
            }
            Value::Str(s) => write!(f, "{s}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Nil => write!(f, "nil"),
            Value::Array(a) => write!(f, "[{}]", a.borrow().iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")),
            Value::Dict(d) => write!(f, "{{{}}}", d.borrow().iter().map(|(k,v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", ")),
        }
    }
}

// Basic Standard Library
fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "len"
            | "type"
            | "str"
            | "int"
            | "float"
            | "bool"
            | "abs"
            | "round"
            | "min"
            | "max"
            | "sqrt"
            | "upper"
            | "lower"
            | "read_file"
            | "write_file"
            | "append_file"
            | "file_exists"
            | "is_file"
            | "is_dir"
            | "delete_file"
            | "rename_file"
            | "copy_file"
            | "create_dir"
            | "create_dir_all"
            | "list_dir"
            | "file_size"
            | "read_lines"
            | "write_lines"
            | "push" | "pop" | "insert" | "remove" | "contains" | "join" | "split"
            | "keys" | "values" | "has_key" | "delete"
    )
}

fn number_arg(name: &str, args: &[Value], index: usize) -> Result<f64, String> {
    match args.get(index) {
        Some(Value::Num(n)) => Ok(*n),
        Some(v) => Err(format!(
            "{name}(): argumento {} deve ser número, recebido {}",
            index + 1,
            value_type(v)
        )),
        None => Err(format!("{name}(): argumento {} ausente", index + 1)),
    }
}

fn value_type(value: &Value) -> &'static str {
    match value {
        Value::Num(_) => "number",
        Value::Str(_) => "string",
        Value::Bool(_) => "boolean",
        Value::Nil => "nil",
        Value::Array(_) => "array",
        Value::Dict(_) => "dictionary",
    }
}

fn check_arity(name: &str, args: &[Value], expected: usize) -> Result<(), String> {
    if args.len() != expected {
        return Err(format!(
            "{name}() espera {expected} argumento(s), recebeu {}",
            args.len()
        ));
    }
    Ok(())
}

fn string_arg(name: &str, args: &[Value], index: usize) -> Result<String, String> {
    match args.get(index) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(v) => Err(format!("{name}(): argumento {} deve ser string, recebido {}", index + 1, value_type(v))),
        None => Err(format!("{name}(): argumento {} ausente", index + 1)),
    }
}

fn io_error(name: &str, path: &str, error: io::Error) -> String {
    format!("{name}(): erro em '{path}': {error}")
}

fn call_builtin(name: &str, args: Vec<Value>) -> Result<Value, String> {
    match name {
        "len" => {
            check_arity(name, &args, 1)?;
            match &args[0] {
                Value::Str(s) => Ok(Value::Num(s.chars().count() as f64)),
                Value::Array(a) => Ok(Value::Num(a.borrow().len() as f64)),
                Value::Dict(d) => Ok(Value::Num(d.borrow().len() as f64)),
                v => Err(format!(
                    "len() não aceita {}; esperado string, array ou dicionário",
                    value_type(v)
                )),
            }
        }
        "type" => {
            check_arity(name, &args, 1)?;
            Ok(Value::Str(value_type(&args[0]).to_string()))
        }
        "str" => {
            check_arity(name, &args, 1)?;
            Ok(Value::Str(args[0].to_string()))
        }
        "int" => {
            check_arity(name, &args, 1)?;
            match &args[0] {
                Value::Num(n) if n.is_finite() => Ok(Value::Num(n.trunc())),
                Value::Str(s) => s
                    .trim()
                    .parse::<i64>()
                    .map(|n| Value::Num(n as f64))
                    .map_err(|_| "int(): string não representa um inteiro válido".into()),
                v => Err(format!("int() não pode converter {}", value_type(v))),
            }
        }
        "float" => {
            check_arity(name, &args, 1)?;
            match &args[0] {
                Value::Num(n) => Ok(Value::Num(*n)),
                Value::Str(s) => s
                    .trim()
                    .parse::<f64>()
                    .map(Value::Num)
                    .map_err(|_| "float(): string não representa um número válido".into()),
                v => Err(format!("float() não pode converter {}", value_type(v))),
            }
        }
        "bool" => {
            check_arity(name, &args, 1)?;
            let truth = match &args[0] {
                Value::Bool(b) => *b,
                Value::Nil => false,
                Value::Num(n) => *n != 0.0,
                Value::Str(s) => !s.is_empty(),
                Value::Array(a) => !a.borrow().is_empty(),
                Value::Dict(d) => !d.borrow().is_empty(),
            };
            Ok(Value::Bool(truth))
        }
        "abs" => {
            check_arity(name, &args, 1)?;
            Ok(Value::Num(number_arg(name, &args, 0)?.abs()))
        }
        "round" => {
            check_arity(name, &args, 1)?;
            Ok(Value::Num(number_arg(name, &args, 0)?.round()))
        }
        "min" | "max" => {
            if args.len() < 2 {
                return Err(format!("{name}() espera pelo menos 2 argumentos"));
            }
            let mut values = args.iter().enumerate().map(|(i, v)| match v {
                Value::Num(n) => Ok(*n),
                _ => Err(format!("{name}(): argumento {} deve ser número", i + 1)),
            });
            let first = values.next().unwrap()?;
            let result = values.try_fold(first, |acc, item| {
                let n = item?;
                Ok::<f64, String>(if name == "min" {
                    acc.min(n)
                } else {
                    acc.max(n)
                })
            })?;
            Ok(Value::Num(result))
        }
        "sqrt" => {
            check_arity(name, &args, 1)?;
            let n = number_arg(name, &args, 0)?;
            if n < 0.0 {
                return Err("sqrt() não aceita números negativos".into());
            }
            Ok(Value::Num(n.sqrt()))
        }
        "upper" | "lower" => {
            check_arity(name, &args, 1)?;
            match &args[0] {
                Value::Str(s) if name == "upper" => Ok(Value::Str(s.to_uppercase())),
                Value::Str(s) => Ok(Value::Str(s.to_lowercase())),
                v => Err(format!("{name}() espera string, recebeu {}", value_type(v))),
            }
        }
        "read_file" => {
            check_arity(name, &args, 1)?;
            let path = string_arg(name, &args, 0)?;
            fs::read_to_string(&path).map(Value::Str).map_err(|e| io_error(name, &path, e))
        }
        "write_file" | "append_file" => {
            check_arity(name, &args, 2)?;
            let path = string_arg(name, &args, 0)?;
            let content = string_arg(name, &args, 1)?;
            let result = if name == "write_file" {
                fs::write(&path, content)
            } else {
                use std::fs::OpenOptions;
                OpenOptions::new().create(true).append(true).open(&path)
                    .and_then(|mut file| file.write_all(content.as_bytes()))
            };
            result.map(|_| Value::Bool(true)).map_err(|e| io_error(name, &path, e))
        }
        "file_exists" | "is_file" | "is_dir" => {
            check_arity(name, &args, 1)?;
            let path = string_arg(name, &args, 0)?;
            let p = Path::new(&path);
            Ok(Value::Bool(match name { "is_file" => p.is_file(), "is_dir" => p.is_dir(), _ => p.exists() }))
        }
        "delete_file" => {
            check_arity(name, &args, 1)?;
            let path = string_arg(name, &args, 0)?;
            fs::remove_file(&path).map(|_| Value::Bool(true)).map_err(|e| io_error(name, &path, e))
        }
        "rename_file" | "copy_file" => {
            check_arity(name, &args, 2)?;
            let from = string_arg(name, &args, 0)?;
            let to = string_arg(name, &args, 1)?;
            let result = if name == "rename_file" { fs::rename(&from, &to).map(|_| ()) } else { fs::copy(&from, &to).map(|_| ()) };
            result.map(|_| Value::Bool(true)).map_err(|e| format!("{name}(): '{from}' -> '{to}': {e}"))
        }
        "create_dir" | "create_dir_all" => {
            check_arity(name, &args, 1)?;
            let path = string_arg(name, &args, 0)?;
            let result = if name == "create_dir" { fs::create_dir(&path) } else { fs::create_dir_all(&path) };
            result.map(|_| Value::Bool(true)).map_err(|e| io_error(name, &path, e))
        }
        "list_dir" => {
            check_arity(name, &args, 1)?;
            let path = string_arg(name, &args, 0)?;
            let entries = fs::read_dir(&path).map_err(|e| io_error(name, &path, e))?;
            let mut names = Vec::new();
            for entry in entries { names.push(entry.map_err(|e| io_error(name, &path, e))?.file_name().to_string_lossy().into_owned()); }
            names.sort();
            Ok(Value::Str(names.join("\n")))
        }
        "file_size" => {
            check_arity(name, &args, 1)?;
            let path = string_arg(name, &args, 0)?;
            fs::metadata(&path).map(|m| Value::Num(m.len() as f64)).map_err(|e| io_error(name, &path, e))
        }
        "read_lines" => {
            check_arity(name, &args, 1)?;
            let path = string_arg(name, &args, 0)?;
            let content = fs::read_to_string(&path).map_err(|e| io_error(name, &path, e))?;
            Ok(Value::Str(content.lines().collect::<Vec<_>>().join("\n")))
        }
        "write_lines" => {
            check_arity(name, &args, 2)?;
            let path = string_arg(name, &args, 0)?;
            let lines = string_arg(name, &args, 1)?;
            let content = lines.lines().collect::<Vec<_>>().join("\n");
            fs::write(&path, content).map(|_| Value::Bool(true)).map_err(|e| io_error(name, &path, e))
        }
        "push" => { check_arity(name,&args,2)?; if let Value::Array(a)=&args[0] { a.borrow_mut().push(args[1].clone()); Ok(args[0].clone()) } else { Err("push(): primeiro argumento deve ser array".into()) } }
        "pop" => { check_arity(name,&args,1)?; if let Value::Array(a)=&args[0] { Ok(a.borrow_mut().pop().unwrap_or(Value::Nil)) } else { Err("pop(): argumento deve ser array".into()) } }
        "insert" => { check_arity(name,&args,3)?; if let Value::Array(a)=&args[0] { let n=number_arg(name,&args,1)?; if n<0.0 || n.fract()!=0.0 {return Err("insert(): índice inválido".into())} let mut a=a.borrow_mut(); let i=n as usize; if i>a.len(){return Err("insert(): índice fora dos limites".into())} a.insert(i,args[2].clone()); Ok(args[0].clone()) } else { Err("insert(): primeiro argumento deve ser array".into()) } }
        "remove" => { check_arity(name,&args,2)?; if let Value::Array(a)=&args[0] { let n=number_arg(name,&args,1)?; if n<0.0 || n.fract()!=0.0 {return Err("remove(): índice inválido".into())} let mut a=a.borrow_mut(); let i=n as usize; if i>=a.len(){return Err("remove(): índice fora dos limites".into())} Ok(a.remove(i)) } else { Err("remove(): primeiro argumento deve ser array".into()) } }
        "contains" => { check_arity(name,&args,2)?; if let Value::Array(a)=&args[0] { Ok(Value::Bool(a.borrow().contains(&args[1]))) } else if let Value::Str(s)=&args[0] { Ok(Value::Bool(s.contains(&args[1].to_string()))) } else { Err("contains(): primeiro argumento deve ser array ou string".into()) } }
        "join" => { check_arity(name,&args,2)?; let sep=string_arg(name,&args,1)?; if let Value::Array(a)=&args[0] { Ok(Value::Str(a.borrow().iter().map(ToString::to_string).collect::<Vec<_>>().join(&sep))) } else { Err("join(): primeiro argumento deve ser array".into()) } }
        "split" => { check_arity(name,&args,2)?; let value=string_arg(name,&args,0)?; let sep=string_arg(name,&args,1)?; if sep.is_empty(){return Err("split(): separador não pode ser vazio".into())} Ok(Value::Array(Rc::new(RefCell::new(value.split(&sep).map(|x|Value::Str(x.into())).collect())))) }
        "keys" | "values" => { check_arity(name,&args,1)?; if let Value::Dict(d)=&args[0] { let d=d.borrow(); let mut pairs=d.iter().collect::<Vec<_>>(); pairs.sort_by(|a,b|a.0.cmp(b.0)); let out=if name=="keys" {pairs.into_iter().map(|(k,_)|Value::Str(k.clone())).collect()} else {pairs.into_iter().map(|(_,v)|v.clone()).collect()}; Ok(Value::Array(Rc::new(RefCell::new(out)))) } else { Err(format!("{name}(): argumento deve ser dicionário")) } }
        "has_key" => { check_arity(name,&args,2)?; let key=string_arg(name,&args,1)?; if let Value::Dict(d)=&args[0] { Ok(Value::Bool(d.borrow().contains_key(&key))) } else { Err("has_key(): primeiro argumento deve ser dicionário".into()) } }
        "delete" => { check_arity(name,&args,2)?; let key=string_arg(name,&args,1)?; if let Value::Dict(d)=&args[0] { Ok(d.borrow_mut().remove(&key).unwrap_or(Value::Nil)) } else { Err("delete(): primeiro argumento deve ser dicionário".into()) } }
        _ => Err(format!("Função nativa desconhecida: {name}")),
    }
}

struct Parser {
    t: Vec<Token>,
    i: usize,
}
impl Parser {
    fn new(t: Vec<Token>) -> Self {
        Self { t, i: 0 }
    }
    fn kind(&self) -> &Tok {
        &self.t[self.i].kind
    }
    fn line(&self) -> usize {
        self.t[self.i].line
    }
    fn advance(&mut self) -> Tok {
        let x = self.t[self.i].kind.clone();
        if !matches!(x, Tok::Eof) {
            self.i += 1;
        }
        x
    }
    fn ident(&mut self) -> Result<String, String> {
        match self.advance() {
            Tok::Ident(s) => Ok(s),
            _ => Err(format!("Linha {}: identificador esperado", self.line())),
        }
    }
    fn skip_nl(&mut self) {
        while self.kind() == &Tok::Newline {
            self.advance();
        }
    }
    fn expect_ident(&mut self, s: &str) -> Result<(), String> {
        match self.advance() {
            Tok::Ident(x) if x == s => Ok(()),
            _ => Err(format!("Linha {}: esperado '{s}'", self.line())),
        }
    }
    fn program(&mut self) -> Result<Vec<Stmt>, String> {
        let mut v = Vec::new();
        self.skip_nl();
        while self.kind() != &Tok::Eof {
            v.push(self.stmt()?);
            self.skip_nl();
        }
        Ok(v)
    }
    fn block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect_ident("start")?;
        self.skip_nl();
        let mut v = Vec::new();
        while !matches!(self.kind(),Tok::Ident(s) if s=="end"||s=="else")
            && self.kind() != &Tok::Eof
        {
            v.push(self.stmt()?);
            self.skip_nl();
        }
        Ok(v)
    }
    // Parse an entire if / else if / else chain without consuming `end`.
    // Only the outermost conditional statement owns the closing `end`.
    fn if_chain(&mut self) -> Result<Stmt, String> {
        self.expect_ident("if")?;
        let cond = self.expr(0)?;
        let yes = self.block()?;
        let no = if matches!(self.kind(),Tok::Ident(s) if s=="else") {
            self.advance();
            self.skip_nl();
            if matches!(self.kind(),Tok::Ident(s) if s=="if") {
                vec![self.if_chain()?]
            } else {
                self.block()?
            }
        } else {
            Vec::new()
        };
        Ok(Stmt::If(cond, yes, no))
    }
    fn stmt(&mut self) -> Result<Stmt, String> {
        if matches!(self.kind(), Tok::Ident(s) if s == "import") {
            self.advance();
            let name = match self.advance() {
                Tok::Ident(name) | Tok::Str(name) => name,
                _ => return Err(format!("Linha {}: esperado nome de módulo ou caminho .bs após import", self.line())),
            };
            return Ok(Stmt::Import(name));
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="let"||s=="var") {
            self.advance();
            let n = self.ident()?;
            if self.advance() != Tok::Eq {
                return Err(format!("Linha {}: esperado '='", self.line()));
            }
            return Ok(Stmt::Let(n, self.expr(0)?));
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="print") {
            self.advance();
            self.expect(Tok::LParen, "'('")?;
            let e = self.expr(0)?;
            self.expect(Tok::RParen, "')'")?;
            return Ok(Stmt::Print(e));
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="if") {
            let conditional = self.if_chain()?;
            self.expect_ident("end")?;
            return Ok(conditional);
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="while") {
            self.advance();
            let cond = self.expr(0)?;
            let body = self.block()?;
            self.expect_ident("end")?;
            return Ok(Stmt::While(cond, body));
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="for") {
            self.advance();
            let name=self.ident()?;
            self.expect_ident("in")?;
            let collection=self.expr(0)?;
            let body=self.block()?;
            self.expect_ident("end")?;
            return Ok(Stmt::For(name,collection,body));
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="fn") {
            self.advance();
            let name = self.ident()?;
            self.expect(Tok::LParen, "'('")?;
            let mut args = Vec::new();
            if self.kind() != &Tok::RParen {
                loop {
                    args.push(self.ident()?);
                    if self.kind() != &Tok::Comma {
                        break;
                    }
                    self.advance();
                }
            }
            self.expect(Tok::RParen, "')'")?;
            let body = self.block()?;
            self.expect_ident("end")?;
            return Ok(Stmt::Fn(name, args, body));
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="return") {
            self.advance();
            return Ok(Stmt::Return(self.expr(0)?));
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="break") {
            self.advance();
            return Ok(Stmt::Break);
        }
        if matches!(self.kind(),Tok::Ident(s) if s=="continue") {
            self.advance();
            return Ok(Stmt::Continue);
        }
        if let Tok::Ident(name) = self.kind().clone() {
            if self.t.get(self.i + 1).map(|x| &x.kind) == Some(&Tok::LBracket) {
                self.advance(); self.advance();
                let index=self.expr(0)?;
                self.expect(Tok::RBracket, "']'")?;
                if self.advance()!=Tok::Eq { return Err(format!("Linha {}: esperado '='", self.line())); }
                return Ok(Stmt::SetIndex(name,index,self.expr(0)?));
            }
            if self.t.get(self.i + 1).map(|x| &x.kind) == Some(&Tok::Eq) {
                self.advance();
                self.advance();
                return Ok(Stmt::Assign(name, self.expr(0)?));
            }
        }
        Ok(Stmt::Expr(self.expr(0)?))
    }
    fn expect(&mut self, k: Tok, label: &str) -> Result<(), String> {
        if self.advance() == k {
            Ok(())
        } else {
            Err(format!("Linha {}: esperado {label}", self.line()))
        }
    }
    fn expr(&mut self, min: u8) -> Result<Expr, String> {
        let mut left = match self.advance() {
            Tok::Num(n) => Expr::Val(Value::Num(n)),
            Tok::Str(s) => Expr::Val(Value::Str(s)),
            Tok::Ident(s) if s == "true" => Expr::Val(Value::Bool(true)),
            Tok::Ident(s) if s == "false" => Expr::Val(Value::Bool(false)),
            Tok::Ident(s) if s == "nil" => Expr::Val(Value::Nil),
            Tok::Ident(s) => {
                if self.kind() == &Tok::LParen {
                    self.advance();
                    let mut a = Vec::new();
                    if self.kind() != &Tok::RParen {
                        loop {
                            a.push(self.expr(0)?);
                            if self.kind() != &Tok::Comma {
                                break;
                            }
                            self.advance();
                        }
                    }
                    self.expect(Tok::RParen, "')'")?;
                    Expr::Call(s, a)
                } else {
                    Expr::Var(s)
                }
            }
            Tok::Minus => Expr::Unary(Tok::Minus, Box::new(self.expr(7)?)),
            Tok::Bang => Expr::Unary(Tok::Bang, Box::new(self.expr(7)?)),
            Tok::Ident(s) if s == "not" => Expr::Unary(Tok::Bang, Box::new(self.expr(7)?)),
            Tok::LParen => { let e=self.expr(0)?; self.expect(Tok::RParen, "')'")?; e }
            Tok::LBracket => { let mut a=Vec::new(); if self.kind()!=&Tok::RBracket { loop { a.push(self.expr(0)?); if self.kind()!=&Tok::Comma {break} self.advance(); if self.kind()==&Tok::RBracket {break} } } self.expect(Tok::RBracket, "']'")?; Expr::Array(a) }
            Tok::LBrace => { let mut d=Vec::new(); if self.kind()!=&Tok::RBrace { loop { let key=match self.kind().clone() { Tok::Ident(k)=>{self.advance(); Expr::Val(Value::Str(k))}, _=>self.expr(0)? }; self.expect(Tok::Colon, "':'")?; let val=self.expr(0)?; d.push((key,val)); if self.kind()!=&Tok::Comma {break} self.advance(); if self.kind()==&Tok::RBrace {break} } } self.expect(Tok::RBrace, "'}'")?; Expr::Dict(d) }
            x => return Err(format!("Linha {}: expressão inesperada {x:?}", self.line())),
        };
        loop {
            if self.kind()==&Tok::LBracket { self.advance(); let index=self.expr(0)?; self.expect(Tok::RBracket, "']'")?; left=Expr::Index(Box::new(left),Box::new(index)); continue; }
            let (prec, op) = match self.kind() {
                Tok::Ident(s) if s == "or" => (1, Tok::Or),
                Tok::Ident(s) if s == "and" => (2, Tok::And),
                Tok::EqEq => (3, Tok::EqEq),
                Tok::BangEq => (3, Tok::BangEq),
                Tok::Lt => (4, Tok::Lt),
                Tok::Lte => (4, Tok::Lte),
                Tok::Gt => (4, Tok::Gt),
                Tok::Gte => (4, Tok::Gte),
                Tok::Plus => (5, Tok::Plus),
                Tok::Minus => (5, Tok::Minus),
                Tok::Star => (6, Tok::Star),
                Tok::Slash => (6, Tok::Slash),
                Tok::Percent => (6, Tok::Percent),
                _ => break,
            };
            if prec < min {
                break;
            }
            self.advance();
            let right = self.expr(prec + 1)?;
            left = Expr::Binary(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }
}

// Stable C ABI (v1 and v2) exposed by include/basic_libs.h.
const BS_ABI_VERSION: u32 = 2;
// Limits for lists/dictionaries crossing the boundary (also stops cycles).
const ABI_MAX_DEPTH: usize = 64;
const ABI_MAX_VALUES: usize = 1_000_000;

#[repr(C)]
#[derive(Clone, Copy)]
struct BSString { data: *const c_char, length: usize }
#[repr(C)]
#[derive(Clone, Copy)]
union BSValueData { number: f64, boolean: i32, string: BSString, list: BSList, dict: BSDict }
#[repr(C)]
#[derive(Clone, Copy)]
struct BSList { items: *const BSValue, length: usize }
#[repr(C)]
#[derive(Clone, Copy)]
struct BSDict { entries: *const BSPair, length: usize }
#[repr(C)]
#[derive(Clone, Copy)]
struct BSPair { key: BSString, value: BSValue }
#[repr(C)]
#[derive(Clone, Copy)]
struct BSValue { kind: u32, reserved: u32, data: BSValueData }
type BSNativeFunction = unsafe extern "C" fn(*const BSValue, usize, *mut c_void) -> BSValue;
type BSRegisterFunction = unsafe extern "C" fn(*mut c_void, *const c_char, Option<BSNativeFunction>, *mut c_void) -> i32;
#[repr(C)]
struct BSApi { abi_version: u32, struct_size: u32, context: *mut c_void, register_function: Option<BSRegisterFunction> }
type BSInitFunction = unsafe extern "C" fn(*const BSApi);

#[derive(Clone, Copy)]
struct RegisteredNative { callback: BSNativeFunction, user_data: *mut c_void, abi: u32 }
struct Registry<'a> { functions: &'a mut HashMap<String, RegisteredNative>, abi: u32 }
type BSVersionFunction = unsafe extern "C" fn() -> u32;

unsafe extern "C" fn bs_register_function(context: *mut c_void, name: *const c_char,
                                             callback: Option<BSNativeFunction>, user_data: *mut c_void) -> i32 {
    if context.is_null() || name.is_null() { return 0; }
    let Some(callback) = callback else { return 0; };
    let registry = &mut *(context as *mut Registry);
    let name = CStr::from_ptr(name).to_string_lossy().into_owned();
    if name.is_empty() || registry.functions.contains_key(&name) { return 0; }
    registry.functions.insert(name, RegisteredNative { callback, user_data, abi: registry.abi });
    1
}

// Owns the memory behind the arguments of one native call. Moving a CString or
// a boxed slice does not move its heap data, so the pointers stay valid.
#[derive(Default)]
struct AbiArena {
    strings: Vec<CString>,
    lists: Vec<Box<[BSValue]>>,
    dicts: Vec<Box<[BSPair]>>,
    count: usize,
}

impl AbiArena {
    fn string(&mut self, s: &str) -> Result<BSString, String> {
        let c = CString::new(s).map_err(|_| "string contém byte NUL e não pode ser enviada à biblioteca C".to_string())?;
        let out = BSString { data: c.as_ptr(), length: s.len() };
        self.strings.push(c);
        Ok(out)
    }

    fn value(&mut self, value: &Value, abi: u32, depth: usize) -> Result<BSValue, String> {
        check_abi_limits(depth, &mut self.count)?;
        if abi < 2 && matches!(value, Value::Array(_) | Value::Dict(_)) {
            return Err("esta biblioteca usa a ABI v1, que não aceita arrays nem dicionários (recompile com a SDK v2)".into());
        }
        let (kind, data) = match value {
            Value::Nil => (0, BSValueData { number: 0.0 }),
            Value::Num(n) => (1, BSValueData { number: *n }),
            Value::Bool(b) => (2, BSValueData { boolean: i32::from(*b) }),
            Value::Str(s) => (3, BSValueData { string: self.string(s)? }),
            Value::Array(a) => {
                let mut items = Vec::new();
                for item in a.borrow().iter() {
                    items.push(self.value(item, abi, depth + 1)?);
                }
                let items = items.into_boxed_slice();
                let list = BSList { items: items.as_ptr(), length: items.len() };
                self.lists.push(items);
                (5, BSValueData { list })
            }
            Value::Dict(d) => {
                let map = d.borrow();
                // Sorted so the library always sees the same order.
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                let mut entries = Vec::with_capacity(keys.len());
                for key in keys {
                    let value = self.value(&map[key], abi, depth + 1)?;
                    entries.push(BSPair { key: self.string(key)?, value });
                }
                let entries = entries.into_boxed_slice();
                let dict = BSDict { entries: entries.as_ptr(), length: entries.len() };
                self.dicts.push(entries);
                (6, BSValueData { dict })
            }
        };
        Ok(BSValue { kind, reserved: 0, data })
    }
}

fn check_abi_limits(depth: usize, count: &mut usize) -> Result<(), String> {
    *count += 1;
    if depth > ABI_MAX_DEPTH {
        return Err("estrutura aninhada demais (ou que contém a si mesma)".into());
    }
    if *count > ABI_MAX_VALUES {
        return Err("estrutura grande demais para passar à biblioteca".into());
    }
    Ok(())
}

// SAFETY (both readers): the library must honour the SDK's pointer contract.
unsafe fn abi_slice<'a, T>(data: *const T, length: usize) -> Result<&'a [T], String> {
    if length == 0 { return Ok(&[]); }
    if data.is_null() || length > ABI_MAX_VALUES {
        return Err("biblioteca retornou ponteiro ou tamanho inválido".into());
    }
    Ok(std::slice::from_raw_parts(data, length))
}

unsafe fn abi_text(s: BSString) -> Result<String, String> {
    if s.length == 0 { return Ok(String::new()); }
    if s.data.is_null() { return Err("biblioteca retornou string inválida".into()); }
    let bytes = std::slice::from_raw_parts(s.data as *const u8, s.length);
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

fn value_from_abi(value: BSValue, abi: u32) -> Result<Value, String> {
    read_abi(&value, abi, 0, &mut 0)
}

fn read_abi(value: &BSValue, abi: u32, depth: usize, count: &mut usize) -> Result<Value, String> {
    check_abi_limits(depth, count)?;
    unsafe {
        match value.kind {
            0 => Ok(Value::Nil),
            1 => Ok(Value::Num(value.data.number)),
            2 => Ok(Value::Bool(value.data.boolean != 0)),
            3 => Ok(Value::Str(abi_text(value.data.string)?)),
            4 => Err(abi_text(value.data.string)?),
            5 if abi >= 2 => {
                let list = value.data.list;
                let items = abi_slice(list.items, list.length)?
                    .iter()
                    .map(|item| read_abi(item, abi, depth + 1, count))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Value::Array(Rc::new(RefCell::new(items))))
            }
            6 if abi >= 2 => {
                let dict = value.data.dict;
                let mut map = HashMap::new();
                for pair in abi_slice(dict.entries, dict.length)? {
                    let item = read_abi(&pair.value, abi, depth + 1, count)?;
                    map.insert(abi_text(pair.key)?, item);
                }
                Ok(Value::Dict(Rc::new(RefCell::new(map))))
            }
            other => Err(format!("biblioteca retornou tipo BS_Value desconhecido: {other}")),
        }
    }
}

// Native libraries stay loaded for the entire interpreter lifetime.
struct NativeLibrary {
    handle: *mut c_void,
    path: PathBuf,
}

impl NativeLibrary {
    fn load(path: &Path) -> Result<Self, String> {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::ffi::OsStrExt;
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
            if handle.is_null() {
                let code = unsafe { GetLastError() };
                return Err(format!("não foi possível carregar '{}': erro do Windows {code}", path.display()));
            }
            Ok(Self { handle, path: path.to_path_buf() })
        }
        #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos", target_os = "freebsd"))]
        {
            let filename = CString::new(path.to_string_lossy().as_bytes())
                .map_err(|_| "caminho da biblioteca contém byte NUL".to_string())?;
            const RTLD_NOW: i32 = 2;
            let handle = unsafe { dlopen(filename.as_ptr(), RTLD_NOW) };
            if handle.is_null() {
                let detail = unsafe {
                    let error = dlerror();
                    if error.is_null() { "erro desconhecido".to_string() }
                    else { CStr::from_ptr(error).to_string_lossy().into_owned() }
                };
                return Err(format!("não foi possível carregar '{}': {detail}", path.display()));
            }
            Ok(Self { handle, path: path.to_path_buf() })
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android", target_os = "macos", target_os = "freebsd")))]
        {
            let _ = path;
            Err("carregamento de bibliotecas nativas não é suportado nesta plataforma".into())
        }
    }

    fn symbol(&self, name: &str) -> *mut c_void {
        let symbol = CString::new(name).unwrap();
        #[cfg(target_os = "windows")]
        let address = unsafe { GetProcAddress(self.handle, symbol.as_ptr()) };
        #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos", target_os = "freebsd"))]
        let address = unsafe { dlsym(self.handle, symbol.as_ptr()) };
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android", target_os = "macos", target_os = "freebsd")))]
        let address: *mut c_void = std::ptr::null_mut();
        address
    }

    fn initialize(&self, functions: &mut HashMap<String, RegisteredNative>) -> Result<(), String> {
        let address = self.symbol("bs_module_init");
        if address.is_null() {
            return Err(format!("biblioteca '{}' não exporta bs_module_init (SDK Basic Script)", self.path.display()));
        }
        let init: BSInitFunction = unsafe { std::mem::transmute(address) };
        // Modules built before v2 don't export the version function.
        let version = self.symbol("bs_module_abi_version");
        let abi = if version.is_null() {
            1
        } else {
            let version: BSVersionFunction = unsafe { std::mem::transmute(version) };
            unsafe { version() }
        };
        if !(1..=BS_ABI_VERSION).contains(&abi) {
            return Err(format!("biblioteca '{}' usa a ABI v{abi}; este interpretador suporta até a v{BS_ABI_VERSION}", self.path.display()));
        }
        let mut registry = Registry { functions, abi };
        let api = BSApi { abi_version: abi, struct_size: std::mem::size_of::<BSApi>() as u32,
                          context: &mut registry as *mut _ as *mut c_void,
                          register_function: Some(bs_register_function) };
        unsafe { init(&api); }
        Ok(())
    }
}

impl Drop for NativeLibrary {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        unsafe {
            let _ = FreeLibrary(self.handle);
        }
        #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos", target_os = "freebsd"))]
        unsafe {
            let _ = dlclose(self.handle);
        }
    }
}

fn native_library_path(module: &str, source_dir: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    let filename = format!("{module}.dll");
    #[cfg(target_os = "macos")]
    let filename = format!("{module}.dylib");
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let filename = format!("{module}.so");
        let local = source_dir.join(&filename);
    if local.is_file() {
        return local;
    }

    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    env::var_os(home)
        .map(|h| PathBuf::from(h).join("bs").join("packages").join(&filename))
        .filter(|global| global.is_file())
        .unwrap_or(local)
}

struct Interpreter {
    vars: HashMap<String, Value>,
    funcs: HashMap<String, (Vec<String>, Vec<Stmt>)>,
    depth: usize,
    source_dir: PathBuf,
    script_args: Vec<String>,
    native_libraries: Vec<NativeLibrary>,
    native_functions: HashMap<String, RegisteredNative>,
    imported_scripts: HashSet<PathBuf>,
    max_iterations: Option<usize>,
}
impl Interpreter {
    fn new(source_dir: PathBuf) -> Self {
        Self {
            vars: HashMap::new(),
            funcs: HashMap::new(),
            depth: 0,
            source_dir,
            script_args: Vec::new(),
            native_libraries: Vec::new(),
            native_functions: HashMap::new(),
            imported_scripts: HashSet::new(),
            max_iterations: None,
        }
    }
    fn truth(v: &Value) -> bool {
        match v {
            Value::Bool(b) => *b,
            Value::Nil => false,
            Value::Num(n) => *n != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::Array(a) => !a.borrow().is_empty(),
            Value::Dict(d) => !d.borrow().is_empty(),
        }
    }
    fn eval(&mut self, e: &Expr) -> Result<Value, String> {
        match e {
            Expr::Val(v) => Ok(v.clone()),
            Expr::Var(n) => self
                .vars
                .get(n)
                .cloned()
                .ok_or(format!("Variável '{n}' não definida")),
            Expr::Unary(op, x) => {
                let v = self.eval(x)?;
                match op {
                    Tok::Minus => {
                        if let Value::Num(n) = v {
                            Ok(Value::Num(-n))
                        } else {
                            Err("Operador '-' exige número".into())
                        }
                    }
                    Tok::Bang => Ok(Value::Bool(!Self::truth(&v))),
                    _ => unreachable!(),
                }
            }
            Expr::Binary(a, op, b) => {
                let x = self.eval(a)?;
                // Operadores lógicos fazem curto-circuito.
                if *op == Tok::And && !Self::truth(&x) {
                    return Ok(Value::Bool(false));
                }
                if *op == Tok::Or && Self::truth(&x) {
                    return Ok(Value::Bool(true));
                }
                let y = self.eval(b)?;
                match op {
                    Tok::And => Ok(Value::Bool(Self::truth(&x) && Self::truth(&y))),
                    Tok::Or => Ok(Value::Bool(Self::truth(&x) || Self::truth(&y))),
                    Tok::Plus => match (&x, &y) {
                        (Value::Num(a), Value::Num(b)) => Ok(Value::Num(a + b)),
                        (Value::Str(a), _) => Ok(Value::Str(format!("{a}{y}"))),
                        (_, Value::Str(b)) => Ok(Value::Str(format!("{x}{b}"))),
                        _ => Err("'+' exige números ou uma string".into()),
                    },
                    Tok::Minus | Tok::Star | Tok::Slash | Tok::Percent => {
                        let (a, b) = match (&x, &y) {
                            (Value::Num(a), Value::Num(b)) => (*a, *b),
                            _ => return Err("Operação matemática exige números".into()),
                        };
                        if matches!(op, Tok::Slash | Tok::Percent) && b == 0.0 {
                            return Err("Divisão por zero".into());
                        }
                        Ok(Value::Num(match op {
                            Tok::Minus => a - b,
                            Tok::Star => a * b,
                            Tok::Slash => a / b,
                            _ => a % b,
                        }))
                    }
                    Tok::EqEq => Ok(Value::Bool(x == y)),
                    Tok::BangEq => Ok(Value::Bool(x != y)),
                    Tok::Lt | Tok::Lte | Tok::Gt | Tok::Gte => {
                        let r = match (&x, &y) {
                            (Value::Num(a), Value::Num(b)) => match op {
                                Tok::Lt => a < b,
                                Tok::Lte => a <= b,
                                Tok::Gt => a > b,
                                _ => a >= b,
                            },
                            (Value::Str(a), Value::Str(b)) => match op {
                                Tok::Lt => a < b,
                                Tok::Lte => a <= b,
                                Tok::Gt => a > b,
                                _ => a >= b,
                            },
                            _ => return Err("Comparação exige dois números ou duas strings".into()),
                        };
                        Ok(Value::Bool(r))
                    }
                    _ => unreachable!(),
                }
            }
            Expr::Array(items) => Ok(Value::Array(Rc::new(RefCell::new(items.iter().map(|x|self.eval(x)).collect::<Result<Vec<_>,_>>()?)))),
            Expr::Dict(items) => { let mut d=HashMap::new(); for (k,v) in items { let key=self.eval(k)?.to_string(); let val=self.eval(v)?; d.insert(key,val); } Ok(Value::Dict(Rc::new(RefCell::new(d)))) }
            Expr::Index(target,index) => { let target=self.eval(target)?; let index=self.eval(index)?; match (target,index) { (Value::Array(a),Value::Num(n)) if n>=0.0 && n.fract()==0.0 => a.borrow().get(n as usize).cloned().ok_or("Índice de array fora dos limites".into()), (Value::Dict(d),k) => d.borrow().get(&k.to_string()).cloned().ok_or(format!("Chave '{}' não encontrada",k)), (Value::Str(s),Value::Num(n)) if n>=0.0 && n.fract()==0.0 => s.chars().nth(n as usize).map(|c|Value::Str(c.to_string())).ok_or("Índice de string fora dos limites".into()), _=>Err("Índice inválido para este valor".into()) } }
            Expr::Call(n, args) => {
                if is_builtin(n) {
                    let values: Vec<Value> = args
                        .iter()
                        .map(|a| self.eval(a))
                        .collect::<Result<_, _>>()?;
                    return call_builtin(n, values);
                }
                if let Some(native) = self.native_functions.get(n).copied() {
                    let values: Vec<Value> = args.iter().map(|a| self.eval(a)).collect::<Result<_, _>>()?;
                    let mut arena = AbiArena::default();
                    let mut abi_args = Vec::with_capacity(values.len());
                    for value in &values {
                        abi_args.push(arena.value(value, native.abi, 0).map_err(|e| format!("{n}(): {e}"))?);
                    }
                    let result = unsafe { (native.callback)(abi_args.as_ptr(), abi_args.len(), native.user_data) };
                    return value_from_abi(result, native.abi).map_err(|e| format!("{n}(): {e}"));
                }
                if n == "args" {
                    if !args.is_empty() {
                        return Err("args() não recebe argumentos".into());
                    }
                    let values = self.script_args.iter().cloned().map(Value::Str).collect();
                    return Ok(Value::Array(Rc::new(RefCell::new(values))));
                }
                if n == "input" {
                    let prompt = if args.is_empty() {
                        String::new()
                    } else {
                        self.eval(&args[0])?.to_string()
                    };
                    print!("{prompt}");
                    io::stdout().flush().ok();
                    let mut s = String::new();
                    io::stdin().read_line(&mut s).map_err(|e| e.to_string())?;
                    return Ok(Value::Str(s.trim_end().to_string()));
                }
                let (params, body) = self
                    .funcs
                    .get(n)
                    .cloned()
                    .ok_or(format!("Função '{n}' não definida"))?;
                if params.len() != args.len() {
                    return Err(format!("Função '{n}' espera {} argumentos", params.len()));
                }
                if self.depth > 128 {
                    return Err("Limite de recursão excedido".into());
                }
                let values: Vec<Value> = args
                    .iter()
                    .map(|a| self.eval(a))
                    .collect::<Result<_, _>>()?;
                let old = self.vars.clone();
                for (p, v) in params.iter().zip(values) {
                    self.vars.insert(p.clone(), v);
                }
                self.depth += 1;
                let result = self.exec(&body);
                self.depth -= 1;
                self.vars = old;
                match result? {
                    Flow::Return(v) => Ok(v),
                    Flow::Normal => Ok(Value::Nil),
                    Flow::Break => Err("'break' fora de um loop".into()),
                    Flow::Continue => Err("'continue' fora de um loop".into()),
                }
            }
        }
    }
    fn exec(&mut self, ss: &[Stmt]) -> Result<Flow, String> {
        for s in ss {
            match s {
                Stmt::Let(n, e) => {
                    let v = self.eval(e)?;
                    self.vars.insert(n.clone(), v);
                }
                Stmt::Assign(n, e) => {
                    if !self.vars.contains_key(n) {
                        return Err(format!("Variável '{n}' não definida"));
                    }
                    let v = self.eval(e)?;
                    self.vars.insert(n.clone(), v);
                }
                Stmt::SetIndex(n, index, value) => {
                    let target=self.vars.get(n).cloned().ok_or(format!("Variável '{n}' não definida"))?;
                    let key=self.eval(index)?; let value=self.eval(value)?;
                    match (target,key) {
                        (Value::Array(a),Value::Num(i)) if i>=0.0 && i.fract()==0.0 => { let mut a=a.borrow_mut(); let slot=a.get_mut(i as usize).ok_or("Índice de array fora dos limites")?; *slot=value; }
                        (Value::Dict(d),k) => { d.borrow_mut().insert(k.to_string(),value); }
                        _ => return Err("Atribuição por índice inválida".into()),
                    }
                }
                Stmt::Print(e) => println!("{}", self.eval(e)?),
                Stmt::Expr(e) => {
                    self.eval(e)?;
                }
                Stmt::If(c, a, b) => {
                    if Self::truth(&self.eval(c)?) {
                        match self.exec(a)? { Flow::Normal => {}, flow => return Ok(flow) }
                    } else {
                        match self.exec(b)? { Flow::Normal => {}, flow => return Ok(flow) }
                    }
                }
                Stmt::While(c, b) => {
                    let mut count = 0usize;
                    while Self::truth(&self.eval(c)?) {
                        if self.max_iterations.is_some_and(|limit| count >= limit) {
                            return Err(format!("Loop excedeu o limite configurado de {} iterações", self.max_iterations.unwrap()));
                        }
                        match self.exec(b)? {
                            Flow::Return(v) => return Ok(Flow::Return(v)),
                            Flow::Break => break,
                            Flow::Continue => {
                                count += 1;
                                continue;
                            }
                            Flow::Normal => {}
                        }
                        count += 1;
                    }
                }
                Stmt::For(name, collection, body) => {
                    let values=match self.eval(collection)? {
                        Value::Array(a)=>a.borrow().clone(),
                        Value::Str(s)=>s.chars().map(|c|Value::Str(c.to_string())).collect(),
                        _=>return Err("for: a coleção deve ser um array ou string".into()),
                    };
                    let previous=self.vars.get(name).cloned();
                    let mut pending_return = None;
                    for (count,value) in values.into_iter().enumerate() {
                        if self.max_iterations.is_some_and(|limit| count >= limit) {
                            return Err(format!("Loop excedeu o limite configurado de {} iterações", self.max_iterations.unwrap()));
                        }
                        self.vars.insert(name.clone(),value);
                        match self.exec(body)? {
                            Flow::Return(result) => { pending_return = Some(result); break; }
                            Flow::Break => break,
                            Flow::Continue | Flow::Normal => {}
                        }
                    }
                    if let Some(old)=previous {self.vars.insert(name.clone(),old);} else {self.vars.remove(name);}
                    if let Some(result)=pending_return { return Ok(Flow::Return(result)); }
                }
                Stmt::Import(name) => {
                    // Primeiro procura um módulo Basic Script (.bs), relativo ao arquivo
                    // que está fazendo o import. Se não existir, tenta uma biblioteca nativa.
                    let requested = Path::new(name);
                    let mut script_path = self.source_dir.join(requested);
                    if script_path.extension().is_none() {
                        script_path.set_extension("bs");
                    }
                    if script_path.is_file() {
                        let script_path = fs::canonicalize(&script_path)
                            .map_err(|e| format!("import {name}: não foi possível resolver o caminho: {e}"))?;
                        if self.imported_scripts.insert(script_path.clone()) {
                            let source = fs::read_to_string(&script_path)
                                .map_err(|e| format!("import {}: {e}", script_path.display()))?;
                            let ast = parse_source(&source)
                                .map_err(|e| format!("import {}: {e}", script_path.display()))?;
                            let previous_dir = std::mem::replace(
                                &mut self.source_dir,
                                script_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf(),
                            );
                            let imported_result = self.exec(&ast);
                            self.source_dir = previous_dir;
                            match imported_result.map_err(|e| format!("import {}: {e}", script_path.display()))? {
                                Flow::Normal => {},
                                Flow::Return(_) => return Err(format!("import {}: 'return' fora de função", script_path.display())),
                                Flow::Break => return Err(format!("import {}: 'break' fora de loop", script_path.display())),
                                Flow::Continue => return Err(format!("import {}: 'continue' fora de loop", script_path.display())),
                            }
                        }
                        continue;
                    }

                    let path = native_library_path(name, &self.source_dir);
                    if !path.is_file() {
                        return Err(format!("módulo '{name}' não encontrado. Procurado arquivo .bs em '{}' e biblioteca nativa em '{}'", self.source_dir.display(), path.display()));
                    }
                    if self.native_libraries.iter().any(|lib| lib.path == path) {
                        continue;
                    }
                    let library = NativeLibrary::load(&path)
                        .map_err(|e| format!("import {name}: {e}"))?;
                    library.initialize(&mut self.native_functions)
                        .map_err(|e| format!("import {name}: {e}"))?;
                    self.native_libraries.push(library);
                }
                Stmt::Fn(n, p, b) => {
                    self.funcs.insert(n.clone(), (p.clone(), b.clone()));
                }
                Stmt::Return(e) => return Ok(Flow::Return(self.eval(e)?)),
                Stmt::Break => return Ok(Flow::Break),
                Stmt::Continue => return Ok(Flow::Continue),
            }
        }
        Ok(Flow::Normal)
    }
}

fn run(src: &str, source_path: &Path, script_args: Vec<String>, max_iterations: Option<usize>) -> Result<(), String> {
    let tokens = resolve_aliases(lex(src)?)?;
    let mut p = Parser::new(tokens);
    let ast = p.program()?;
    let source_dir = source_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
    let mut vm = Interpreter::new(source_dir);
    vm.script_args = script_args;
    vm.max_iterations = max_iterations;
    match vm.exec(&ast)? {
        Flow::Normal => Ok(()),
        Flow::Return(_) => Err("'return' fora de uma função".into()),
        Flow::Break => Err("'break' fora de um loop".into()),
        Flow::Continue => Err("'continue' fora de um loop".into()),
    }
}
fn collect_imports(stmts: &[Stmt], out: &mut Vec<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Import(name) => {
                if !out.contains(name) { out.push(name.clone()); }
            }
            Stmt::If(_, yes, no) => {
                collect_imports(yes, out);
                collect_imports(no, out);
            }
            Stmt::While(_, body) | Stmt::For(_, _, body) | Stmt::Fn(_, _, body) => {
                collect_imports(body, out);
            }
            _ => {}
        }
    }
}

fn parse_source(src: &str) -> Result<Vec<Stmt>, String> {
    let tokens = resolve_aliases(lex(src)?)?;
    Parser::new(tokens).program()
}

fn bundle(source: &Path, destination: Option<&Path>) -> Result<PathBuf, String> {
    let source = fs::canonicalize(source)
        .map_err(|e| format!("Não foi possível localizar '{}': {e}", source.display()))?;
    if !source.is_file() {
        return Err(format!("'{}' não é um arquivo", source.display()));
    }
    let source_text = fs::read_to_string(&source)
        .map_err(|e| format!("Não foi possível ler '{}': {e}", source.display()))?;
    let ast = parse_source(&source_text)?;
    let mut imports = Vec::new();
    collect_imports(&ast, &mut imports);

    let stem = source.file_stem().and_then(|s| s.to_str())
        .ok_or_else(|| "Nome de arquivo inválido".to_string())?;
    let output_dir = destination.map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(format!("{stem}-bundle")));
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Não foi possível criar '{}': {e}", output_dir.display()))?;

    let executable = env::current_exe()
        .map_err(|e| format!("Não foi possível localizar o executável bs: {e}"))?;
    #[cfg(target_os = "windows")]
    let executable_name = format!("{stem}.exe");
    #[cfg(not(target_os = "windows"))]
    let executable_name = stem.to_string();
    let bundled_executable = output_dir.join(&executable_name);
    fs::copy(&executable, &bundled_executable)
        .map_err(|e| format!("Falha ao copiar o runtime: {e}"))?;

    let bundled_source = output_dir.join(format!("{stem}.bs"));
    fs::copy(&source, &bundled_source)
        .map_err(|e| format!("Falha ao copiar o código-fonte: {e}"))?;

    let source_dir = source.parent().unwrap_or_else(|| Path::new("."));
    for module in imports {
        let library = native_library_path(&module, source_dir);
        if !library.is_file() {
            return Err(format!("Não foi possível empacotar o módulo '{module}': biblioteca não encontrada em '{}'", library.display()));
        }
        let file_name = library.file_name()
            .ok_or_else(|| format!("Caminho inválido para a biblioteca '{}'", module))?;
        fs::copy(&library, output_dir.join(file_name))
            .map_err(|e| format!("Falha ao copiar a biblioteca '{}': {e}", module))?;
    }

    println!("Bundle gerado em: {}", output_dir.display());
    println!("Executável: {}", bundled_executable.display());
    println!("Execute o arquivo acima para iniciar o programa.");
    Ok(output_dir)
}

fn main() {
    let raw_args: Vec<String> = env::args().collect();
    let mut max_iterations = env::var("BS_MAX_ITERATIONS").ok().and_then(|v| v.parse::<usize>().ok()).filter(|v| *v > 0);
    let mut args = vec![raw_args[0].clone()];
    let mut i = 1;
    while i < raw_args.len() {
        if raw_args[i] == "--max-iterations" {
            if i + 1 >= raw_args.len() {
                eprintln!("Uso: bs [--max-iterations N] <arquivo.bs> [argumentos...]");
                process::exit(2);
            }
            match raw_args[i + 1].parse::<usize>() {
                Ok(0) => max_iterations = None,
                Ok(value) => max_iterations = Some(value),
                Err(_) => { eprintln!("Valor inválido para --max-iterations: {}", raw_args[i + 1]); process::exit(2); }
            }
            i += 2;
        } else {
            args.push(raw_args[i].clone());
            i += 1;
        }
    }
    let is_bundle = env::current_exe().is_ok_and(|exe| {
        exe.file_stem().is_some_and(|stem| stem != "bs") && exe.with_extension("bs").is_file()
    });
    if !is_bundle && args.get(1).map(String::as_str) == Some("bundle") {
        if args.len() < 3 || args.len() > 4 {
            eprintln!("Uso: bs bundle <arquivo.bs> [diretório-de-saída]");
            process::exit(2);
        }
        if let Err(error) = bundle(Path::new(&args[2]), args.get(3).map(Path::new)) {
            eprintln!("Erro ao gerar bundle: {error}");
            process::exit(1);
        }
        return;
    }

    // Um bundle tem um .bs com o mesmo nome do executável, ao lado dele.
    let adjacent_source = env::current_exe().ok().and_then(|executable| {
        let stem = executable.file_stem()?.to_str()?.to_string();
        let source = executable.with_file_name(format!("{stem}.bs"));
        // O `bs` instalado continua recebendo o script como argumento.
        (source.is_file() && (stem != "bs" || args.len() == 1)).then_some(source)
    });
    // No bundle, tudo depois do executável é do script; no `bs`, tudo depois do .bs.
    let (path, script_args) = if let Some(source) = adjacent_source {
        (source, args[1..].to_vec())
    } else if args.len() >= 2 {
        (PathBuf::from(&args[1]), args[2..].to_vec())
    } else {
        eprintln!("Basic Script 1.6.0\nUso: bs [--max-iterations N] <arquivo.bs> [argumentos...]\n     bs bundle <arquivo.bs> [diretório-de-saída]\nN=0 desativa o limite; padrão: ilimitado. Também aceita BS_MAX_ITERATIONS.");
        process::exit(2);
    };

    let src = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Não foi possível abrir '{}': {e}", path.display());
            process::exit(1)
        }
    };
    if let Err(e) = run(&src, &path, script_args, max_iterations) {
        eprintln!("Erro: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn collections_can_span_several_lines() {
        let src = "let a = [\n 1, // um\n 2,\n]\nlet d = {\n x: a,\n y: len(\n a\n ),\n}\nprint(d)\n";
        assert!(super::parse_source(src).is_ok());
    }

    #[test]
    fn abi_round_trips_nested_collections() {
        use super::*;
        let inner = Value::Array(Rc::new(RefCell::new(vec![Value::Num(1.0), Value::Str("é".into()), Value::Nil])));
        let dict = Value::Dict(Rc::new(RefCell::new(HashMap::from([
            ("a".to_string(), inner),
            ("b".to_string(), Value::Bool(true)),
        ]))));
        let mut arena = AbiArena::default();
        let abi = arena.value(&dict, 2, 0).unwrap();
        assert_eq!(value_from_abi(abi, 2).unwrap(), dict);
        assert!(arena.value(&dict, 1, 0).is_err());
    }

    #[test]
    fn abi_rejects_self_referencing_list() {
        use super::*;
        let list = Rc::new(RefCell::new(Vec::new()));
        list.borrow_mut().push(Value::Array(list.clone()));
        assert!(AbiArena::default().value(&Value::Array(list.clone()), 2, 0).is_err());
        list.borrow_mut().clear();
    }

    use super::*;

    fn parse_program(source: &str) -> Result<Vec<Stmt>, String> {
        let tokens = resolve_aliases(lex(source)?)?;
        Parser::new(tokens).program()
    }

    #[test]
    fn bundle_collects_native_imports() {
        let ast = parse_program("import mathlib\\nif true start\\n import graphics\\nend\\n").unwrap();
        let mut imports = Vec::new();
        collect_imports(&ast, &mut imports);
        assert_eq!(imports, vec!["mathlib".to_string(), "graphics".to_string()]);
    }

    #[test]
    fn import_statement_parses_module_name() {
        let ast = parse_program("import mathlib\n").unwrap();
        assert!(matches!(&ast[0], Stmt::Import(name) if name == "mathlib"));
    }


    #[test]
    fn import_accepts_bs_path_string() {
        let ast = parse_program("import \"libs/math.bs\"\n").unwrap();
        assert!(matches!(&ast[0], Stmt::Import(name) if name == "libs/math.bs"));
    }

    #[test]
    fn not_keyword_parses_as_logical_negation() {
        let ast = parse_program("let x = not false\nlet y = not (1 > 2)\n").unwrap();
        assert_eq!(ast.len(), 2);
    }

    #[test]
    fn native_library_path_uses_platform_extension() {
        let path = native_library_path("mathlib", Path::new("/tmp/project"));
        #[cfg(target_os = "windows")]
        assert_eq!(path, Path::new("/tmp/project/mathlib.dll"));
        #[cfg(target_os = "macos")]
        assert_eq!(path, Path::new("/tmp/project/mathlib.dylib"));
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        assert_eq!(path, Path::new("/tmp/project/mathlib.so"));
    }

    #[test]
    fn else_if_chain_accepts_one_end_on_same_line() {

        let ast = parse_program(
            "if x start\n print(1)\nelse if y start\n print(2)\nelse start\n print(3)\nend\n",
        );
        assert!(ast.is_ok(), "{ast:?}");
    }

    #[test]
    fn else_if_chain_accepts_else_and_if_on_separate_lines() {
        let ast = parse_program(
            "if x start\n print(1)\nelse\nif y start\n print(2)\nelse\n print(3)\nend\n",
        );
        assert!(ast.is_ok(), "{ast:?}");
    }

    #[test]
    fn else_if_chain_supports_multiple_branches_with_one_end() {
        let ast = parse_program("if a start\n print(1)\nelse if b start\n print(2)\nelse if c start\n print(3)\nelse start\n print(4)\nend\n");
        assert!(ast.is_ok(), "{ast:?}");
    }

    #[test]
    fn nested_if_blocks_keep_independent_end_markers() {
        let ast = parse_program(
            "if outer start\n if inner start\n  print(1)\n end\nelse start\n print(2)\nend\n",
        );
        assert!(ast.is_ok(), "{ast:?}");
    }

    #[test]
    fn native_len_counts_unicode_characters() {
        assert_eq!(
            call_builtin("len", vec![Value::Str("ação".into())]).unwrap(),
            Value::Num(4.0)
        );
    }

    #[test]
    fn native_conversions_work() {
        assert_eq!(
            call_builtin("int", vec![Value::Str("42".into())]).unwrap(),
            Value::Num(42.0)
        );
        assert_eq!(
            call_builtin("float", vec![Value::Str("2.5".into())]).unwrap(),
            Value::Num(2.5)
        );
        assert_eq!(
            call_builtin("bool", vec![Value::Num(0.0)]).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            call_builtin("str", vec![Value::Bool(true)]).unwrap(),
            Value::Str("true".into())
        );
    }

    #[test]
    fn native_math_and_strings_work() {
        assert_eq!(
            call_builtin("abs", vec![Value::Num(-9.0)]).unwrap(),
            Value::Num(9.0)
        );
        assert_eq!(
            call_builtin("round", vec![Value::Num(3.6)]).unwrap(),
            Value::Num(4.0)
        );
        assert_eq!(
            call_builtin(
                "min",
                vec![Value::Num(8.0), Value::Num(2.0), Value::Num(5.0)]
            )
            .unwrap(),
            Value::Num(2.0)
        );
        assert_eq!(
            call_builtin(
                "max",
                vec![Value::Num(8.0), Value::Num(2.0), Value::Num(5.0)]
            )
            .unwrap(),
            Value::Num(8.0)
        );
        assert_eq!(
            call_builtin("sqrt", vec![Value::Num(81.0)]).unwrap(),
            Value::Num(9.0)
        );
        assert_eq!(
            call_builtin("upper", vec![Value::Str("Basic".into())]).unwrap(),
            Value::Str("BASIC".into())
        );
        assert_eq!(
            call_builtin("lower", vec![Value::Str("BASIC".into())]).unwrap(),
            Value::Str("basic".into())
        );
        assert_eq!(
            call_builtin("type", vec![Value::Nil]).unwrap(),
            Value::Str("nil".into())
        );
    }

    #[test]
    fn native_functions_report_invalid_arguments() {
        assert!(call_builtin("sqrt", vec![Value::Num(-1.0)]).is_err());
        assert!(call_builtin("len", vec![Value::Num(10.0)]).is_err());
        assert!(call_builtin("max", vec![Value::Num(1.0)]).is_err());
    }

    #[test]
    fn arrays_support_indexing_and_mutating_builtins() {
        let mut vm=Interpreter::new(PathBuf::from("."));
        let ast=parse_program("let a = [1, 2]\npush(a, 3)\na[0] = 9\nlet last = pop(a)\n").unwrap();
        vm.exec(&ast).unwrap();
        assert_eq!(vm.vars.get("a").unwrap().to_string(), "[9, 2]");
        assert_eq!(vm.vars.get("last").unwrap(), &Value::Num(3.0));
    }

    #[test]
    fn dictionaries_support_lookup_and_collection_helpers() {
        let mut vm=Interpreter::new(PathBuf::from("."));
        let ast=parse_program("let d = {nome: \"Ada\", idade: 37}\nlet nome = d[\"nome\"]\nlet existe = has_key(d, \"idade\")\nlet ks = keys(d)\ndelete(d, \"idade\")\n").unwrap();
        vm.exec(&ast).unwrap();
        assert_eq!(vm.vars.get("nome").unwrap(), &Value::Str("Ada".into()));
        assert_eq!(vm.vars.get("existe").unwrap(), &Value::Bool(true));
        assert_eq!(vm.vars.get("d").unwrap().to_string(), "{nome: Ada}");
    }

    #[test]
    fn split_and_join_round_trip_strings() {
        let parts=call_builtin("split",vec![Value::Str("a,b,c".into()),Value::Str(",".into())]).unwrap();
        assert_eq!(call_builtin("join",vec![parts,Value::Str("-".into())]).unwrap(),Value::Str("a-b-c".into()));
    }


    #[test]
    fn for_iterates_over_keys_array() {
        let mut vm=Interpreter::new(PathBuf::from("."));
        let ast=parse_program("let d = {a: 1, b: 2}\nlet saida = \"\"\nfor k in keys(d) start\n saida = saida + k\nend\n").unwrap();
        vm.exec(&ast).unwrap();
        let result=vm.vars.get("saida").unwrap().to_string();
        assert_eq!(result.len(),2);
        assert!(result.contains('a') && result.contains('b'));
    }

}