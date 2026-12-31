use super::*;

pub(super) fn java(action: JavaCmd, as_json: bool) -> Result<(), String> {
    use horizon_launcher::java;
    match action {
        JavaCmd::List => {
            let mut all = java::mojang_runtimes(&java::runtimes_dir());
            all.extend(java::installed());
            if as_json {
                json(serde_json::json!(all));
            } else if all.is_empty() {
                println!("No Java yet. Horizon downloads Mojang's when an instance needs it.");
            } else {
                for r in &all {
                    let from = match r.source {
                        java::Source::Mojang => "Mojang's, downloaded by Horizon",
                        java::Source::Installed => "installed",
                    };
                    println!("Java {}  ({from})\n  {}", r.version, r.home.display());
                }
            }
        }
        JavaCmd::Install { java: which } => {
            let need = java::Need::named(&which)?;
            let runtime = java::install(&need, &|line| eprintln!("{line}"))?;
            if as_json {
                json(serde_json::json!(runtime));
            } else {
                println!(
                    "Java {} is ready: {}",
                    runtime.version,
                    runtime.home.display()
                );
            }
        }
    }
    Ok(())
}
pub(super) fn rust(action: RustCmd, as_json: bool) -> Result<(), String> {
    use horizon_launcher::rust_toolchain as rust;
    match action {
        RustCmd::Status => {
            let installed = rust::installed();
            let version = installed.as_ref().map(|t| t.version()).transpose()?;
            let linker = rust::linker().err();
            if as_json {
                json(serde_json::json!({
                    "pinned": rust::VERSION,
                    "host": rust::host().map(|h| h.target),
                    "installed": installed.as_ref().map(|t| t.dir.display().to_string()),
                    "version": version,
                    "linker": linker,
                }));
            } else {
                match (&installed, &version) {
                    (Some(t), Some(v)) => println!("{v} in {}", t.dir.display()),
                    _ => println!(
                        "Rust {} is not installed (`horizon-launcher rust install`).",
                        rust::VERSION
                    ),
                }
                println!(
                    "{}",
                    linker.unwrap_or_else(|| "This computer can link the game.".into())
                );
            }
        }
        RustCmd::Install => {
            let shown = std::cell::Cell::new(0);
            let toolchain = rust::install(|f| {
                let percent = (f * 100.0) as u32;
                if percent >= shown.get() + 10 {
                    shown.set(percent);
                    eprintln!("{percent}%");
                }
            })?;
            println!("{} in {}", toolchain.version()?, toolchain.dir.display());
        }
        RustCmd::Remove => {
            rust::remove()?;
            println!("Removed the launcher's Rust toolchain and Cargo home.");
        }
    }
    Ok(())
}
pub(super) fn update(check: bool, as_json: bool) -> Result<(), String> {
    let updates = backend::check_updates()?;
    if as_json && check {
        json(serde_json::json!({
            "horizon": updates.horizon.as_ref().map(|r| &r.tag),
            "launcher": updates.launcher.as_ref().and_then(|r| backend::launcher_version(&r.tag)),
            "launcher_current": backend::VERSION,
        }));
        return Ok(());
    }
    match &updates.horizon {
        None => println!("Horizon: up to date."),
        Some(r) if check => println!("Horizon: {} is available.", r.tag),
        Some(r) => {
            let tag = backend::install_tag(
                &r.tag,
                InstallMode::Update,
                progress(format!("Installing {}", r.tag)),
            )?;
            println!("Horizon: installed {tag}.");
        }
    }
    if !check {
        say_held();
    }
    match &updates.launcher {
        None => println!("Launcher: {} is up to date.", backend::VERSION),
        Some(r) => {
            let version = backend::launcher_version(&r.tag).unwrap_or_default();
            if check {
                println!(
                    "Launcher: {version} is available (this is {}).",
                    backend::VERSION
                );
            } else if !backend::self_update_allowed() {
                println!("Launcher: {version} is available; this build does not replace itself.");
            } else {
                backend::self_update(r, progress(format!("Updating the launcher to {version}")))?;
                println!("Launcher: updated to {version}. Restart the launcher to use it.");
            }
        }
    }
    Ok(())
}

/// Checks the instances held back from a newer build and says which stay where they are and why.
pub(super) fn say_held() {
    for waiting in held_update::settle() {
        eprintln!("{}", held_update::lines(&waiting).join("\n"));
    }
}

/// A sign-in kept only in this process is gone when the command ends.
fn kept_after_exit(account: &account::Account) -> Result<(), String> {
    match account::no_keychain(std::slice::from_ref(account)) {
        Some(said) => Err(format!(
            "{}'s sign-in is not saved, and this command ends now: sign in from the launcher's \
             window instead. {said}",
            account.name
        )),
        None => Ok(()),
    }
}

