use std::collections::BTreeSet;
use std::ffi::OsString;

use clap::{Parser, Subcommand, ValueEnum};

use crate::apply::{self, ApplyError};
use crate::check::{self, CheckError, Checked};
use crate::judge::{self, State};
use crate::model::{Keyword, TargetPath, Uid};
use crate::plan::Plan;
use crate::review::Request;
use crate::workspace::RelPath;
use crate::{
    bind, build, exec, git, gui, init, review, status_json, trace_map, validate, workspace,
};

#[derive(Parser)]
#[command(name = "markharness", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create the .markharness/ directory in the current directory
    Init,
    /// Create, update, or remove requirements and features as declared in an input file
    Apply {
        /// The input file (YAML)
        file: std::path::PathBuf,
    },
    /// Record that the given features and scenarios were reviewed
    Review {
        /// UIDs of the features and scenarios to review
        #[arg(required_unless_present_any = ["all_unreviewed", "all_suspect"], value_parser = parse_uid)]
        uids: Vec<Uid>,
        /// Also review every unreviewed feature and scenario
        #[arg(long)]
        all_unreviewed: bool,
        /// Also review every suspect feature and scenario
        #[arg(long)]
        all_suspect: bool,
        /// The reviewer's name to record (default: git `user.name`)
        #[arg(long)]
        by: Option<String>,
    },
    /// Declare how a scenario is verified
    Bind {
        /// The UID of the scenario
        #[arg(value_parser = parse_uid)]
        case_uid: Uid,
        /// How the scenario is verified
        #[arg(long, value_enum)]
        mode: ModeArg,
        /// A test file and a keyword in it, as `<path>#<keyword>` (repeatable)
        #[arg(long = "target", value_parser = parse_target)]
        targets: Vec<(TargetPath, Keyword)>,
    },
    /// Generate one test case file per scenario, and remove those without a scenario
    Build {
        /// Write nothing, and exit with 1 if the generated files differ from what `build` would write
        #[arg(long)]
        check: bool,
    },
    /// Generate the trace map of requirements, features, scenarios, and test targets
    Map {
        /// Write nothing, and exit with 1 if the trace map differs from what `map` would write
        #[arg(long)]
        check: bool,
    },
    /// List the judgment states of requirements, features, and scenarios
    Status {
        /// Exit with 1 if any of these states exist (comma-separated)
        #[arg(long, value_delimiter = ',', value_parser = parse_state)]
        fail_on: Vec<State>,
        /// Print every requirement, feature, and scenario, with its judgment states, as JSON
        #[arg(long)]
        json: bool,
    },
    /// Open the GUI by running markharness-gui with the arguments that follow
    #[command(disable_help_flag = true)]
    Gui {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
        args: Vec<OsString>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Automated,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Ok,
    Findings,
    InvalidInput,
    Gui(i32),
}

impl Exit {
    pub fn code(self) -> i32 {
        match self {
            Exit::Ok => 0,
            Exit::Findings => 1,
            Exit::InvalidInput => 2,
            Exit::Gui(code) => code,
        }
    }
}

pub fn run() -> Exit {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() {
                Exit::InvalidInput
            } else {
                Exit::Ok
            };
        }
    };
    let root = match std::env::current_dir() {
        Ok(p) => p,
        Err(e) => return fail(format!("cannot determine the current directory: {e}")),
    };
    match cli.command {
        Command::Init => match exec::execute(&init::plan(&root)) {
            Ok(()) => Exit::Ok,
            Err(e) => fail(e),
        },
        Command::Apply { file } => apply(&root, &file),
        Command::Review {
            uids,
            all_unreviewed,
            all_suspect,
            by,
        } => review(&root, &uids, all_unreviewed, all_suspect, by.as_deref()),
        Command::Bind {
            case_uid,
            mode,
            targets,
        } => bind(&root, &case_uid, mode, targets),
        Command::Build { check } => build(&root, check),
        Command::Map { check } => map(&root, check),
        Command::Status { fail_on, json } => status(&root, &fail_on, json),
        // clap は先頭の `--` を捨てるので、`args` は使わず、OS の引数をそのまま渡す。
        Command::Gui { .. } => match gui::run(std::env::args_os().skip(2)) {
            Ok(code) => Exit::Gui(code),
            Err(e) => fail(e),
        },
    }
}

enum StateName {
    Judged(State),
    Informational,
}

