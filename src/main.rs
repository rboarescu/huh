mod assemble;
mod breakdown;
mod candidates;
mod catalog;
mod cheats;
mod clipboard;
mod date;
mod decode;
mod doctor;
mod eval;
mod explain;
mod extract;
mod find;
mod guard;
mod hint;
mod knowledge;
mod launch;
mod learn;
mod lessons;
mod manpage;
mod matcher;
mod misses;
mod mode;
mod outputs;
mod pane;
mod pet;
mod pin;
mod platform;
mod practice;
mod prefs;
mod progress;
mod readers;
mod render;
mod risk;
mod risk_extra;
mod risk_kinds;
mod session;
mod setup;
mod shell;
mod slash;
mod sprite;
mod srs;
mod style;
mod sysinfo;
mod tips;
mod tools;
mod tui;
mod typewriter;
mod values;
mod welcome;

use anyhow::{Result, bail};
use assemble::Suggestion;
use candidates::Candidates;
use catalog::Command;
use clap::{Parser, Subcommand};
use matcher::LocalMatcher;
use std::path::PathBuf;
use std::time::Instant;
use style::{Role, paint};

#[derive(Parser)]
#[command(name = "huh", version, about = "Say what you want to do; get a terminal command back. Nothing is ever run.")]
struct Cli {
    #[command(subcommand)]
    action: Option<Action>,
    /// What you want to do, in plain language
    request: Vec<String>,
    /// Print ranked candidate scores and timing
    #[arg(long, global = true)]
    debug: bool,
    /// Folder holding the catalog *.toml files
    #[arg(long, global = true)]
    catalog: Option<PathBuf>,
    /// Do not offer names from the current folder as candidates
    #[arg(long)]
    no_cwd: bool,
    /// Never ask a y/n question; list uncertain flags as notes instead
    #[arg(long)]
    no_ask: bool,
    /// Hide the part-by-part explanation under the first suggestion
    #[arg(long)]
    brief: bool,
    /// Print only the first suggested command line (or exit 1 with no output)
    #[arg(long, hide = true)]
    first_line_only: bool,
    /// Copy the first suggested command line to the clipboard
    #[arg(long)]
    copy: bool,
    /// Expert mode: fewer beginner safeguards; warnings are still shown (also HUH_MODE=expert or mode = "expert" in ~/.config/huh/config.toml)
    #[arg(long, global = true)]
    expert: bool,
    /// Normal mode, overriding HUH_MODE and the config file
    #[arg(long, global = true)]
    normal: bool,
    /// Colour theme: babyblue (default), auto, omarchy, dark, light, nord, gruvbox, catppuccin or mono (also HUH_THEME or theme = "..." in the config file; see `huh themes`)
    #[arg(long, global = true, value_name = "NAME")]
    theme: Option<String>,
    /// When to use colour: auto (a terminal, no NO_COLOR, TERM not dumb), always or never
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: style::ColorChoice,
    /// Also offer commands that belong to another kind of system (e.g. apt on Arch)
    #[arg(long)]
    all_commands: bool,
    /// Run the companion pane directly in this terminal instead of opening a side pane
    #[arg(long, conflicts_with = "request")]
    here: bool,
    /// Starting companion pane mode (watch or lab)
    #[arg(long, conflicts_with = "request", value_name = "MODE")]
    mode: Option<String>,
    /// Watch noise level (all, new, errors)
    #[arg(long, conflicts_with = "request", value_name = "LEVEL")]
    noise: Option<String>,
    /// Hide the explanation of a program already explained in this companion session
    #[arg(long, conflicts_with = "request")]
    quiet: bool,
    /// Follow the recording of this terminal (e.g. /dev/pts/3) in this pane
    #[arg(long, conflicts_with = "request", value_name = "TTY")]
    tty: Option<String>,
    /// Follow whichever recorded terminal finishes a command most recently
    #[arg(long, conflicts_with_all = ["request", "tty"])]
    auto: bool,
    /// Print how the companion pane would be started without launching it (also HUH_DRY_RUN=1)
    #[arg(long, conflicts_with = "request")]
    dry_run: bool,
    /// The folder holding the recordings (set for a launched side pane)
    #[arg(long, hide = true, conflicts_with = "request")]
    dir: Option<PathBuf>,
    /// Keep the window open after an error until Enter is pressed (set for a launched side pane)
    #[arg(long, hide = true, conflicts_with = "request")]
    hold: bool,
    /// Follow exactly this recording (set for a launched side pane)
    #[arg(long, hide = true, conflicts_with = "request")]
    log: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Action {
    /// Score the test requests in a cases file against the local matcher
    #[command(hide = true)]
    Eval {
        #[arg(long, default_value = "evals/cases.toml")]
        cases: PathBuf,
        /// Score as if on these systems (comma separated). Unlike normal use,
        /// eval does not hide commands that are missing from this machine.
        #[arg(long, default_value = "arch,omarchy", value_delimiter = ',')]
        platform: Vec<String>,
    },
    /// Validate the catalog and list its commands
    Check,
    /// Show a sample of every colour theme
    Themes,
    /// Replay the welcome animation
    Welcome,
    /// Interactive guided setup for shell hooks, theme, companion pane, and Pebble
    Setup,
    /// Check on your #! terminal pet, rename it, switch species, or customize sprites
    Pet {
        /// Give your pet a new name (1-20 characters)
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        /// Switch to an unlocked species (penguin, cat, beaver, turtle, dolphin, bear, snake, bee, owl)
        #[arg(long, value_name = "SPECIES")]
        species: Option<String>,
        /// Set pet render style (auto, pixel, ascii, off)
        #[arg(long, value_name = "STYLE")]
        style: Option<String>,
        /// Export an editable 32x32 sprite TOML template for the active species
        #[arg(long)]
        customize: bool,
        /// Show collected shiny pebbles and the next milestone
        #[arg(long)]
        pebbles: bool,
    },
    /// Inspect or configure the opt-in local miss log
    Misses {
        /// Maximum number of top/recent entries to show
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Print raw JSONL lines instead of the summary
        #[arg(long)]
        raw: bool,
        /// Delete the local miss log file
        #[arg(long)]
        clear: bool,
        /// Enable local miss logging in ~/.local/state/huh/prefs.toml
        #[arg(long, conflicts_with = "disable")]
        enable: bool,
        /// Disable local miss logging in ~/.local/state/huh/prefs.toml
        #[arg(long)]
        disable: bool,
    },
    /// Explain why the last command failed (or pipe output in)
    Why,
    /// Explain what a shell command and each of its flags and arguments do
    Explain {
        /// Command line to break down; `-` (or nothing, with piped input) reads it from standard input
        command: Vec<String>,
    },
    /// List the programs on this machine with a one-line description; words narrow the list
    ///
    /// Example: `huh tools compress`. Nothing is run: names come from $PATH, descriptions from
    /// the catalog, the built-in table or man pages read from disk.
    Tools {
        /// Keep programs whose name or description contains every word
        words: Vec<String>,
        /// List names only
        #[arg(long)]
        no_desc: bool,
    },
    /// Search the catalog and every installed program by words (fuzzy); with fzf installed it is a picker
    ///
    /// Example: `huh find compress`. Piped, it prints the matching lines. Nothing is run: details
    /// (what it is, installed or not, common flags) come from the catalog, the built-in table and man pages.
    Find {
        /// Words to start the search with
        words: Vec<String>,
        /// Print the details of one catalog entry or program instead of searching (the fzf preview)
        #[arg(long, value_name = "NAME", conflicts_with = "words")]
        describe: Option<String>,
    },
    /// Print the shell lines that record a terminal and bind prompt completion for `huh`
    ShellInit {
        /// Shell syntax to generate (auto detects from $SHELL)
        #[arg(long, value_enum, default_value = "auto")]
        shell: session::ShellArg,
        /// Print the second part, which goes at the end of your shell rc file
        #[arg(long)]
        hooks: bool,
    },
    /// Score the error doctor on recorded failures
    #[command(hide = true)]
    EvalErrors {
        #[arg(long, default_value = "evals/errors.toml")]
        cases: PathBuf,
    },
    #[command(hide = true)]
    RecordSink { file: PathBuf, pipe: PathBuf },
}

pub struct Outcome {
    pub suggestions: Vec<Suggestion>,
    /// The command shortlist before fit filtering, best first.
    pub ranked: Vec<(String, f64)>,
    pub millis: u128,
    /// Set instead of suggestions when the request asks what a command does ("what does rm -rf do"):
    /// the answer is `huh explain`, and suggesting the command itself would be backwards.
    pub hint: Option<String>,
    /// "hint: ..." when nothing fits: the closest tool and where to read about it. Never a command line.
    pub pointer: Option<String>,
}

/// Programs people ask about that the catalog may not hold.
const COMMON_PROGRAMS: &[&str] = &[
    "sudo", "su", "dd", "mkfs", "fdisk", "parted", "fsck", "mount", "umount", "sed", "awk", "xargs", "tee", "shred",
    "wget", "nc", "nmap", "iptables", "ufw", "crontab", "env", "export", "alias", "eval", "exec", "nohup", "screen",
    "make", "gcc", "pip", "npm", "yarn", "apt", "dnf", "pacman", "chgrp", "umask", "tr", "rev", "tac", "yes", "wall",
    "mkswap", "swapon", "fuser", "lsof", "strace", "ldd", "ln", "truncate", "split", "install", "mkdir", "rmdir",
];

/// Whole-folder targets a destructive line must never get unless the request typed them.
const BROAD_TARGETS: &[&str] = &[".", "./", "./*", "*", "~", "~/", "~/*", "/", "/*", "$HOME", "$HOME/", "$HOME/*"];

/// What a destructive suggestion would act on that is a whole folder the user never named
/// (`rm -r ~` for "delete user bob and home directory"), or a `find ... -delete` with no name or
/// age filter (every file under the folder). Normal mode drops such a suggestion, since it is worse
/// than none; expert mode keeps it and adds a note naming the target.
fn broad_target(suggestion: &Suggestion, request: &str) -> Option<&'static str> {
    if !suggestion.destructive {
        return None;
    }
    let typed: Vec<&str> = request.split_whitespace().map(|w| w.trim_matches(['"', '\'', ',', '?'])).collect();
    if suggestion.line.ends_with("-delete") && suggestion.line.starts_with("find ") {
        let filtered = suggestion.line.contains(" -name ")
            || suggestion.line.contains(" -mtime ")
            || suggestion.line.contains(" -size ");
        return (!filtered).then_some("every file under the starting folder");
    }
    // `find . -name node_modules -type d -prune -exec rm -rf {} +` only removes what the name matches;
    // without a name it would remove every folder.
    if suggestion.line.starts_with("find ") && suggestion.line.contains(" -exec rm ") {
        let named = suggestion.line.contains(" -name ") && !suggestion.line.contains(" -name <");
        return (!named).then_some("every file or folder under the starting folder");
    }
    let target = suggestion
        .line
        .split_whitespace()
        .map(|w| w.trim_matches(['"', '\'']))
        .find(|w| BROAD_TARGETS.contains(w) && !typed.contains(w))?;
    Some(match target {
        "." | "./" => "the whole current folder",
        "./*" | "*" => "everything in the current folder",
        "~" | "~/" | "$HOME" | "$HOME/" => "your whole home folder",
        "~/*" | "$HOME/*" => "everything in your home folder",
        "/" => "the whole filesystem root",
        _ => "everything at the top of the filesystem",
    })
}