/// One line typed at the terminal after `prompt` (on stderr), without its line end. `echo`
/// false: what is typed isn't shown (a password); it is never printed or logged.
fn prompt_line(prompt: &str, echo: bool) -> Result<String, String> {
    use std::io::Write as _;
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let restore = if echo { None } else { echo_off() };
    let mut line = String::new();
    let read = std::io::stdin().read_line(&mut line);
    if let Some(restore) = restore {
        restore();
        eprintln!();
    }
    read.map_err(|e| e.to_string())?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

/// Turns the terminal's echo off; the function returned turns it back on. None where stdin isn't
/// a terminal (a pipe shows nothing anyway).
#[cfg(unix)]
fn echo_off() -> Option<Box<dyn FnOnce()>> {
    // SAFETY: tcgetattr/tcsetattr on stdin with a zeroed termios they fill in.
    unsafe {
        let mut term: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(libc::STDIN_FILENO, &mut term) != 0 {
            return None;
        }
        let saved = term;
        term.c_lflag &= !libc::ECHO;
        term.c_lflag |= libc::ECHONL;
        if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &term) != 0 {
            return None;
        }
        Some(Box::new(move || {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &saved);
        }))
    }
}

#[cfg(windows)]
fn echo_off() -> Option<Box<dyn FnOnce()>> {
    use windows_sys::Win32::System::Console::{
        GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_ECHO_INPUT, STD_INPUT_HANDLE,
    };
    // SAFETY: the console mode of this process's own stdin handle.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(input, &mut mode) == 0
            || SetConsoleMode(input, mode & !ENABLE_ECHO_INPUT) == 0
        {
            return None;
        }
        Some(Box::new(move || {
            SetConsoleMode(input, mode);
        }))
    }
}

#[cfg(not(any(unix, windows)))]
fn echo_off() -> Option<Box<dyn FnOnce()>> {
    None
}