const STATE_NAMES: [(&str, StateName); 7] = [
    ("dangling", StateName::Judged(State::Dangling)),
    ("unsatisfied", StateName::Judged(State::Unsatisfied)),
    ("unreviewed", StateName::Judged(State::Unreviewed)),
    ("suspect", StateName::Judged(State::Suspect)),
    ("unguaranteed", StateName::Judged(State::Unguaranteed)),
    ("binding_stale", StateName::Judged(State::BindingStale)),
    ("accepted_with_unknowns", StateName::Informational),
];

fn parse_state(s: &str) -> Result<State, String> {
    let reason = match STATE_NAMES.iter().find(|(name, _)| *name == s) {
        Some((_, StateName::Judged(state))) => return Ok(*state),
        Some((_, StateName::Informational)) => "is informational and cannot be used",
        None => "is not a state name",
    };
    let names: Vec<&str> = STATE_NAMES
        .iter()
        .filter(|(_, kind)| matches!(kind, StateName::Judged(_)))
        .map(|(name, _)| *name)
        .collect();
    Err(format!(
        "{s:?} {reason}; expected one of: {}",
        names.join(", ")
    ))
}

fn apply(root: &std::path::Path, file: &std::path::Path) -> Exit {
    let mut ws = match workspace::load(root) {
        Ok(ws) => ws,
        Err(e) => return fail(e),
    };
    let cross_file = validate::validate(&ws);
    ws.errors.extend(cross_file);
    if !ws.errors.is_empty() {
        for e in &ws.errors {
            eprintln!("structure error: {e}");
        }
        return Exit::Findings;
    }
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) => return fail(format!("cannot read file {}: {e}", file.display())),
    };
    let mut new_uid = || {
        Uid::try_from(ulid::Ulid::generate().to_string()).expect("a generated ULID is a valid UID")
    };
    match apply::apply(root, &ws, bytes, &mut new_uid) {
        Ok(applied) => {
            let checked = match report_check(check::check(root, applied.planned)) {
                Ok(checked) => checked,
                Err(exit) => return exit,
            };
            execute_with_trace_map(root, &checked, applied.plan, applied.report)
        }
        Err(ApplyError::Structure(errors)) => {
            for e in &errors {
                eprintln!("structure error: {}: {e}", file.display());
            }
            Exit::Findings
        }
    }
}

fn load_checked(root: &std::path::Path) -> Result<Checked, Exit> {
    let ws = workspace::load(root).map_err(fail)?;
    report_check(check::check(root, ws))
}

fn report_check(checked: Result<Checked, CheckError>) -> Result<Checked, Exit> {
    match checked {
        Ok(checked) => Ok(checked),
        Err(CheckError::Strictdoc(e)) => Err(fail(e)),
        Err(CheckError::Structure(errors)) => {
            for e in &errors {
                eprintln!("structure error: {e}");
            }
            Err(Exit::Findings)
        }
    }
}

fn parse_uid(s: &str) -> Result<Uid, String> {
    Uid::try_from(s.to_string())
}

fn parse_target(s: &str) -> Result<(TargetPath, Keyword), String> {
    let (path, keyword) = s
        .split_once('#')
        .ok_or("expected `<path>#<keyword>`, with a `#` between them")?;
    Ok((
        TargetPath::try_from(path.to_string())?,
        Keyword::try_from(keyword.to_string())?,
    ))
}

fn bind(
    root: &std::path::Path,
    case_uid: &Uid,
    mode: ModeArg,
    targets: Vec<(TargetPath, Keyword)>,
) -> Exit {
    let mut checked = match load_checked(root) {
        Ok(checked) => checked,
        Err(exit) => return exit,
    };
    let request = match (mode, targets.is_empty()) {
        (ModeArg::Manual, true) => bind::Request::Manual,
        (ModeArg::Manual, false) => {
            return fail("`--target` cannot be used with `--mode manual`");
        }
        (ModeArg::Automated, true) => {
            return fail("`--mode automated` needs at least one `--target`");
        }
        (ModeArg::Automated, false) => bind::Request::Automated(targets),
    };
    let declaration = match bind::declare(&checked, case_uid, request) {
        Ok(d) => d,
        Err(e) => return fail(e),
    };
    let observed = match observe_targets(root, &declaration) {
        Ok(observed) => observed,
        Err(e) => return fail(e),
    };
    let bound = match declaration.finish(root, observed) {
        Ok(b) => b,
        Err(e) => return fail(e),
    };
    checked.set_binding(bound.binding);
    execute_with_trace_map(root, &checked, bound.plan, vec![bound.report])
}