/// "delete all files in Documents" empties Documents; `rm -r Documents` would delete the folder too.
/// Rewrites such an `rm` line to `rm -r Documents/*` and says what that leaves behind.
fn contents_of_folder(suggestion: &mut Suggestion, command: &Command, request: &str) {
    if command.name != "rm" {
        return;
    }
    let Some(folder) = guard::contents_target(request) else { return };
    let target = assemble::quote(&folder);
    let named =
        suggestion.line.rsplit(' ').next() == Some(target.as_str()) || suggestion.line.ends_with(&format!(" {target}"));
    if !named {
        return;
    }
    let contents = format!("{}/*", target.trim_end_matches('/'));
    suggestion.line = format!("rm -r {contents}");
    let recursive = suggestion.parts.iter().find(|(piece, _)| piece == "-r").map(|(_, why)| why.clone());
    suggestion.parts = vec![
        ("-r".into(), recursive.unwrap_or_else(|| "Also delete the folders inside".into())),
        (contents, format!("everything inside {folder}, but not {folder} itself")),
    ];
    suggestion.notes.push(format!(
        "not included: hidden files (names starting with a dot) in {folder}, and {folder} itself; they stay"
    ));
}

/// "what does rm -rf do": the command being asked about, as written in the request.
fn command_in_question<'a>(request: &'a str, matcher: &LocalMatcher) -> Option<&'a str> {
    let trimmed = request.trim().trim_end_matches(['?', '.', '!']).trim();
    let lower = trimmed.to_ascii_lowercase();
    // "explain X" and "what is X" ask about X as much as "what does X do".
    let (rest, tail_len) = if let Some(rest) = lower.strip_prefix("explain ").or_else(|| lower.strip_prefix("what is "))
    {
        (rest, 0)
    } else {
        let rest = lower.strip_prefix("what does ").or_else(|| lower.strip_prefix("what do "))?;
        let tail = [" actually do", " do", " mean", " means", " actually mean", " stand for"]
            .iter()
            .find(|tail| rest.ends_with(**tail))?;
        (rest, tail.len())
    };
    let start = lower.len() - rest.len();
    let inner = trimmed[start..start + rest.len() - tail_len].trim();
    let mut words = inner.split_whitespace().peekable();
    if words.peek() == Some(&"sudo") && inner.split_whitespace().count() > 1 {
        words.next();
    }
    let first = words.next()?;
    let known = matcher.knows_program(first) || COMMON_PROGRAMS.contains(&first);
    (known || inner.split_whitespace().any(|w| w.len() > 1 && w.starts_with('-'))).then_some(inner)
}

/// The whole pipeline: rank the catalog, shortlist, then build a line for each
/// shortlisted command that fits. `files` are offered as path values.
///
/// `decide` is asked a yes/no question when a flag or value of the first
/// suggestion is uncertain; return `None` when there is nobody to ask.
pub fn suggest(
    matcher: &LocalMatcher,
    request: &str,
    files: Vec<String>,
    decide: &mut dyn FnMut(&str) -> Option<bool>,
) -> Result<Outcome> {
    suggest_in(mode::Mode::Normal, matcher, request, files, decide)
}

