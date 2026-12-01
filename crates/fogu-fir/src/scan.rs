//! Walks over the AST that the lowering needs before it emits anything:
//! free names of a function, names a statement assigns, whether a loop has a
//! `break` of its own, whether a statement calls anything but a native.
//! One walker, events in source order.

use fogu_core::runtime::ast::{Expr, MatchArm, Pattern, Stmt};

pub enum Ev<'a> {
    Use(&'a str),
    Assign(&'a str),
    Decl(&'a str),
    EnterScope,
    ExitScope,
    EnterFn(&'a [String]),
    ExitFn,
    EnterLoop,
    ExitLoop,
    Break,
    /// a call: its callee
    Call(&'a Expr),
    Defer,
}

pub fn stmts<'a>(list: &'a [Stmt], f: &mut dyn FnMut(Ev<'a>)) {
    for s in list {
        stmt(s, f);
    }
}

pub fn stmt<'a>(s: &'a Stmt, f: &mut dyn FnMut(Ev<'a>)) {
    match s {
        Stmt::Let { name, init, .. } => {
            expr(init, f);
            f(Ev::Decl(name));
        }
        Stmt::LetList { names, init, .. } => {
            expr(init, f);
            for n in names {
                f(Ev::Decl(n));
            }
        }
        Stmt::Expr(e) => expr(e, f),
        Stmt::Block(b) => {
            f(Ev::EnterScope);
            stmts(b, f);
            f(Ev::ExitScope);
        }
        Stmt::If { cond, then_branch, else_branch } => {
            expr(cond, f);
            scoped(then_branch, f);
            if let Some(e) = else_branch {
                scoped(e, f);
            }
        }
        Stmt::While { cond, body, .. } => {
            f(Ev::EnterLoop);
            expr(cond, f);
            scoped(body, f);
            f(Ev::ExitLoop);
        }
        Stmt::For { var, var2, iter, body, .. } => {
            expr(iter, f);
            f(Ev::EnterLoop);
            f(Ev::EnterScope);
            f(Ev::Decl(var));
            if let Some(v) = var2 {
                f(Ev::Decl(v));
            }
            scoped(body, f);
            f(Ev::ExitScope);
            f(Ev::ExitLoop);
        }
        Stmt::Break => f(Ev::Break),
        Stmt::Return(Some(e)) => expr(e, f),
        Stmt::FnDecl { name, params, body } => {
            f(Ev::Decl(name));
            f(Ev::EnterFn(params));
            stmts(body, f);
            f(Ev::ExitFn);
        }
        Stmt::Defer(e) => {
            f(Ev::Defer);
            expr(e, f);
        }
        Stmt::Deferring(b) => stmts(b, f),
        Stmt::MatchStmt { subject, arms } => {
            expr(subject, f);
            match_arms(arms, f);
        }
        Stmt::SendStmt { chan, value } => {
            expr(chan, f);
            expr(value, f);
        }
        _ => {}
    }
}

/// The arms of a `match`: each one a scope, with the name its pattern binds.
fn match_arms<'a>(arms: &'a [MatchArm], f: &mut dyn FnMut(Ev<'a>)) {
    fn pattern<'a>(p: &'a Pattern, f: &mut dyn FnMut(Ev<'a>)) {
        match p {
            Pattern::Wildcard => {}
            Pattern::Literal(e) => expr(e, f),
            Pattern::Ident(name) => f(Ev::Decl(name)),
            Pattern::IdentBind { name, guard } => {
                f(Ev::Decl(name));
                if let Some(g) = guard {
                    expr(g, f);
                }
            }
            Pattern::Or(ps) => ps.iter().for_each(|x| pattern(x, f)),
        }
    }
    for a in arms {
        f(Ev::EnterScope);
        pattern(&a.pattern, f);
        expr(&a.body, f);
        f(Ev::ExitScope);
    }
}

fn scoped<'a>(s: &'a Stmt, f: &mut dyn FnMut(Ev<'a>)) {
    f(Ev::EnterScope);
    match s {
        Stmt::Block(b) => stmts(b, f),
        other => stmt(other, f),
    }
    f(Ev::ExitScope);
}

pub fn expr<'a>(e: &'a Expr, f: &mut dyn FnMut(Ev<'a>)) {
    match e {
        Expr::Ident(n) => f(Ev::Use(n.as_str())),
        Expr::List(es) | Expr::Tuple(es) | Expr::Template(es) => es.iter().for_each(|x| expr(x, f)),
        Expr::Map(kv) => kv.iter().for_each(|(_, x)| expr(x, f)),
        Expr::Unary { right, .. } => expr(right, f),
        Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
            expr(left, f);
            expr(right, f);
        }
        Expr::Range { start, end } => {
            expr(start, f);
            expr(end, f);
        }
        Expr::Index { target, index } => {
            expr(target, f);
            expr(index, f);
        }
        Expr::Access { target, .. } | Expr::OptAccess { target, .. } => expr(target, f),
        Expr::OptChain(x) | Expr::DynImport(x) => expr(x, f),
        Expr::Call { callee, args } => {
            f(Ev::Call(callee));
            expr(callee, f);
            args.iter().for_each(|x| expr(x, f));
        }
        Expr::Assign { target, value, .. } => {
            expr(value, f);
            match &**target {
                Expr::Ident(n) => f(Ev::Assign(n.as_str())),
                other => expr(other, f),
            }
        }
        Expr::New { args, .. } => args.iter().for_each(|x| expr(x, f)),
        Expr::Fn { params, body } => {
            f(Ev::EnterFn(params));
            stmts(body, f);
            f(Ev::ExitFn);
        }
        Expr::Fg { call } => expr(call, f),
        Expr::Chan { buffer } => {
            if let Some(b) = buffer {
                expr(b, f)
            }
        }
        Expr::Recv { chan } => expr(chan, f),
        Expr::Match { subject, arms } => {
            expr(subject, f);
            match_arms(arms, f);
        }
        Expr::Try { expr: x } => expr(x, f),
        Expr::Block { body, value } => {
            f(Ev::EnterScope);
            stmts(body, f);
            expr(value, f);
            f(Ev::ExitScope);
        }
        _ => {}
    }
}

/// The names a function uses or assigns that it does not declare (in order of
/// first appearance), and those of them it assigns.
pub fn free_names(params: &[String], body: &[Stmt]) -> (Vec<String>, Vec<String>) {
    let mut scopes: Vec<Vec<&str>> = vec![params.iter().map(|p| p.as_str()).collect()];
    let (mut free, mut assigned): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    stmts(body, &mut |ev| match ev {
        Ev::Decl(n) => scopes.last_mut().unwrap().push(n),
        Ev::EnterScope => scopes.push(Vec::new()),
        Ev::EnterFn(ps) => scopes.push(ps.iter().map(|p| p.as_str()).collect()),
        Ev::ExitScope | Ev::ExitFn => {
            scopes.pop();
        }
        Ev::Use(n) | Ev::Assign(n) => {
            if !scopes.iter().any(|s| s.contains(&n)) {
                if !free.iter().any(|x| x == n) {
                    free.push(n.to_string());
                }
                if matches!(ev, Ev::Assign(_)) && !assigned.iter().any(|x| x == n) {
                    assigned.push(n.to_string());
                }
            }
        }
        _ => {}
    });
    (free, assigned)
}

/// Every name assigned anywhere in the statements (nested functions included).
pub fn assigned_names(list: &[Stmt]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    stmts(list, &mut |ev| {
        if let Ev::Assign(n) = ev {
            if !out.iter().any(|x| x == n) {
                out.push(n.to_string());
            }
        }
    });
    out
}

/// The names the functions nested in these statements take from outside.
pub fn captured_names(list: &[Stmt]) -> Vec<String> {
    let mut bodies: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for s in list {
        fn_bodies_stmt(s, &mut bodies);
    }
    let mut out: Vec<String> = Vec::new();
    for (free, _) in bodies {
        for n in free {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

fn fn_bodies_stmt(s: &Stmt, out: &mut Vec<(Vec<String>, Vec<String>)>) {
    match s {
        Stmt::FnDecl { params, body, .. } => out.push(free_names(params, body)),
        Stmt::Let { init, .. } | Stmt::LetList { init, .. } => fn_bodies_expr(init, out),
        Stmt::Expr(e) | Stmt::Defer(e) | Stmt::Return(Some(e)) => fn_bodies_expr(e, out),
        Stmt::Block(b) => b.iter().for_each(|x| fn_bodies_stmt(x, out)),
        Stmt::Deferring(b) => b.iter().for_each(|x| fn_bodies_stmt(x, out)),
        Stmt::If { cond, then_branch, else_branch } => {
            fn_bodies_expr(cond, out);
            fn_bodies_stmt(then_branch, out);
            if let Some(e) = else_branch {
                fn_bodies_stmt(e, out);
            }
        }
        Stmt::While { cond, body, .. } => {
            fn_bodies_expr(cond, out);
            fn_bodies_stmt(body, out);
        }
        Stmt::For { iter, body, .. } => {
            fn_bodies_expr(iter, out);
            fn_bodies_stmt(body, out);
        }
        Stmt::MatchStmt { subject, arms } => {
            fn_bodies_expr(subject, out);
            fn_bodies_arms(arms, out);
        }
        _ => {}
    }
}

fn fn_bodies_expr(e: &Expr, out: &mut Vec<(Vec<String>, Vec<String>)>) {
    match e {
        Expr::Fn { params, body } => out.push(free_names(params, body)),
        Expr::List(es) | Expr::Tuple(es) | Expr::Template(es) => es.iter().for_each(|x| fn_bodies_expr(x, out)),
        Expr::Unary { right, .. } => fn_bodies_expr(right, out),
        Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
            fn_bodies_expr(left, out);
            fn_bodies_expr(right, out);
        }
        Expr::Call { callee, args } => {
            fn_bodies_expr(callee, out);
            args.iter().for_each(|x| fn_bodies_expr(x, out));
        }
        Expr::Assign { target, value, .. } => {
            fn_bodies_expr(target, out);
            fn_bodies_expr(value, out);
        }
        Expr::Try { expr } => fn_bodies_expr(expr, out),
        Expr::Map(kv) => kv.iter().for_each(|(_, x)| fn_bodies_expr(x, out)),
        Expr::Index { target, index } => {
            fn_bodies_expr(target, out);
            fn_bodies_expr(index, out);
        }
        Expr::Access { target, .. } | Expr::OptAccess { target, .. } => fn_bodies_expr(target, out),
        Expr::Match { subject, arms } => {
            fn_bodies_expr(subject, out);
            fn_bodies_arms(arms, out);
        }
        Expr::Block { body, value } => {
            body.iter().for_each(|s| fn_bodies_stmt(s, out));
            fn_bodies_expr(value, out);
        }
        _ => {}
    }
}

fn fn_bodies_arms(arms: &[MatchArm], out: &mut Vec<(Vec<String>, Vec<String>)>) {
    fn pattern(p: &Pattern, out: &mut Vec<(Vec<String>, Vec<String>)>) {
        match p {
            Pattern::Literal(e) | Pattern::IdentBind { guard: Some(e), .. } => fn_bodies_expr(e, out),
            Pattern::Or(ps) => ps.iter().for_each(|x| pattern(x, out)),
            _ => {}
        }
    }
    for a in arms {
        pattern(&a.pattern, out);
        fn_bodies_expr(&a.body, out);
    }
}

/// Does the loop body leave the loop with a `break` of its own?
pub fn has_break(body: &Stmt) -> bool {
    let (mut depth, mut fns, mut found) = (0usize, 0usize, false);
    stmt(body, &mut |ev| match ev {
        Ev::EnterLoop => depth += 1,
        Ev::ExitLoop => depth -= 1,
        Ev::EnterFn(_) => fns += 1,
        Ev::ExitFn => fns -= 1,
        Ev::Break if depth == 0 && fns == 0 => found = true,
        _ => {}
    });
    found
}

/// Is the statement free of anything a loop unit cannot hold: calls other than
/// to the natives in `natives`, functions, `defer`?
pub fn simple_loop(s: &Stmt, is_native: &dyn Fn(&str) -> bool) -> bool {
    let mut ok = true;
    stmt(s, &mut |ev| match ev {
        Ev::Call(callee) => {
            if !matches!(callee, Expr::Ident(n) if is_native(n.as_str())) {
                ok = false;
            }
        }
        Ev::EnterFn(_) | Ev::Defer => ok = false,
        _ => {}
    });
    ok
}