/// 紐づけを変える書き込みと、その反映後(`checked`)の紐づけマップの書き込みを、1つの `Plan` で行う。
fn execute_with_trace_map(
    root: &std::path::Path,
    checked: &Checked,
    mut plan: Plan,
    mut report: Vec<String>,
) -> Exit {
    match trace_map_update(root, checked) {
        Ok(Some(update)) => {
            let (op, line) = update.into_write(root);
            plan.ops.push(op);
            report.push(line);
        }
        Ok(None) => {}
        Err(e) => return fail(e),
    }
    if let Err(e) = exec::execute(&plan) {
        return fail(e);
    }
    for line in &report {
        println!("{line}");
    }
    Exit::Ok
}

fn map(root: &std::path::Path, check: bool) -> Exit {
    let checked = match load_checked(root) {
        Ok(checked) => checked,
        Err(exit) => return exit,
    };
    let update = match trace_map_update(root, &checked) {
        Ok(update) => update,
        Err(e) => return fail(e),
    };
    let Some(update) = update else {
        return Exit::Ok;
    };
    if check {
        println!("{}", update.found_line());
        return Exit::Findings;
    }
    let (op, line) = update.into_write(root);
    if let Err(e) = exec::execute(&Plan { ops: vec![op] }) {
        return fail(e);
    }
    println!("{line}");
    Exit::Ok
}

fn trace_map_update(
    root: &std::path::Path,
    checked: &Checked,
) -> Result<Option<trace_map::Update>, String> {
    let file = RelPath::trace_map().under(root);
    let existing = match std::fs::read(&file) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("cannot read file {}: {e}", file.display())),
    };
    Ok(trace_map::update(checked, existing.as_deref()))
}

fn build(root: &std::path::Path, check: bool) -> Exit {
    let checked = match load_checked(root) {
        Ok(checked) => checked,
        Err(exit) => return exit,
    };
    let expected = build::expected(&checked);
    let existing = match read_generated(root) {
        Ok(existing) => existing,
        Err(e) => return fail(e),
    };
    let diffs = build::diff(&expected, &existing);
    if check {
        for d in &diffs {
            println!("{}", d.found_line());
        }
        return if diffs.is_empty() {
            Exit::Ok
        } else {
            Exit::Findings
        };
    }
    if let Err(e) = exec::execute(&build::plan(root, &diffs, &expected)) {
        return fail(e);
    }
    for d in &diffs {
        println!("{}", d.applied_line());
    }
    Exit::Ok
}

fn read_generated(
    root: &std::path::Path,
) -> Result<std::collections::BTreeMap<Uid, String>, String> {
    let dir = root.join(crate::init::MANAGED_DIR).join("generated");
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(e) => return Err(format!("cannot read directory {}: {e}", dir.display())),
    };
    let mut found = std::collections::BTreeMap::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read directory {}: {e}", dir.display()))?;
        let name = entry.file_name();
        let Some(uid) = name
            .to_str()
            .and_then(|n| n.strip_suffix(".yml"))
            .and_then(|stem| Uid::try_from(stem.to_string()).ok())
        else {
            continue;
        };
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let bytes = std::fs::read(entry.path())
            .map_err(|e| format!("cannot read file {}: {e}", entry.path().display()))?;
        found.insert(uid, String::from_utf8_lossy(&bytes).into_owned());
    }
    Ok(found)
}

fn observe_targets(
    root: &std::path::Path,
    declaration: &bind::Declaration,
) -> Result<Vec<git::Observed>, String> {
    if declaration.wanted().is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<&TargetPath> = declaration.wanted().iter().map(|(p, _)| p).collect();
    if declaration.rejects_excluded() {
        let excluded = git::excluded(root, &paths).map_err(|e| e.to_string())?;
        if let Some((path, _)) = paths.iter().zip(excluded).find(|(_, x)| *x) {
            return Err(format!("{path} is excluded by Git's ignore rules"));
        }
    }
    git::observe(root, &paths).map_err(|e| e.to_string())
}

