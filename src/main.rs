#![forbid(unsafe_code)]
//! sigmaos-make CLI — parse and inspect Makefiles.
//!
//! Commands:
//!   targets <file>            list targets (default first)
//!   show <file> <target>      show one target's deps + recipe
//!   vars <file>               list variables
//!   graph <file>              print dependency tree from default target

use make::{parse_makefile, MakeTarget, Makefile, TargetType};
use std::collections::BTreeSet;
use std::process::ExitCode;

fn load(path: &str) -> Result<Makefile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    parse_makefile(&text, path).map_err(|e| e.to_string())
}

fn target_line(t: &MakeTarget) -> String {
    let kind = match t.target_type {
        TargetType::Phony => "phony",
        TargetType::File => "file",
        TargetType::Pattern => "pattern",
    };
    format!(
        "{:<20} {:<7} deps=[{}] cmds={}",
        t.name,
        kind,
        t.dependencies.join(","),
        t.commands.len()
    )
}

fn print_tree(mf: &Makefile, name: &str, depth: usize, seen: &mut BTreeSet<String>) {
    let indent = "  ".repeat(depth);
    match mf.targets.get(name) {
        Some(t) => {
            println!("{indent}{}", target_line(t));
            if !seen.insert(name.to_string()) {
                println!("{indent}  (cycle)");
                return;
            }
            for dep in &t.dependencies {
                print_tree(mf, dep, depth + 1, seen);
            }
            seen.remove(name);
        }
        None => println!("{indent}{name} (external)"),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        eprintln!("usage: sigmaos-make <targets|show|vars|graph> <file> [target]");
        return ExitCode::from(2);
    };
    let Some(path) = args.get(1) else {
        eprintln!("usage: sigmaos-make {cmd} <file> [target]");
        return ExitCode::from(2);
    };
    let mf = match load(path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("make: {e}");
            return ExitCode::FAILURE;
        }
    };

    match cmd.as_str() {
        "targets" => {
            let default = mf.default_target.as_deref().unwrap_or("");
            for t in mf.targets.values() {
                let mark = if t.name == default { " *" } else { "" };
                println!("{}{mark}", target_line(t));
            }
            println!(
                "-- {} targets, {} vars, default={default}",
                mf.targets.len(),
                mf.variables.len()
            );
        }
        "show" => {
            let Some(name) = args.get(2) else {
                eprintln!("usage: sigmaos-make show <file> <target>");
                return ExitCode::from(2);
            };
            match mf.targets.get(name) {
                Some(t) => {
                    println!("{}", target_line(t));
                    for dep in &t.dependencies {
                        println!("  dep: {dep}");
                    }
                    for c in &t.commands {
                        println!("  $ {c}");
                    }
                }
                None => {
                    eprintln!("make: target not found: {name}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "vars" => {
            for v in mf.variables.values() {
                let ex = if v.exported { "export " } else { "" };
                println!("{ex}{} = {}", v.name, v.value);
            }
        }
        "graph" => {
            let root = args.get(2).cloned().or_else(|| mf.default_target.clone());
            let Some(root) = root else {
                eprintln!("make: no default target");
                return ExitCode::FAILURE;
            };
            print_tree(&mf, &root, 0, &mut BTreeSet::new());
        }
        other => {
            eprintln!("make: unknown command: {other}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