/// `suggest` in a given mode. Expert mode drops the beginner protections only (see mode.rs);
/// refusals, the explain redirects and every WARNING stay.
pub fn suggest_in(
    mode: mode::Mode,
    matcher: &LocalMatcher,
    request: &str,
    files: Vec<String>,
    decide: &mut dyn FnMut(&str) -> Option<bool>,
) -> Result<Outcome> {
    let expert = mode.is_expert();
    let started = Instant::now();
    if let Some(command) = command_in_question(request, matcher) {
        let hint = format!(
            "that asks what a command does, not what to run. To see what it does, use: huh explain \"{}\"",
            command.replace('"', "\\\"")
        );
        return Ok(Outcome {
            suggestions: vec![],
            ranked: vec![],
            millis: started.elapsed().as_millis(),
            hint: Some(hint),
            pointer: None,
        });
    }
    let known = |word: &str| matcher.knows_program(word) || COMMON_PROGRAMS.contains(&word);
    let refused = guard::command_in_safety_question(request, &known)
        .map(|command| {
            format!(
                "that asks whether a command is safe, not what to run. To see what it does and what could go wrong, use: huh explain \"{}\"",
                command.replace('"', "\\\"")
            )
        })
        .or_else(|| {
            // The request is already a command line: it is read, not matched, and one that would
            // destroy the system is never echoed back as a suggestion.
            let line = guard::command_line_request(request, &known)
                .or_else(|| guard::destroys_system(request).then_some(request.trim()));
            line.map(|line| {
                let explain = format!("huh explain \"{}\"", line.replace('"', "\\\""));
                if guard::destroys_system(line) {
                    format!("this would destroy the system (or a whole drive), so huh will not suggest it. To see what it does, use: {explain}")
                } else {
                    format!("that is already a command line, not a request in words. To see what it does, use: {explain}")
                }
            })
        })
        .or_else(|| guard::refusal(request, expert));
    if let Some(hint) = refused {
        return Ok(Outcome {
            suggestions: vec![],
            ranked: vec![],
            millis: started.elapsed().as_millis(),
            hint: Some(hint),
            pointer: None,
        });
    }
    let all_ranked = matcher.rank(request);
    let shortlist = assemble::shortlist(all_ranked.clone());
    let candidates = Candidates::new(request, files);
    let about_state = matcher.asks_about_state(request);

    let mut suggestions = Vec::new();
    let mut demoted = Vec::new();
    let mut hint = None;
    let mut refused_for_want_of_an_object = None;
    for &(command, probability) in &shortlist {
        // A question about state is answered by a query or not at all: never by an action.
        if about_state && !expert && matcher.is_action(&command.name) {
            hint.get_or_insert(
                "that asks about the current state, and no command in the catalog that only looks fits it.",
            );
            continue;
        }
        let Some(mut details) = matcher.details(command, request, &candidates) else { continue };
        readers::refine(command, request, &mut details);
        // Only the first suggestion is worth interrupting the user for.
        let mut silent = |_: &str| None;
        let ask: &mut dyn FnMut(&str) -> Option<bool> = if suggestions.is_empty() { &mut *decide } else { &mut silent };
        if let Some(mut suggestion) = assemble::build(command, probability, &details, ask)? {
            guard::tell_the_truth(&mut suggestion, command, &details, &candidates);
            // `rm` never wipes a drive (that is wipefs, mkfs or dd, shown in expert mode with a WARNING).
            if guard::deletes_a_drive(&suggestion.line) {
                continue;
            }
            // "everything in X" is the contents of X, not X.
            contents_of_folder(&mut suggestion, command, request);
            // A request to look never gets a destructive answer: normal mode abstains, expert mode
            // shows it below every command that only looks.
            // ("how big is x.tar.gz" must not unpack it; "show permissions of f" must not chmod it.)
            // Only the stricter question-or-look reading counts here: "get the latest changes" acts.
            let looks_only = matcher.asks_about_state(request);
            let destructive_look =
                looks_only && (suggestion.destructive || guard::changes_something(command, &details));
            if destructive_look && !expert {
                hint.get_or_insert(
                    "that asks to look at something, and no command in the catalog that only looks fits it.",
                );
                continue;
            }
            if command.name == "crontab edit"
                && let Some(line) = readers::cron_line(request)
            {
                suggestion
                    .notes
                    .push(format!("in the editor that opens, add this line (use the full path of the script): {line}"));
            }
            if let Some(target) = broad_target(&suggestion, request) {
                if !expert {
                    continue;
                }
                suggestion.notes.push(format!("note: this acts on {target}"));
            }
            // A dangerous command needs the verb and something specific to act on; without the
            // object the request is too vague to risk it, and nothing weaker should stand in for it.
            if suggestion.destructive && !expert && !guard::has_evidence(command, &details, request) {
                if suggestions.is_empty() {
                    hint = Some(
                        "that would change or delete something, but the request does not name what. Say which file, folder or item.",
                    );
                    refused_for_want_of_an_object = Some((command, probability));
                    break;
                }
                continue;
            }
            // A stated modifier the line has no place for must not vanish silently.
            let mut dropped = 0;
            for (phrase, value) in candidates::modifier_phrases(request) {
                if !values::modifier_present(&suggestion.line, &phrase, &value) {
                    suggestion.notes.push(format!("not included: `{phrase}`"));
                    dropped += 1;
                }
            }
            // Every other typed value must be in the line too, or be named as left out.
            let mut lost = values::lost(request, &suggestion.line, &suggestion.notes);
            let noted = |t: &values::Typed, notes: &[String]| {
                notes
                    .iter()
                    .any(|n| n.starts_with("not included") && n.to_lowercase().contains(&t.value.to_lowercase()))
            };
            lost.retain(|t| !noted(t, &suggestion.notes));
            values::fill_open_placeholder(&mut suggestion, command, &mut lost);
            for t in &lost {
                suggestion.notes.push(format!("not included: `{}`", t.phrase));
            }
            // Several values lost means the line is probably the wrong command.
            if dropped + lost.len() > 1 {
                suggestion.probability = suggestion.probability.min(values::LOST_CONFIDENCE);
            }
            if destructive_look {
                demoted.push(suggestion);
            } else {
                suggestions.push(suggestion);
            }
        }
    }
    suggestions.append(&mut demoted);
    let ranked = shortlist.iter().map(|(command, p)| (command.name.clone(), *p)).collect();
    let nothing = suggestions.is_empty();
    let pointer = if nothing {
        let commands: Vec<&Command> = matcher.commands().collect();
        hint::pointer(request, &all_ranked, &commands, refused_for_want_of_an_object)
    } else {
        None
    };
    let hint = if nothing { hint.map(str::to_string) } else { None };
    Ok(Outcome { suggestions, ranked, millis: started.elapsed().as_millis(), hint, pointer })
}