fn review(
    root: &std::path::Path,
    uids: &[Uid],
    all_unreviewed: bool,
    all_suspect: bool,
    by: Option<&str>,
) -> Exit {
    let checked = match load_checked(root) {
        Ok(checked) => checked,
        Err(exit) => return exit,
    };
    let unobserved = judge::judge(&checked, None);
    let paths = review::targets_to_read(&checked, &unobserved, uids, all_unreviewed, all_suspect);
    let observations = match observe_paths(root, paths) {
        Ok(observations) => observations,
        Err(e) => return fail(e),
    };
    let report = if all_unreviewed {
        judge::judge(&checked, Some(&observations))
    } else {
        unobserved
    };
    let requests: Vec<Request> = uids
        .iter()
        .cloned()
        .map(Request::Named)
        .chain(
            review::selected(&report, all_unreviewed, all_suspect)
                .into_iter()
                .map(Request::Swept),
        )
        .collect();
    let reviewer = match review::reviewer_name(root, by) {
        Ok(name) => name,
        Err(e) => return fail(e),
    };
    let reviewing = match review::plan(root, &checked, &requests, &reviewer, &observations) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    if let Err(e) = exec::execute(&reviewing.plan) {
        return fail(e);
    }
    for line in &reviewing.reviewed {
        println!("{line}");
    }
    for line in &reviewing.skipped {
        eprintln!("{line}");
    }
    if reviewing.skipped.is_empty() {
        Exit::Ok
    } else {
        Exit::Findings
    }
}

fn load_checked_for_status(root: &std::path::Path, json: bool) -> Result<Checked, Exit> {
    if !json {
        return load_checked(root);
    }
    let ws = workspace::load(root).map_err(fail)?;
    match check::check(root, ws) {
        Err(CheckError::Structure(errors)) => {
            println!("{}", status_json::render_errors(&errors));
            Err(Exit::Findings)
        }
        other => report_check(other),
    }
}

fn status(root: &std::path::Path, fail_on: &[State], json: bool) -> Exit {
    let checked = match load_checked_for_status(root, json) {
        Ok(checked) => checked,
        Err(exit) => return exit,
    };
    let observations = match observe_paths(root, judge::automated_targets(&checked)) {
        Ok(observations) => observations,
        Err(e) => return fail(e),
    };
    let report = judge::judge(&checked, Some(&observations));
    if json {
        println!("{}", status_json::render(&checked, &report, &observations));
    } else {
        print_report(&report);
    }
    if fail_on.iter().any(|s| report.present().contains(s)) {
        Exit::Findings
    } else {
        Exit::Ok
    }
}

fn observe_paths(
    root: &std::path::Path,
    paths: BTreeSet<&TargetPath>,
) -> Result<judge::Observations, git::GitError> {
    let paths: Vec<&TargetPath> = paths.into_iter().collect();
    if paths.is_empty() {
        return Ok(judge::Observations::new());
    }
    let observed = git::observe(root, &paths)?;
    Ok(paths.into_iter().cloned().zip(observed).collect())
}

fn print_report(report: &judge::Report) {
    let mut listed = 0;
    for r in &report.requirements {
        let mut tags = Vec::new();
        if r.unsatisfied {
            tags.push("unsatisfied");
        }
        if r.accepted_with_unknowns {
            tags.push("accepted_with_unknowns");
        }
        let rows = feature_rows_under(report, &r.uid, RequirementIs::Rejectable);
        if tags.is_empty() && rows.is_empty() {
            continue;
        }
        listed += 1;
        if tags.is_empty() {
            println!("{}", r.id);
        } else {
            println!("{} [{}]", r.id, tags.join(", "));
        }
        for row in rows {
            println!("{row}");
        }
    }
    let known: BTreeSet<&Uid> = report.requirements.iter().map(|r| &r.uid).collect();
    let missing: BTreeSet<&Uid> = report
        .features
        .iter()
        .flat_map(|f| &f.dangling_requirements)
        .filter(|uid| !known.contains(uid))
        .collect();
    for uid in missing {
        println!("(missing requirement {uid})");
        for row in feature_rows_under(report, uid, RequirementIs::Missing) {
            println!("{row}");
        }
    }
    println!(
        "Listed {listed} of {} requirements.",
        report.requirements.len()
    );
    let manual = report
        .scenarios
        .iter()
        .filter(|s| s.verification == judge::Verification::Manual)
        .count();
    println!(
        "Manual verification: {manual} of {} scenarios.",
        report.scenarios.len()
    );
}

