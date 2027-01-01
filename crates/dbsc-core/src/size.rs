//! Parsers recurse, and a stack overflow ends the process, so size is checked before any parse and the parse
//! itself runs on a thread with room to spare. The words come from the parser's own lexer (which does not
//! recurse), so that the count cannot disagree with what is parsed; the caller maps each token with [`Nest::of`].

/// What one token does to the nesting depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nest {
    Open,
    Close,
    Flat,
}

impl Nest {
    /// For a bracket or an unquoted word. A quoted name or a literal is always `Flat`.
    pub fn of(token: &str) -> Self {
        match token {
            "(" => Self::Open,
            ")" => Self::Close,
            word if word.eq_ignore_ascii_case("case") || word.eq_ignore_ascii_case("begin") => Self::Open,
            word if word.eq_ignore_ascii_case("end") => Self::Close,
            _ => Self::Flat,
        }
    }
}

/// `None` when the text is within the limits, else the plain reason. `tokens` yields every token but white space
/// and comments, and is only called for text within the length limit.
pub fn size_problem<'a, T: IntoIterator<Item = Nest>>(
    sql: &'a str,
    max_length: usize,
    max_tokens: usize,
    max_depth: usize,
    tokens: impl FnOnce(&'a str) -> T,
) -> Option<String> {
    // UTF-16 units, as the reference counted them.
    if sql.encode_utf16().count() > max_length {
        return Some(format!("The SQL is longer than {max_length} characters."));
    }
    let mut depth = 0i64;
    for (count, nest) in tokens(sql).into_iter().enumerate() {
        if count >= max_tokens {
            return Some(format!("The SQL has more than {max_tokens} words and signs."));
        }
        match nest {
            Nest::Open => depth += 1,
            Nest::Close => depth -= 1,
            Nest::Flat => {}
        }
        if depth > max_depth as i64 {
            return Some(format!("The SQL is nested more than {max_depth} levels deep."));
        }
    }
    None
}

const STACK_BYTES: usize = 64 * 1024 * 1024;

/// Runs `work` on a thread with a large stack. `Err` when it panicked or the thread could not start: refuse then.
/// Parse, walk, print and drop of a parsed tree all belong inside `work`.
pub fn on_deep_stack<T: Send>(work: impl FnOnce() -> T + Send) -> std::thread::Result<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, work)
            .map_err(|e| Box::new(e) as Box<dyn std::any::Any + Send>)?
            .join()
    })
}