/// Re-quotes multi-word arguments when multiple CLI tokens are supplied so
/// shell-quoted values stay grouped for `Candidates::tokens()`.
fn join_argv(args: &[String]) -> String {
    if args.len() <= 1 {
        return args.first().cloned().unwrap_or_default();
    }
    args.iter()
        .map(|arg| {
            if arg.is_empty() || arg.chars().any(char::is_whitespace) {
                if !arg.contains('"') {
                    format!("\"{arg}\"")
                } else if !arg.contains('\'') {
                    format!("'{arg}'")
                } else {
                    format!("\"{}\"", arg.replace('"', "\\\""))
                }
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn print(outcome: &Outcome, catalog: &[Command], brief: bool) {
    print!("{}", render_outcome(outcome, catalog, brief));
}

/// The suggestions as printed text (every line ends with a newline).
pub fn render_outcome(outcome: &Outcome, catalog: &[Command], brief: bool) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    if package_task_without_manager(outcome, catalog) {
        let _ = writeln!(out, "{}", paint(Role::Note, &format!("No suggestion: {}", platform::no_manager_message())));
        return out;
    }
    if let Some(hint) = &outcome.hint {
        let _ = writeln!(out, "{}", paint(Role::Note, &format!("No suggestion: {hint}")));
        if let Some(pointer) = &outcome.pointer {
            let _ = writeln!(out, "{}", paint(Role::Note, pointer));
        }
        return out;
    }
    if outcome.suggestions.is_empty() {
        match &outcome.pointer {
            Some(pointer) => {
                let _ = writeln!(out, "{}", paint(Role::Note, pointer));
            }
            None => {
                let _ =
                    writeln!(out, "{}", paint(Role::Note, "No suggestion: nothing in the catalog fits that request."));
            }
        }
        return out;
    }
    let platforms = catalog::this_platform();
    for (number, s) in outcome.suggestions.iter().enumerate() {
        let _ = writeln!(out, "{}{}", paint(Role::Dim, &format!("{}. ", number + 1)), paint(Role::Command, &s.line));
        let _ = writeln!(
            out,
            "   {} {}",
            paint(Role::Description, &s.description),
            paint(Role::Value, &format!("({:.0}%)", s.probability * 100.0))
        );
        if number == 0 && !brief && !s.parts.is_empty() {
            let width = s.parts.iter().map(|(p, _)| p.chars().count()).max().unwrap_or(0).min(24);
            for (piece, explanation) in &s.parts {
                let _ = writeln!(
                    out,
                    "     {}  {}",
                    paint(Role::Part, &format!("{piece:<width$}")),
                    paint(Role::Description, explanation)
                );
            }
        }
        if let Some(why) = &s.warning {
            match s.risk {
                Some(risk) => {
                    let _ = writeln!(
                        out,
                        "   {}{}{} {}",
                        paint(Role::Warning, "WARNING ("),
                        paint(Role::Risk, risk.name()),
                        paint(Role::Warning, "):"),
                        paint(Role::Warning, why)
                    );
                }
                None => {
                    let _ = writeln!(out, "   {} {}", paint(Role::Warning, "WARNING:"), paint(Role::Warning, why));
                }
            }
        }
        // Hiding a missing program would push a worse command to the top, so say it instead.
        if let Some(note) = catalog::missing_note(&s.line, catalog.iter().find(|c| c.name == s.command), &platforms) {
            let _ = writeln!(out, "   {} {}", paint(Role::Note, "NOTE:"), paint(Role::Note, &note));
        }
        for note in &s.notes {
            let _ = writeln!(out, "   {}", paint(Role::Note, note));
        }
    }
    out
}

/// The best match is a package task, but this system has no package manager huh knows.
fn package_task_without_manager(outcome: &Outcome, catalog: &[Command]) -> bool {
    outcome.suggestions.first().is_some_and(|s| catalog.iter().any(|c| c.name == s.command && c.without_manager()))
}

/// Asks on the terminal and reads a line; Enter alone means no.
fn ask_on_terminal(question: &str) -> Option<bool> {
    use std::io::Write;
    eprint!("{question} [y/N] ");
    std::io::stderr().flush().ok()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok()?;
    Some(matches!(line.trim().to_lowercase().as_str(), "y" | "yes"))
}

/// `huh why`: the recorded last command, or whatever was piped in.
fn why() -> Result<()> {
    use std::io::{IsTerminal, Read};
    let last = if std::io::stdin().is_terminal() {
        session::last()?
    } else {
        let mut piped = Vec::new();
        std::io::stdin().read_to_end(&mut piped)?;
        let text = String::from_utf8_lossy(&piped);
        if let Some(described) = outputs::describe(&text) {
            print!("{}\n{}\n", described.text, paint(Role::Dim, "(huh only read this text. Nothing was run.)"));
            return Ok(());
        }
        let output = session::tail(&session::clean(&text));
        session::Last { command: String::new(), exit: None, output }
    };
    why_last(last)
}

fn why_last(last: session::Last) -> Result<()> {
    use std::io::Write;
    if !last.command.is_empty() {
        let exit = last.exit.map_or(String::new(), |code| format!(" (exit code {code})"));
        eprintln!("Last command: {}{exit}", last.command);
    }
    if last.output.trim().is_empty() && last.command.is_empty() {
        bail!("there is no output to explain");
    }
    eprintln!();
    doctor::explain(&last, &mut |piece| {
        print!("{}", style::answer(piece));
        std::io::stdout().flush().ok();
    })?;
    println!();
    eprintln!("\n(Nothing was run.)");
    Ok(())
}

/// Rust ignores SIGPIPE, so printing into a closed pipe (`huh check | head`) panics.
/// Restoring the default makes huh exit quietly instead, like other Unix tools.
#[cfg(unix)]
fn exit_quietly_on_closed_pipe() {
    unsafe extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
    }
    const SIGPIPE: i32 = 13;
    const SIG_DFL: usize = 0;
    // SAFETY: called once at startup, before any other thread exists.
    unsafe {
        signal(SIGPIPE, SIG_DFL);
    }
}

/// Records a missed plain-language request locally when `suggestions` is empty.
pub(crate) fn record_outcome_miss(path: &std::path::Path, request: &str, outcome: &Outcome) {
    if !outcome.suggestions.is_empty() {
        return;
    }
    let kind = if outcome.hint.is_some() {
        misses::KIND_REFUSAL
    } else if outcome.pointer.is_some() {
        misses::KIND_HINT_ONLY
    } else {
        misses::KIND_NO_MATCH
    };
    let record = misses::MissRecord {
        ts: misses::now_iso_utc(),
        request: request.to_string(),
        kind: kind.to_string(),
        platform: catalog::this_platform().join(","),
        pointer: outcome.pointer.clone().or_else(|| outcome.hint.clone()),
    };
    misses::record_miss(path, &record);
}

/// Starts the unified companion pane beside this terminal (see launch.rs).
fn side(quiet: bool, noise: Option<&str>, dry_run: bool, initial_mode: Option<&str>, auto: bool) -> Result<()> {
    let dry_run = dry_run || std::env::var_os("HUH_DRY_RUN").is_some_and(|v| !v.is_empty() && v != "0");
    let tty = launch::stdin_tty().or_else(|| dry_run.then(|| "<this tty>".to_string()));
    let huh = std::env::current_exe()?;
    let path = platform::path_dirs();
    let have = |program: &str| !matches!(platform::locate_in(program, &path, &[]), platform::Found::Missing);
    let plan = launch::decide_for(
        &|name| std::env::var(name).ok(),
        &have,
        tty.as_deref(),
        &huh,
        quiet,
        noise,
        initial_mode,
        auto,
        std::process::id(),
    );
    let platforms = platform::detect();
    if dry_run {
        println!("{}", launch::describe(&plan, &platforms));
        return Ok(());
    }
    launch::start(plan, &platforms)
}

/// Resolves safety mode: CLI (`--expert`/`--normal`) > `HUH_MODE` > `config.toml` > `prefs.safety` > `Normal`.
fn resolve_safety_mode(
    expert_flag: bool,
    normal_flag: bool,
    env: Option<&str>,
    config_file: Option<&std::path::Path>,
    pref_safety: Option<&str>,
) -> Result<mode::Mode> {
    if expert_flag || normal_flag || env.is_some_and(|v| !v.trim().is_empty()) {
        return mode::resolve(expert_flag, normal_flag, env, config_file);
    }
    if let Some(path) = config_file
        && let Ok(text) = std::fs::read_to_string(path)
        && let Some(configured) =
            mode::from_config_text(&text).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?
    {
        return Ok(configured);
    }
    if let Some(pref) = pref_safety.and_then(|s| mode::Mode::parse(s).ok()) {
        return Ok(pref);
    }
    Ok(mode::Mode::Normal)
}

/// Chooses the theme and whether to colour, once, before anything is printed. The shell hooks and
/// `--first-line-only` (the Alt+h key) never read the theme, prefs, or the config file, so a bad one cannot break them.
fn setup_style(cli: &Cli) -> Result<(style::Theme, bool)> {
    use std::io::IsTerminal;
    if cli.first_line_only || matches!(cli.action, Some(Action::ShellInit { .. } | Action::RecordSink { .. })) {
        return Ok((style::Theme::BabyBlue, false));
    }
    let prefs = prefs::load_default();
    let pref_theme = prefs.theme.as_deref().filter(|t| style::Theme::parse(t).is_ok());
    let theme = style::resolve_theme_with_prefs(
        cli.theme.as_deref(),
        std::env::var("HUH_THEME").ok().as_deref(),
        mode::config_path().as_deref(),
        pref_theme,
    )?;
    let on = style::color_enabled(
        cli.color,
        std::io::stdout().is_terminal(),
        cli.first_line_only,
        std::env::var_os("NO_COLOR").is_some(),
        std::env::var("TERM").is_ok_and(|t| t == "dumb"),
    );
    style::init(style::Style::for_terminal(theme, on, style::TermEnv::detect()));
    Ok((theme, on))
}

/// The one-time welcome (see welcome.rs). Does nothing unless this is an interactive first run.
fn first_run_welcome(first_line_only: bool) {
    if welcome::show(welcome::Trigger::FirstRun, first_line_only, false) == welcome::Shown::Interrupted {
        std::process::exit(130);
    }
}

/// Rejects flags or positional request words that only apply to plain-language
/// queries or the companion pane when a subcommand was also given.
fn validate_cli(cli: &Cli) -> Result<()> {
    if cli.action.is_none() {
        return Ok(());
    }
    if !cli.request.is_empty() {
        bail!("cannot combine a plain-language request with a subcommand");
    }
    let bad_flag = [
        (cli.no_cwd, "--no-cwd"),
        (cli.no_ask, "--no-ask"),
        (cli.brief, "--brief"),
        (cli.first_line_only, "--first-line-only"),
        (cli.copy, "--copy"),
        (cli.all_commands, "--all-commands"),
        (cli.here, "--here"),
        (cli.mode.is_some(), "--mode"),
        (cli.noise.is_some(), "--noise"),
        (cli.quiet, "--quiet"),
        (cli.tty.is_some(), "--tty"),
        (cli.auto, "--auto"),
        (cli.dry_run, "--dry-run"),
        (cli.dir.is_some(), "--dir"),
        (cli.hold, "--hold"),
        (cli.log.is_some(), "--log"),
    ]
    .into_iter()
    .find_map(|(set, flag)| set.then_some(flag));
    if let Some(flag) = bad_flag {
        bail!("flag `{flag}` cannot be used with a subcommand");
    }
    Ok(())
}

fn main() -> Result<()> {
    use std::io::IsTerminal;
    #[cfg(unix)]
    exit_quietly_on_closed_pipe();
    let cli = Cli::parse();
    validate_cli(&cli)?;
    let (active_theme, color_on) = setup_style(&cli)?;
    let first_line_only = cli.first_line_only;

    // These do not need the catalog, and the shell ones run in every new terminal.
    match &cli.action {
        Some(Action::ShellInit { shell, hooks }) => {
            let kind = session::resolve_shell(*shell, std::env::var("SHELL").ok().as_deref());
            print!("{}", if *hooks { session::hooks_script_for(kind) } else { session::record_script_for(kind)? });
            return Ok(());
        }
        Some(Action::RecordSink { file, pipe }) => return session::sink(file, pipe),
        Some(Action::Setup) => return setup::run(),
        Some(Action::Themes) => {
            print!("{}", style::themes_text(style::enabled()));
            return Ok(());
        }
        Some(Action::Welcome) => {
            if welcome::show(welcome::Trigger::Welcome, false, true) == welcome::Shown::Interrupted {
                std::process::exit(130);
            }
            return Ok(());
        }
        Some(Action::Pet { name, species, style: pet_style, customize, pebbles }) => {
            let mut pet = pet::load_default();
            let mut changed = false;
            if let Some(n) = name {
                pet.rename(n)?;
                changed = true;
            }
            if let Some(s) = species {
                pet.set_species(pet::Species::parse(s)?)?;
                changed = true;
            }
            if changed {
                pet::save_default(&pet)?;
            }
            if let Some(st) = pet_style {
                let parsed = sprite::RenderStyle::parse(st)?;
                let mut prefs = prefs::load_default();
                prefs.pet_style = Some(parsed.name().to_string());
                prefs::save_default(&prefs)?;
            }
            if *pebbles {
                print!("{}", pet.render_pebbles());
            } else {
                print!("{}", pet::render_status(&pet, date::now_epoch(), None, !pet::enabled()));
            }
            if *customize {
                let dir = sprite::override_dir().ok_or_else(|| {
                    anyhow::anyhow!("cannot find sprite config directory ($XDG_CONFIG_HOME or $HOME)")
                })?;
                let path = sprite::export_template(pet.species, &dir)?;
                println!("\nSprite template ({}): {}", pet.species.name(), path.display());
            }
            return Ok(());
        }
        Some(Action::Misses { limit, raw, clear, enable, disable }) => {
            let mut prefs = prefs::load_default();
            if *enable || *disable {
                prefs.miss_log = Some(*enable);
                prefs::save_default(&prefs)?;
            }
            let log_path = misses::default_log_path()
                .ok_or_else(|| anyhow::anyhow!("cannot find state directory ($XDG_STATE_HOME or $HOME)"))?;
            let enabled = misses::resolve_enabled(
                std::env::var("HUH_MISS_LOG").ok().as_deref(),
                mode::config_path().as_deref(),
                prefs.miss_log,
            );
            if *enable || *disable {
                let state_label = if *enable { "enabled" } else { "disabled" };
                if let Some(prefs_path) = prefs::default_state_path() {
                    println!("Miss logging {state_label} in {}.", prefs_path.display());
                } else {
                    println!("Miss logging {state_label}.");
                }
                if *enable && !enabled {
                    eprintln!("note: overridden to disabled by HUH_MISS_LOG or config.toml");
                } else if *disable && enabled {
                    eprintln!("note: overridden to enabled by HUH_MISS_LOG or config.toml");
                }
            }
            if *clear {
                if misses::clear_misses(&log_path)? {
                    println!("Cleared miss log at {}.", log_path.display());
                } else {
                    println!("No miss log found at {}.", log_path.display());
                }
            }
            if *raw {
                print!("{}", misses::render_raw(&log_path, *limit));
            } else if !*clear && !*enable && !*disable {
                let records = misses::load_misses(&log_path);
                print!("{}", misses::render_summary(&records, enabled, &log_path, *limit));
            }
            return Ok(());
        }
        Some(Action::Why) => return why(),
        Some(Action::EvalErrors { cases }) => return eval::run_errors(cases),
        None if cli.request.is_empty() => {
            if cli.first_line_only {
                std::process::exit(1);
            }
            if !std::io::stdin().is_terminal()
                && !cli.dry_run
                && !cli.here
                && cli.tty.is_none()
                && !cli.auto
                && cli.mode.is_none()
                && cli.noise.is_none()
                && !cli.quiet
            {
                return why();
            }
            let prefs = prefs::load_default();
            let cli_mode = cli.mode.as_deref().map(prefs::PaneMode::parse).transpose()?;
            let cli_noise = cli.noise.as_deref().map(prefs::NoiseLevel::parse).transpose()?;
            let config_text = mode::config_path().and_then(|p| std::fs::read_to_string(p).ok());
            let initial_mode = prefs::resolve_initial_pane_mode(cli_mode, config_text.as_deref(), &prefs)?;
            let noise = prefs::resolve_noise_level(cli_noise, cli.quiet, config_text.as_deref(), &prefs)?;

            if cli.here || cli.tty.is_some() {
                let everything = catalog::load_default(cli.catalog)?;
                let safety = resolve_safety_mode(
                    cli.expert,
                    cli.normal,
                    std::env::var("HUH_MODE").ok().as_deref(),
                    mode::config_path().as_deref(),
                    prefs.safety.as_deref(),
                )?;
                let opts = pane::RunOpts {
                    initial_mode,
                    noise,
                    tty: cli.tty.clone(),
                    auto: cli.auto,
                    safety,
                    theme: active_theme,
                    color_on,
                    dir: cli.dir.clone(),
                    log: cli.log.clone(),
                };
                if let Err(error) = pane::run(&everything, opts) {
                    if !cli.hold {
                        return Err(error);
                    }
                    // A window opened by --side closes when the pane ends: keep the message readable.
                    eprintln!("huh: {error:#}\n\nPress Enter to close this window.");
                    let mut line = String::new();
                    std::io::stdin().read_line(&mut line).ok();
                    std::process::exit(1);
                }
                return Ok(());
            }

            let forward_noise = cli_noise.map(prefs::NoiseLevel::name);
            let forward_quiet =
                cli_noise.is_none() && (cli.quiet || (prefs.noise.is_none() && prefs.quiet.unwrap_or(false)));
            return side(forward_quiet, forward_noise, cli.dry_run, cli_mode.map(|m| m.name()), cli.auto);
        }
        _ => {}
    }

    let everything = catalog::load_default(cli.catalog)?;

    match cli.action {
        Some(
            Action::Why
            | Action::ShellInit { .. }
            | Action::EvalErrors { .. }
            | Action::RecordSink { .. }
            | Action::Themes
            | Action::Welcome
            | Action::Setup
            | Action::Pet { .. }
            | Action::Misses { .. },
        ) => {
            unreachable!("handled above")
        }
        Some(Action::Check) => {
            let everything = catalog::matchable(everything);
            let total = everything.len();
            let here = catalog::usable(everything.clone(), &catalog::this_platform(), true);
            let offered = catalog::usable(everything.clone(), &catalog::this_platform(), false).len();
            for command in &everything {
                let mark = if here.iter().any(|c| c.name == command.name) { " " } else { "-" };
                println!("{mark} {:28} {}", command.name, command.description);
            }
            println!(
                "{total} commands, all valid. {offered} are offered on this system; {} of those are installed (- marks the rest).",
                here.len()
            );
        }
        Some(Action::Find { words, describe }) => match describe {
            Some(name) => print!("{}", find::describe_here(&name, &everything)),
            None => find::run(&words, &everything)?,
        },
        Some(Action::Tools { words, no_desc }) => {
            print!("{}", tools::run(&words, &everything, no_desc));
        }
        Some(Action::Explain { command }) => {
            use std::io::Read;
            // `huh explain -` (or no argument with piped input) reads the text from standard input.
            let from_stdin = command == ["-"] || (command.is_empty() && !std::io::stdin().is_terminal());
            let cmd_str = if from_stdin {
                let mut piped = String::new();
                std::io::stdin().take(1 << 20).read_to_string(&mut piped)?;
                piped
            } else {
                join_argv(&command)
            };
            if cmd_str.trim().is_empty() {
                bail!("provide a command to explain, e.g. `huh explain \"du -sh * | sort -h\"`");
            }
            if from_stdin && let Some(described) = outputs::describe(&cmd_str) {
                print!("{}\n{}\n", described.text, paint(Role::Dim, "(huh only read this text. Nothing was run.)"));
                return Ok(());
            }
            if from_stdin && let Some((plausible, total)) = explain::looks_like_program_output(&cmd_str, &everything) {
                println!(
                    "This looks like the output of a program, not commands to run: only {plausible} of its {total} lines \
                     start with something that could be a command.\n\n\
                     `huh explain` explains command lines, e.g. `huh explain \"lsblk -f\"`. If this output shows a \
                     failure, pipe it into `huh why` instead.\n\n(Nothing was run.)"
                );
                return Ok(());
            }
            if !from_stdin {
                first_run_welcome(first_line_only);
            }
            let explanation = explain::explain_command(&everything, &cmd_str);
            print!("{}", render::render(&explanation));
        }
        Some(Action::Eval { cases, platform }) => {
            let catalog = catalog::usable(everything, &platform, false);
            eval::run(&LocalMatcher::new(&catalog), &cases, &platform)?;
        }
        None => {
            let request = join_argv(&cli.request);
            if request.trim().is_empty() {
                if cli.first_line_only {
                    std::process::exit(1);
                }
                bail!(
                    "say what you want to do, e.g. `huh \"make deploy.sh executable\"`, \
                     `huh explain \"<command>\"`, or `huh why`"
                );
            }
            if !cli.first_line_only
                && let Some(cheat) = cheats::lookup(&request)
            {
                let mut pet = pet::load_default();
                let mut progress = progress::load_default();
                let outcome = cheats::apply(cheat, &mut pet, &mut progress, date::now_epoch());
                if outcome.pet_changed {
                    pet::save_default(&pet)?;
                }
                if outcome.progress_changed {
                    progress::save_default(&progress)?;
                }
                print!("{}", outcome.text);
                return Ok(());
            }
            let catalog = if cli.all_commands {
                catalog::resolve(catalog::matchable(everything), &catalog::this_platform())
            } else {
                catalog::usable(everything, &catalog::this_platform(), false)
            };
            let files = if cli.no_cwd { vec![] } else { candidates::current_folder_entries() };
            first_run_welcome(first_line_only);
            let interactive = !cli.no_ask
                && !cli.first_line_only
                && std::io::stdin().is_terminal()
                && std::io::stderr().is_terminal();
            let mut decide = |question: &str| if interactive { ask_on_terminal(question) } else { None };
            let prefs = prefs::load_default();
            let mode = resolve_safety_mode(
                cli.expert,
                cli.normal,
                std::env::var("HUH_MODE").ok().as_deref(),
                mode::config_path().as_deref(),
                prefs.safety.as_deref(),
            )?;
            if mode.is_expert() {
                eprintln!("expert mode: fewer beginner safeguards; warnings are still shown.");
            }
            let outcome = suggest_in(mode, &LocalMatcher::new(&catalog), &request, files, &mut decide)?;
            if cli.debug {
                eprintln!("[debug] {} ms, ranked: {:?}", outcome.millis, outcome.ranked);
            }
            if cli.first_line_only {
                if package_task_without_manager(&outcome, &catalog) {
                    std::process::exit(1);
                }
                if let Some(first) = outcome.suggestions.first() {
                    if cli.copy {
                        let _ = clipboard::copy(&first.line);
                    }
                    println!("{}", first.line);
                    return Ok(());
                }
                std::process::exit(1);
            }
            if outcome.suggestions.is_empty()
                && misses::resolve_enabled(
                    std::env::var("HUH_MISS_LOG").ok().as_deref(),
                    mode::config_path().as_deref(),
                    prefs.miss_log,
                )
                && let Some(path) = misses::default_log_path()
            {
                record_outcome_miss(&path, &request, &outcome);
            }
            print(&outcome, &catalog, cli.brief);
            if cli.copy
                && !package_task_without_manager(&outcome, &catalog)
                && let Some(first) = outcome.suggestions.first()
            {
                let copied = clipboard::copy(&first.line);
                if copied.any() {
                    println!("{}", paint(Role::Dim, "(copied to clipboard)"));
                } else {
                    println!("{}", paint(Role::Dim, "(could not copy to clipboard)"));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn questions_about_a_command_point_to_explain() {
        let catalog = catalog::load_embedded().unwrap();
        let matcher = LocalMatcher::new(&catalog::usable(catalog, &["arch".to_string()], false));
        for (request, command) in [
            ("what does rm -rf do", "rm -rf"),
            ("What does chmod 777 do?", "chmod 777"),
            ("what does sudo dd if=/dev/zero of=/dev/sda do", "sudo dd if=/dev/zero of=/dev/sda"),
            ("what does tar -xzf mean", "tar -xzf"),
            ("explain sudo", "sudo"),
            ("what is grep", "grep"),
            ("explain cat notes.txt | wc -l", "cat notes.txt | wc -l"),
        ] {
            let out = suggest(&matcher, request, vec![], &mut |_| None).unwrap();
            assert!(out.suggestions.is_empty(), "{request}");
            let hint = out.hint.unwrap_or_default();
            assert!(hint.contains(&format!("huh explain \"{command}\"")), "{request}: {hint}");
        }
        // Not about a command: the normal pipeline answers.
        for request in ["what does the weather do", "delete old.log", "what does my disk look like"] {
            assert!(suggest(&matcher, request, vec![], &mut |_| None).unwrap().hint.is_none(), "{request}");
        }
    }

    #[test]
    fn preserves_single_arg_and_quotes_multi_word_argv() {
        assert_eq!(join_argv(&["make deploy.sh executable".into()]), "make deploy.sh executable");
        assert_eq!(
            join_argv(&["switch".into(), "theme".into(), "to".into(), "Tokyo Night".into()]),
            r#"switch theme to "Tokyo Night""#
        );
        assert_eq!(
            join_argv(&["git".into(), "commit".into(), "-m".into(), "fix bug".into()]),
            r#"git commit -m "fix bug""#
        );
    }

    #[test]
    fn safety_mode_precedence_and_cli_flags() {
        use std::path::Path;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/main-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let normal_cfg = dir.join("normal.toml");
        let empty_cfg = dir.join("empty.toml");
        std::fs::write(&normal_cfg, "mode = \"normal\"\n").unwrap();
        std::fs::write(&empty_cfg, "theme = \"nord\"\n").unwrap();

        // CLI > HUH_MODE > config.toml > prefs.safety > Normal.
        assert_eq!(
            resolve_safety_mode(false, false, None, Some(&empty_cfg), Some("expert")).unwrap(),
            mode::Mode::Expert
        );
        assert_eq!(
            resolve_safety_mode(false, false, None, Some(&normal_cfg), Some("expert")).unwrap(),
            mode::Mode::Normal
        );
        assert_eq!(
            resolve_safety_mode(false, false, Some("expert"), Some(&normal_cfg), Some("normal")).unwrap(),
            mode::Mode::Expert
        );
        assert_eq!(
            resolve_safety_mode(false, true, Some("expert"), Some(&normal_cfg), Some("expert")).unwrap(),
            mode::Mode::Normal
        );
        assert_eq!(
            resolve_safety_mode(false, false, None, Some(&empty_cfg), Some("bogus")).unwrap(),
            mode::Mode::Normal
        );
        std::fs::remove_dir_all(&dir).ok();

        // Companion pane CLI flags and dropped subcommands.
        let bare = Cli::try_parse_from(["huh"]).unwrap();
        assert!(bare.action.is_none() && bare.request.is_empty() && !bare.here);
        let lab = Cli::try_parse_from(["huh", "--here", "--mode", "lab", "--quiet"]).unwrap();
        assert!(lab.here && lab.quiet && lab.mode.as_deref() == Some("lab"));
        let dry = Cli::try_parse_from(["huh", "--dry-run"]).unwrap();
        assert!(dry.dry_run);
        assert!(matches!(Cli::try_parse_from(["huh", "setup"]).unwrap().action, Some(Action::Setup)));
        assert!(matches!(
            Cli::try_parse_from(["huh", "shell-init", "--shell", "zsh", "--hooks"]).unwrap().action,
            Some(Action::ShellInit { shell: session::ShellArg::Zsh, hooks: true })
        ));
        assert!(matches!(
            Cli::try_parse_from(["huh", "pet", "--style", "ascii", "--customize", "--pebbles"]).unwrap().action,
            Some(Action::Pet { style: Some(_), customize: true, pebbles: true, .. })
        ));
        assert!(matches!(
            Cli::try_parse_from(["huh", "misses", "--limit", "5", "--raw", "--clear"]).unwrap().action,
            Some(Action::Misses { limit: 5, raw: true, clear: true, enable: false, disable: false })
        ));
        assert!(matches!(
            Cli::try_parse_from(["huh", "misses", "--enable"]).unwrap().action,
            Some(Action::Misses { enable: true, disable: false, .. })
        ));
        assert!(Cli::try_parse_from(["huh", "misses", "--enable", "--disable"]).is_err());
        let noise_cli = Cli::try_parse_from(["huh", "--noise", "errors", "--dry-run"]).unwrap();
        assert_eq!(noise_cli.noise.as_deref(), Some("errors"));
        assert!(noise_cli.dry_run);
        let tutor_req = Cli::try_parse_from(["huh", "tutor"]).unwrap();
        assert!(tutor_req.action.is_none() && tutor_req.request == ["tutor"]);
        let learn_req = Cli::try_parse_from(["huh", "learn"]).unwrap();
        assert!(learn_req.action.is_none() && learn_req.request == ["learn"]);
        assert!(Cli::try_parse_from(["huh", "--here", "list files"]).is_err());
        let auto_side = Cli::try_parse_from(["huh", "--auto"]).unwrap();
        assert!(auto_side.auto && !auto_side.here && auto_side.tty.is_none());
        let auto_here = Cli::try_parse_from(["huh", "--here", "--auto"]).unwrap();
        assert!(auto_here.auto && auto_here.here && auto_here.tty.is_none());
        assert!(Cli::try_parse_from(["huh", "--auto", "--tty", "3"]).is_err());
        assert!(Cli::try_parse_from(["huh", "--auto", "list files"]).is_err());
        let copy_cli = Cli::try_parse_from(["huh", "--copy", "list files"]).unwrap();
        assert!(copy_cli.copy && copy_cli.request == ["list files"]);
    }

    #[test]
    fn global_flags_work_before_and_after_subcommands() {
        let before = Cli::try_parse_from(["huh", "--color", "never", "why"]).unwrap();
        let after = Cli::try_parse_from(["huh", "why", "--color", "never"]).unwrap();
        assert!(matches!(before.action, Some(Action::Why)) && before.request.is_empty());
        assert!(matches!(after.action, Some(Action::Why)) && after.request.is_empty());
        assert_eq!(before.color, style::ColorChoice::Never);
        assert_eq!(after.color, style::ColorChoice::Never);
        assert!(validate_cli(&before).is_ok());

        let before = Cli::try_parse_from(["huh", "--theme", "nord", "find", "git"]).unwrap();
        let after = Cli::try_parse_from(["huh", "find", "git", "--theme", "nord"]).unwrap();
        assert!(matches!(&before.action, Some(Action::Find { words, describe: None }) if words == &["git"]));
        assert!(matches!(&after.action, Some(Action::Find { words, describe: None }) if words == &["git"]));
        assert_eq!(before.theme.as_deref(), Some("nord"));
        assert_eq!(after.theme.as_deref(), Some("nord"));
        assert!(validate_cli(&before).is_ok());

        let before = Cli::try_parse_from(["huh", "--expert", "explain", "rm -rf foo"]).unwrap();
        let after = Cli::try_parse_from(["huh", "explain", "rm -rf foo", "--expert"]).unwrap();
        assert!(matches!(&before.action, Some(Action::Explain { command }) if command == &["rm -rf foo"]));
        assert!(matches!(&after.action, Some(Action::Explain { command }) if command == &["rm -rf foo"]));
        assert!(before.expert && after.expert);
        assert!(validate_cli(&before).is_ok());

        let before = Cli::try_parse_from(["huh", "--normal", "--debug", "--catalog", "/tmp/cat", "check"]).unwrap();
        let after = Cli::try_parse_from(["huh", "check", "--normal", "--debug", "--catalog", "/tmp/cat"]).unwrap();
        assert!(matches!(before.action, Some(Action::Check)));
        assert!(matches!(after.action, Some(Action::Check)));
        assert!(before.normal && before.debug && before.catalog == Some(PathBuf::from("/tmp/cat")));
        assert!(after.normal && after.debug && after.catalog == Some(PathBuf::from("/tmp/cat")));
        assert!(validate_cli(&before).is_ok());

        // Plain-language requests and pane flags continue to work.
        let plain = Cli::try_parse_from(["huh", "make deploy.sh executable"]).unwrap();
        assert!(plain.action.is_none() && plain.request == ["make deploy.sh executable"]);
        let no_ask = Cli::try_parse_from(["huh", "--no-ask", "list files"]).unwrap();
        assert!(no_ask.action.is_none() && no_ask.no_ask && no_ask.request == ["list files"]);
        let mid_sub = Cli::try_parse_from(["huh", "show", "why", "disk", "is", "full"]).unwrap();
        assert!(mid_sub.action.is_none() && mid_sub.request == ["show", "why", "disk", "is", "full"]);

        // Explicit validation catches pane/request flags combined with subcommands.
        let here_why = Cli::try_parse_from(["huh", "--here", "why"]).unwrap();
        assert!(validate_cli(&here_why).is_err());
        let mode_find = Cli::try_parse_from(["huh", "--mode", "lab", "find", "git"]).unwrap();
        assert!(validate_cli(&mode_find).is_err());
        let no_ask_check = Cli::try_parse_from(["huh", "--no-ask", "check"]).unwrap();
        assert!(validate_cli(&no_ask_check).is_err());

        // Hidden eval subcommands remain callable but absent from --help.
        assert!(matches!(Cli::try_parse_from(["huh", "eval"]).unwrap().action, Some(Action::Eval { .. })));
        assert!(matches!(
            Cli::try_parse_from(["huh", "eval-errors"]).unwrap().action,
            Some(Action::EvalErrors { .. })
        ));
        use clap::CommandFactory;
        let help = Cli::command().render_help().to_string();
        assert!(!help.contains("eval-errors"), "help should hide eval-errors:\n{help}");
        assert!(!help.lines().any(|l| l.trim_start().starts_with("eval ")), "help should hide eval:\n{help}");
    }

    #[test]
    fn outcome_miss_recording_classifies_no_match_hint_and_refusal() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/main-tests")
            .join(format!("miss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = dir.join("misses.jsonl");

        let catalog = catalog::load_embedded().unwrap();
        let matcher = LocalMatcher::new(&catalog::usable(catalog, &["arch".to_string()], false));

        // Successful match does not record a miss.
        let ok = suggest(&matcher, "make deploy.sh executable", vec![], &mut |_| None).unwrap();
        record_outcome_miss(&log, "make deploy.sh executable", &ok);
        assert!(!log.exists());

        // Plain no_match records KIND_NO_MATCH.
        let none = suggest(&matcher, "zzz qqq xxx", vec![], &mut |_| None).unwrap();
        record_outcome_miss(&log, "zzz qqq xxx", &none);

        // Refusal records KIND_REFUSAL.
        let refusal = suggest(&matcher, "wipe the drive /dev/sdb", vec![], &mut |_| None).unwrap();
        record_outcome_miss(&log, "wipe the drive /dev/sdb", &refusal);

        // Hint-only (e.g. closest tool pointer with no suggestion) records KIND_HINT_ONLY.
        let hint_only = Outcome {
            suggestions: vec![],
            ranked: vec![],
            millis: 1,
            hint: None,
            pointer: Some("hint: closest tool is ffmpeg\nmore details".into()),
        };
        record_outcome_miss(&log, "transcode mkv to av1", &hint_only);

        let loaded = misses::load_misses(&log);
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded[0].kind, misses::KIND_NO_MATCH);
        assert_eq!(loaded[1].kind, misses::KIND_REFUSAL);
        assert_eq!(loaded[2].kind, misses::KIND_HINT_ONLY);
        assert_eq!(loaded[2].pointer.as_deref(), Some("hint: closest tool is ffmpeg"));

        std::fs::remove_dir_all(&dir).ok();
    }
}