#[derive(PartialEq)]
enum RequirementIs {
    Rejectable,
    Missing,
}

fn feature_rows_under(
    report: &judge::Report,
    uid: &Uid,
    requirement: RequirementIs,
) -> Vec<String> {
    let mut rows = Vec::new();
    for f in &report.features {
        let mut marks = Vec::new();
        if f.unreviewed {
            marks.push("unreviewed".to_string());
        }
        if f.suspect_requirements.contains(uid) {
            marks.push(
                "suspect (the statement of the requirement differs from the reviewed one)"
                    .to_string(),
            );
        }
        if f.dangling_requirements.contains(uid) {
            marks.push(if requirement == RequirementIs::Rejectable {
                "dangling (the requirement is rejected)".to_string()
            } else {
                format!("dangling (the requirement {uid} does not exist)")
            });
        }
        if let Some(unguaranteed) = &f.unguaranteed {
            marks.push(match unguaranteed {
                judge::Unguaranteed::NoScenario => "unguaranteed (no scenario)".to_string(),
                judge::Unguaranteed::Undeclared(uids) => {
                    let uids: Vec<String> = uids.iter().map(ToString::to_string).collect();
                    format!(
                        "unguaranteed (no verification declared for scenario {})",
                        uids.join(", ")
                    )
                }
            });
        }
        let scenarios: Vec<_> = report
            .scenarios
            .iter()
            .filter(|s| s.feature == f.id)
            .collect();
        let has_scenario_state = scenarios.iter().any(|s| s.has_state());
        if (marks.is_empty() && !has_scenario_state) || !f.satisfies.contains(uid) {
            continue;
        }
        let reviewable = f.unreviewed || f.suspect_requirements.contains(uid);
        rows.push(format_row(
            &format!("  feature {}", f.id),
            &f.uid,
            reviewable,
            &marks,
        ));
        for s in scenarios.into_iter().filter(|s| s.has_state()) {
            let mut marks = Vec::new();
            if let Some(unreviewed) = &s.unreviewed {
                marks.push(format!("unreviewed ({})", unreviewed_reasons(unreviewed)));
            }
            if s.suspect {
                marks.push(
                    "suspect (the description of the feature differs from the reviewed one)"
                        .to_string(),
                );
            }
            if !s.verification.stale().is_empty() {
                let targets: Vec<String> = s
                    .verification
                    .stale()
                    .iter()
                    .map(|t| format!("{}#{}: {}", t.path, t.keyword, t.reason))
                    .collect();
                marks.push(format!("binding_stale ({})", targets.join("; ")));
            }
            let kind = match s.verification {
                judge::Verification::Undeclared => "undeclared",
                judge::Verification::Manual => "manual",
                judge::Verification::Automated { .. } => "automated",
            };
            let prefix = format!("    scenario {} ({kind})", s.id);
            rows.push(format_row(&prefix, &s.uid, true, &marks));
        }
    }
    rows
}

fn unreviewed_reasons(unreviewed: &judge::Unreviewed) -> String {
    match unreviewed {
        judge::Unreviewed::NotReviewed => "not reviewed".to_string(),
        judge::Unreviewed::Changed(changes) => {
            let reasons: Vec<String> = changes.iter().map(change_reason).collect();
            reasons.join("; ")
        }
    }
}

fn change_reason(change: &judge::Change) -> String {
    use judge::Change::*;
    match change {
        CaseRevision => "the steps or results differ from the reviewed ones".to_string(),
        Feature => "the scenario belongs to another feature than the reviewed one".to_string(),
        AuthoredBy => "authored_by differs from the reviewed one".to_string(),
        Verification { reviewed, now } => format!(
            "the verification changed from {} to {}",
            reviewed.as_str(),
            now.as_str()
        ),
        Targets => "the targets differ from the reviewed ones".to_string(),
        Content(path) => format!("the content of {path} differs from the reviewed one"),
    }
}

fn format_row(head: &str, uid: &Uid, with_uid: bool, marks: &[String]) -> String {
    let mut line = head.to_string();
    if with_uid {
        line += &format!(" [{uid}]");
    }
    if !marks.is_empty() {
        line += &format!(": {}", marks.join(", "));
    }
    line
}

fn fail(e: impl std::fmt::Display) -> Exit {
    eprintln!("error: {e}");
    Exit::InvalidInput
}