/// `account …`: names and UUIDs only; tokens are never printed.
pub(super) fn account_command(action: AccountCmd, as_json: bool) -> Result<(), String> {
    let mut accounts = Accounts::load();
    let find = |accounts: &Accounts, who: &str| {
        accounts
            .find(who)
            .cloned()
            .ok_or_else(|| format!("No signed-in account {who}. See `horizon-launcher account`."))
    };
    match action {
        AccountCmd::List => {
            // Each account's secrets are under its key (TLauncher's are not under the UUID).
            let keys: Vec<String> = accounts.accounts.iter().map(|a| a.key()).collect();
            let store = (!keys.is_empty()).then(account::store);
            let statuses = store
                .map(|store| account::session::statuses(store, &keys))
                .unwrap_or_default();
            if as_json {
                json(serde_json::json!({
                    "accounts": accounts.accounts.iter().zip(statuses).map(|(a, status)| serde_json::json!({
                        "name": a.name, "uuid": a.uuid, "provider": a.provider,
                        "selected": accounts.selected.as_ref() == Some(&a.key()),
                        "authentication": status,
                    })).collect::<Vec<_>>(),
                    "sign_in_configured": account::client_id().is_some(),
                    "owner": store.is_some_and(|store| accounts.has_owner(store)),
                }));
            } else if accounts.accounts.is_empty() {
                println!(
                    "No Microsoft account signed in. Play needs one that owns Minecraft: Java \
                     Edition: horizon-launcher account sign-in"
                );
            } else {
                for (a, status) in accounts.accounts.iter().zip(statuses) {
                    let mark = if accounts.selected.as_ref() == Some(&a.key()) {
                        "*"
                    } else {
                        " "
                    };
                    if cfg!(target_os = "macos")
                        && status.state == account::session::State::SignInRequired
                    {
                        println!("{mark} {}  {}  {}", a.name, a.uuid, status.message);
                        continue;
                    }
                    let why = match status.state {
                        account::session::State::Retry => format!(": {}", status.message),
                        _ => String::new(),
                    };
                    let kind = if a.is_tlauncher() {
                        format!("  {}", tr("TLauncher account"))
                    } else {
                        String::new()
                    };
                    println!(
                        "{mark} {}  {}  {}{kind}{why}",
                        a.name,
                        a.uuid,
                        status.label()
                    );
                }
                if !accounts.has_owner(store.expect("accounts were listed")) {
                    println!(
                        "{} {}",
                        account::NoOwner::default(),
                        tr(backend::SIGN_IN_HINT)
                    );
                }
            }
        }
        AccountCmd::Refresh { who } => {
            let status =
                account::session::refresh(&who)?.after_this_process(account::take_unsaved());
            if as_json {
                json(serde_json::to_value(&status).map_err(|e| e.to_string())?);
            } else if status.state != account::session::State::Ready {
                return Err(format!("{}: {}", status.label(), status.message));
            } else {
                println!("{}: {}", status.label(), status.message);
            }
        }
        AccountCmd::SignIn { target: Some(who) } => {
            let a = find(&accounts, &who)?;
            if a.is_tlauncher() {
                return Err(tr(
                    "That is a TLauncher account: sign it in again with `horizon-launcher account tlauncher`.",
                )
                .to_string());
            }
            let sign_in = account::SignIn::start_for(a.clone());
            let mut shown = false;
            let signed_in = loop {
                match sign_in.state() {
                    account::SignInState::Code(code) if !shown => {
                        shown = true;
                        if as_json {
                            json(serde_json::json!({
                                "link": code.verification_uri,
                                "code": code.user_code,
                            }));
                        } else {
                            eprintln!(
                                "To sign {} in again, open {} in a browser and enter the code {}",
                                a.name, code.verification_uri, code.user_code
                            );
                        }
                    }
                    account::SignInState::Done(result) => break result?,
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            };
            kept_after_exit(&signed_in)?;
            if as_json {
                json(serde_json::json!({ "signed_in": signed_in.uuid }));
            } else {
                println!("Signed in as {} again.", signed_in.name);
            }
        }
        AccountCmd::SignIn { target: None } => {
            // Through `SignIn` like the targeted path: it reloads the accounts
            // under the account lock when the browser approves, so accounts
            // signed in/out or selected meanwhile (GUI, another CLI) survive.
            // Adding to the copy loaded at entry here would save it stale.
            let sign_in = account::SignIn::start();
            let mut shown = false;
            let signed_in = loop {
                match sign_in.state() {
                    account::SignInState::Code(code) if !shown => {
                        shown = true;
                        eprintln!(
                            "To sign in, open {} in a browser and enter the code {}",
                            code.verification_uri, code.user_code
                        );
                    }
                    account::SignInState::Done(result) => break result?,
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            };
            kept_after_exit(&signed_in)?;
            println!("Signed in as {}.", signed_in.name);
        }
        AccountCmd::Tlauncher => {
            let username = prompt_line(&tr("TLauncher username or email: "), true)?;
            // Read with echo off and dropped as soon as the sign-in thread has it.
            let password = prompt_line(&tr("TLauncher password: "), false)?;
            let sign_in = account::SignIn::start_tlauncher(username, password);
            let signed_in = loop {
                if let account::SignInState::Done(result) = sign_in.state() {
                    break result.map_err(|e| tr(&e).to_string())?;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            };
            kept_after_exit(&signed_in)?;
            if as_json {
                json(serde_json::json!({ "signed_in": signed_in.uuid }));
            } else {
                println!(
                    "{}",
                    trf(
                        "Signed in as {name} with TLauncher.",
                        &[("name", &signed_in.name)]
                    )
                );
            }
        }
        AccountCmd::SignOut { who } => {
            let a = find(&accounts, &who)?;
            Accounts::sign_out(account::store(), &a.key())?;
            println!("Signed out {}.", a.name);
        }
        AccountCmd::Select { who } => {
            let a = find(&accounts, &who)?;
            accounts.play_as(&a.key())?;
            accounts.save()?;
            println!("The game plays as {}.", a.name);
        }
    }
    Ok(())
}
/// What a bug report says first when a newer launcher is out (#18631).
pub(super) fn old_launcher_note() -> Option<String> {
    use horizon_launcher::bug_report;
    bug_report::old_launcher_note(backend::VERSION, bug_report::newer_launcher().as_deref())
}

/// `data`: the same consent as Settings → Data collection.
pub(super) fn data(action: DataCmd, as_json: bool) -> Result<(), String> {
    use horizon_launcher::telemetry;
    let review =
        |item: &horizon_telemetry::Item, yes: bool, note: Option<String>| -> Result<bool, String> {
            println!(
                "{}",
                serde_json::to_string_pretty(item).map_err(|e| e.to_string())?
            );
            if let Some(note) = note {
                eprintln!("{note}");
            }
            if yes {
                return Ok(true);
            }
            if !std::io::stdin().is_terminal() {
                return Err("Add --yes to send it without asking.".into());
            }
            eprint!("Send this? [y/N] ");
            let mut line = String::new();
            std::io::stdin()
                .read_line(&mut line)
                .map_err(|e| e.to_string())?;
            Ok(line.trim().eq_ignore_ascii_case("y"))
        };
    match action {
        DataCmd::Status => {
            let status = telemetry::status_json();
            if as_json {
                json(status);
                return Ok(());
            }
            let consent = telemetry::consent();
            if consent.needs_asking() {
                println!("Not answered yet: nothing is collected.");
            }
            for (kind, name, _, _) in telemetry::SWITCHES {
                let on = consent.allows(kind);
                println!("{name}: {}", if on { "on" } else { "off" });
            }
            println!("Waiting to be sent: {}", status["waiting"]);
            match horizon_telemetry::endpoint() {
                Some(url) => println!("Server: {url}"),
                None => println!("Server: turned off (HORIZON_TELEMETRY_URL=off), nothing is sent"),
            }
        }
        DataCmd::Allow { kinds } => {
            telemetry::set(&telemetry::parse_kinds(&kinds)?, true)?;
            return data(DataCmd::Status, as_json);
        }
        DataCmd::Deny { kinds } => {
            telemetry::set(&telemetry::parse_kinds(&kinds)?, false)?;
            return data(DataCmd::Status, as_json);
        }
        DataCmd::Show => {
            let (what, text) = telemetry::preview();
            eprintln!("{what}");
            println!("{text}");
        }
        DataCmd::Delete => println!("{}", telemetry::delete_my_data()?),
        DataCmd::Send => println!("{:?}", telemetry::send()),
        DataCmd::Bug { text, log, yes } => {
            telemetry::ensure_allowed(horizon_telemetry::Kind::Bug)?;
            let item = telemetry::bug_report(&text, log)?;
            if review(&item, yes, old_launcher_note())? {
                println!("{}", telemetry::submit(&item)?);
            }
        }
        DataCmd::Benchmark { file, yes } => {
            telemetry::ensure_allowed(horizon_telemetry::Kind::Benchmark)?;
            let item = telemetry::benchmark_report(&file)?;
            if review(&item, yes, None)? {
                println!("{}", telemetry::submit(&item)?);
            }
        }
    }
    Ok(())
}
pub(super) fn servers(action: ServersCmd, as_json: bool) -> Result<(), String> {
    use horizon_launcher::servers::{self, NewServer, World};
    let find = |which: &str| {
        servers::list()
            .into_iter()
            .find(|e| e.name == which || e.dir == std::path::Path::new(which))
            .ok_or_else(|| {
                format!("No server called {which}: `horizon-launcher servers` lists them")
            })
    };
    match action {
        ServersCmd::List => {
            let list = servers::list();
            if as_json {
                json(serde_json::Value::Array(
                    list.iter()
                        .map(|e| {
                            serde_json::json!({
                                "name": e.name, "dir": e.dir,
                                "phase": servers::status(&e.dir).phase,
                            })
                        })
                        .collect(),
                ));
            } else if list.is_empty() {
                println!("No server yet: horizon-launcher servers create --accept-eula");
            }
            for e in list.iter().filter(|_| !as_json) {
                println!(
                    "{}  ({}): {}",
                    e.name,
                    e.dir.display(),
                    servers::status(&e.dir).phase
                );
            }
        }
        ServersCmd::Create {
            name,
            seed,
            copy_world,
            mode,
            difficulty,
            max_players,
            open,
            offline,
            check_accounts: _,
            players,
            version,
            accept_eula,
        } => {
            let spec = NewServer {
                name,
                world: match copy_world {
                    Some(dir) => World::Copy(dir),
                    None => World::New {
                        seed: seed.unwrap_or_default(),
                    },
                },
                game_mode: mode,
                difficulty,
                max_players,
                friends_only: !open,
                check_accounts: !offline,
                players,
                eula: accept_eula,
            };
            let tag = backend::resolve_version(version.as_deref()).ok();
            let entry = servers::create(&spec, tag.as_deref(), &|l| eprintln!("{l}"))
                .map_err(|p| p.message)?;
            if as_json {
                json(serde_json::json!({ "name": entry.name, "dir": entry.dir }));
            } else {
                println!("Created {} in {}", entry.name, entry.dir.display());
            }
        }
        ServersCmd::SetUp { version } => {
            let tag = backend::resolve_version(version.as_deref())?;
            servers::set_up(&tag).map_err(|error| error.message)?;
            println!(
                "Servers run Horizon {}",
                servers::runtime_release().unwrap_or(tag)
            );
        }
        ServersCmd::Run { server, args } => {
            let entry = find(&server)?;
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let status = servers::command(&entry.dir, &args)?
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err(format!("horizon-server exited with {status}"));
            }
        }
        ServersCmd::Forget { server } => {
            let entry = find(&server)?;
            servers::forget(&entry.dir)?;
            println!(
                "{} is off the list; its folder stays in {}",
                entry.name,
                entry.dir.display()
            );
        }
    }
    Ok(())
}
