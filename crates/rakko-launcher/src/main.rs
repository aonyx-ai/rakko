//! Spike: starts a prebuilt harness, or builds one.
//!
//! Throwaway code. It computes a key over the inputs of the harness, looks for
//! a binary under that key in a per-user cache and then in an OCI registry,
//! checks the origin of a download through the GitHub API, and falls back to
//! `cargo build`.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;
use std::{env, fs};

use sha2::{Digest, Sha256};

const FORMAT: &str = "rakko-launcher-spike-v1";
/// The launcher builds with a profile of its own and pins every setting of it
/// that changes the output, so that a `[profile.dev]` in a personal cargo
/// configuration does not change the binary (or the key).
const PROFILE: &str = "rakko-harness";
const PROFILE_SETTINGS: &[&str] = &[
    "inherits=\"dev\"",
    "opt-level=0",
    "debug=0",
    "strip=\"none\"",
    "debug-assertions=true",
    "overflow-checks=true",
    "lto=false",
    "panic=\"unwind\"",
    "incremental=true",
    "codegen-units=256",
    "rpath=false",
];
const USER_AGENT: &str = "rakko-launcher-spike (https://github.com/aonyx-ai/rakko)";
const KEY_ANNOTATION: &str = "dev.aonyx.rakko.harness.key";

#[derive(PartialEq)]
enum Mode {
    Run,
    Hash,
    Build,
    Verify,
}

struct Opts {
    mode: Mode,
    manifest: PathBuf,
    remote: Option<String>,
    origin_repo: Option<String>,
    origin_branch: Option<String>,
    origin_workflow: Option<String>,
    explain: bool,
    args: Vec<OsString>,
}

fn parse_args() -> Opts {
    let mut raw: VecDeque<OsString> = env::args_os().skip(1).collect();
    let mut opts = Opts {
        mode: Mode::Run,
        manifest: PathBuf::from("tools/rakko/Cargo.toml"),
        remote: None,
        origin_repo: None,
        origin_branch: None,
        origin_workflow: None,
        explain: false,
        args: Vec::new(),
    };
    match raw.front().and_then(|a| a.to_str()) {
        Some("hash") => {
            opts.mode = Mode::Hash;
            raw.pop_front();
        }
        Some("verify") => {
            opts.mode = Mode::Verify;
            raw.pop_front();
        }
        Some("build") => {
            opts.mode = Mode::Build;
            raw.pop_front();
        }
        _ => {}
    }
    while let Some(arg) = raw.pop_front() {
        let s = arg.to_string_lossy().into_owned();
        let mut value = || raw.pop_front().map(|v| v.to_string_lossy().into_owned());
        match s.as_str() {
            "--" => {
                opts.args = raw.drain(..).collect();
                break;
            }
            "--manifest-path" => opts.manifest = PathBuf::from(value().unwrap()),
            "--remote" => opts.remote = value(),
            "--origin-repo" => opts.origin_repo = value(),
            "--origin-branch" => opts.origin_branch = value(),
            "--origin-workflow" => opts.origin_workflow = value(),
            "--explain" => opts.explain = true,
            other => panic!("unknown launcher argument {other}"),
        }
    }
    opts
}

fn main() -> ExitCode {
    let start = Instant::now();
    let opts = parse_args();
    if opts.mode == Mode::Verify {
        // Spike only: checks the origin of a manifest digest, given after `--`.
        let digest = opts.args[0].to_string_lossy().into_owned();
        let token = github_token();
        let token_ms = start.elapsed().as_millis();
        let client = reqwest::blocking::Client::builder().user_agent(USER_AGENT).build().unwrap();
        let verdict = verify_origin(&client, token.as_deref(), &opts, &digest);
        println!("{verdict:?} (token {token_ms} ms, verify {} ms)", start.elapsed().as_millis() - token_ms);
        return ExitCode::SUCCESS;
    }
    let manifest = canonical(&opts.manifest);
    let harness_dir = manifest.parent().unwrap().to_path_buf();

    let key = compute_key(&harness_dir, opts.explain);
    let hash_ms = start.elapsed().as_millis();

    if opts.mode == Mode::Hash {
        println!("{}", key.hash);
        if opts.explain {
            for line in &key.explain {
                println!("  {line}");
            }
            println!(
                "  hashed {} files ({} bytes) in {} local packages, {} locked packages, in {} ms",
                key.files,
                key.bytes,
                key.locals,
                key.locked,
                hash_ms
            );
        }
        return ExitCode::SUCCESS;
    }

    let cache = cache_root().join(&key.hash);
    let binary = cache.join(format!("harness{}", env::consts::EXE_SUFFIX));
    let force_build = env::var_os("RAKKO_LAUNCHER_BUILD").is_some_and(|v| v != "0")
        || opts.mode == Mode::Build;

    let source;
    if !force_build && binary.is_file() {
        source = "local cache".to_string();
    } else {
        let fetched = if force_build {
            Err("local build forced".to_string())
        } else {
            match &opts.remote {
                Some(remote) if remote == "github-artifacts" => {
                    fetch_artifact(&opts, &key.hash, &cache)
                }
                Some(remote) => fetch_remote(remote, &opts, &key.hash, &cache, &binary),
                None => Err("no remote configured".to_string()),
            }
        };
        match fetched {
            Ok(desc) => source = desc,
            Err(reason) => {
                eprintln!("rakko-launcher: no usable remote binary ({reason}), building locally");
                if env::var_os("RAKKO_LAUNCHER_SPIKE_NO_BUILD").is_some() {
                    return ExitCode::from(3);
                }
                let build_start = Instant::now();
                let built = cargo_build(&manifest, &harness_dir);
                store(&cache, &built, &format!("local build at {}", built.display()));
                source = format!("local build ({} ms)", build_start.elapsed().as_millis());
            }
        }
    }

    let short = &key.hash[..12];
    let total = start.elapsed().as_millis();
    if opts.mode == Mode::Build {
        println!("{}\t{}", key.hash, binary.display());
        eprintln!("rakko-launcher: harness {short} from {source} (hash {hash_ms} ms, total {total} ms)");
        return ExitCode::SUCCESS;
    }
    eprintln!("rakko-launcher: harness {short} from {source} (hash {hash_ms} ms, total {total} ms)");
    run(&binary, &opts.args)
}

// ---------------------------------------------------------------------------
// Key

struct Key {
    hash: String,
    explain: Vec<String>,
    files: usize,
    bytes: u64,
    locals: usize,
    locked: usize,
}

struct KeyHasher {
    inner: Sha256,
    explain: Option<Vec<String>>,
}

impl KeyHasher {
    fn add(&mut self, label: &str, bytes: &[u8]) {
        self.inner.update((label.len() as u64).to_le_bytes());
        self.inner.update(label.as_bytes());
        self.inner.update((bytes.len() as u64).to_le_bytes());
        self.inner.update(bytes);
        if let Some(explain) = &mut self.explain {
            let digest = hex(&Sha256::digest(bytes));
            explain.push(format!("{label}: {}", &digest[..12]));
        }
    }
}

struct Local {
    dir: PathBuf,
    /// Lockfile names of the non-dev dependencies that the manifest declares.
    deps: BTreeSet<String>,
}

fn compute_key(harness_dir: &Path, explain: bool) -> Key {
    let mut h = KeyHasher {
        inner: Sha256::new(),
        explain: explain.then(Vec::new),
    };
    h.add("format", FORMAT.as_bytes());
    h.add("profile", format!("{PROFILE} {PROFILE_SETTINGS:?}").as_bytes());

    // Toolchain and target triple: `rustc -vV` gives both, for the toolchain
    // that the environment selects (mise sets RUSTUP_TOOLCHAIN).
    let rustc = Command::new("rustc")
        .arg("-vV")
        .current_dir(harness_dir)
        .output()
        .expect("rustc -vV");
    h.add("rustc -vV", &rustc.stdout);

    // Local packages, found through the path dependencies of the manifests.
    let (locals, ws_refs) = discover_locals(harness_dir);
    let mut files = 0;
    let mut bytes = 0;
    for (name, local) in &locals {
        let (digest, n, b) = hash_dir(&local.dir);
        files += n;
        bytes += b;
        h.add(&format!("local package {name} ({n} files)"), &digest);
    }

    // The sections of each workspace root that a member inherits.
    let lock_root = harness_dir
        .ancestors()
        .find(|d| d.join("Cargo.lock").is_file())
        .expect("Cargo.lock")
        .to_path_buf();
    for (ws_root, keys) in &ws_refs {
        let doc = read_toml(&ws_root.join("Cargo.toml"));
        let ws = doc.get("workspace").cloned().unwrap_or_else(|| toml::Value::Table(toml::Table::new()));
        let mut picked = toml::Table::new();
        for section in ["package", "lints"] {
            if let Some(v) = ws.get(section) {
                picked.insert(section.into(), v.clone());
            }
        }
        let mut deps = toml::Table::new();
        for k in keys {
            if let Some(v) = ws.get("dependencies").and_then(|d| d.get(k)) {
                deps.insert(k.clone(), v.clone());
            }
        }
        picked.insert("dependencies".into(), toml::Value::Table(deps));
        if ws_root == &lock_root {
            for section in ["profile", "patch", "replace"] {
                if let Some(v) = doc.get(section) {
                    picked.insert(section.into(), v.clone());
                }
            }
        }
        let rel = ws_root
            .strip_prefix(&lock_root)
            .map(slash)
            .unwrap_or_else(|_| "<outside>".into());
        h.add(&format!("workspace root {rel}"), toml::to_string(&picked).unwrap().as_bytes());
    }
    if !ws_refs.contains_key(&lock_root) {
        let doc = read_toml(&lock_root.join("Cargo.toml"));
        let mut picked = toml::Table::new();
        for section in ["profile", "patch", "replace"] {
            if let Some(v) = doc.get(section) {
                picked.insert(section.into(), v.clone());
            }
        }
        h.add("lock root profile/patch", toml::to_string(&picked).unwrap().as_bytes());
    }

    // The registry and git packages that the harness reaches in the lockfile.
    let locked = locked_subgraph(&lock_root.join("Cargo.lock"), &locals);
    h.add(
        &format!("locked packages ({})", locked.len()),
        locked.join("\n").as_bytes(),
    );

    // Cargo configuration that can change the output.
    let mut config = String::new();
    let mut config_files: Vec<PathBuf> = harness_dir
        .ancestors()
        .flat_map(|d| [d.join(".cargo/config.toml"), d.join(".cargo/config")])
        .collect();
    if let Some(home) = cargo_home() {
        config_files.push(home.join("config.toml"));
        config_files.push(home.join("config"));
    }
    for file in config_files.iter().filter(|f| f.is_file()) {
        let doc = read_toml(file);
        let mut picked = toml::Table::new();
        for section in ["target", "unstable", "env", "patch"] {
            if let Some(v) = doc.get(section) {
                picked.insert(section.into(), v.clone());
            }
        }
        for key in ["rustflags", "target"] {
            if let Some(v) = doc.get("build").and_then(|b| b.get(key)) {
                picked.insert(format!("build.{key}"), v.clone());
            }
        }
        config.push_str(&toml::to_string(&picked).unwrap());
    }
    h.add("cargo config (output keys)", config.as_bytes());

    // Environment that can change the output.
    let mut vars: Vec<(String, String)> = env::vars()
        .filter(|(k, _)| {
            matches!(
                k.as_str(),
                "RUSTFLAGS"
                    | "CARGO_ENCODED_RUSTFLAGS"
                    | "CARGO_BUILD_RUSTFLAGS"
                    | "CARGO_BUILD_TARGET"
                    | "RUSTC_BOOTSTRAP"
            ) || k.starts_with("CARGO_PROFILE_")
                || (k.starts_with("CARGO_TARGET_") && k != "CARGO_TARGET_DIR")
        })
        .collect();
    vars.sort();
    let vars = vars
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");
    h.add("environment", vars.as_bytes());

    Key {
        hash: hex(&h.inner.finalize()),
        explain: h.explain.unwrap_or_default(),
        files,
        bytes,
        locals: locals.len(),
        locked: locked.len(),
    }
}

fn discover_locals(
    harness_dir: &Path,
) -> (BTreeMap<String, Local>, BTreeMap<PathBuf, BTreeSet<String>>) {
    let mut locals = BTreeMap::new();
    let mut ws_refs: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([harness_dir.to_path_buf()]);
    while let Some(dir) = queue.pop_front() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        let doc = read_toml(&dir.join("Cargo.toml"));
        let name = doc["package"]["name"].as_str().unwrap().to_string();
        let ws_root = dir
            .ancestors()
            .find(|d| {
                let m = d.join("Cargo.toml");
                m.is_file() && read_toml(&m).contains_key("workspace")
            })
            .map(Path::to_path_buf);
        let ws_doc = ws_root.as_ref().map(|r| read_toml(&r.join("Cargo.toml")));
        if let Some(root) = &ws_root {
            ws_refs.entry(root.clone()).or_default();
        }

        let mut tables: Vec<&toml::Table> = Vec::new();
        for t in ["dependencies", "build-dependencies"] {
            if let Some(tab) = doc.get(t).and_then(|v| v.as_table()) {
                tables.push(tab);
            }
        }
        if let Some(targets) = doc.get("target").and_then(|v| v.as_table()) {
            for cfg in targets.values() {
                for t in ["dependencies", "build-dependencies"] {
                    if let Some(tab) = cfg.get(t).and_then(|v| v.as_table()) {
                        tables.push(tab);
                    }
                }
            }
        }

        let mut deps = BTreeSet::new();
        for table in tables {
            for (key, spec) in table {
                let mut pkg = spec
                    .get("package")
                    .and_then(|v| v.as_str())
                    .unwrap_or(key)
                    .to_string();
                let mut path = spec
                    .get("path")
                    .and_then(|v| v.as_str())
                    .map(|p| dir.join(p));
                if spec.get("workspace").and_then(|v| v.as_bool()) == Some(true) {
                    let root = ws_root.as_ref().expect("workspace dependency without workspace");
                    ws_refs.entry(root.clone()).or_default().insert(key.clone());
                    let ws_dep = &ws_doc.as_ref().unwrap()["workspace"]["dependencies"][key];
                    if let Some(p) = ws_dep.get("package").and_then(|v| v.as_str()) {
                        pkg = p.to_string();
                    }
                    path = ws_dep
                        .get("path")
                        .and_then(|v| v.as_str())
                        .map(|p| root.join(p));
                }
                deps.insert(pkg);
                if let Some(p) = path {
                    queue.push_back(canonical(&p));
                }
            }
        }
        locals.insert(name, Local { dir, deps });
    }
    (locals, ws_refs)
}

/// Hashes every file of a package directory that git does not ignore,
/// without nested packages and target directories.
fn hash_dir(dir: &Path) -> (Vec<u8>, usize, u64) {
    let root = dir.to_path_buf();
    let walker = ignore::WalkBuilder::new(dir)
        .hidden(false)
        .sort_by_file_name(|a, b| a.cmp(b))
        .filter_entry(move |e| {
            let p = e.path();
            if p == root {
                return true;
            }
            let name = e.file_name();
            if name == ".git" || name == "target" {
                return false;
            }
            !(e.file_type().is_some_and(|t| t.is_dir()) && p.join("Cargo.toml").is_file())
        })
        .build();
    let mut h = Sha256::new();
    let mut files = 0;
    let mut bytes = 0;
    for entry in walker {
        let entry = entry.unwrap();
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let rel = slash(entry.path().strip_prefix(dir).unwrap());
        let content = fs::read(entry.path()).unwrap();
        h.update(rel.as_bytes());
        h.update([0]);
        h.update((content.len() as u64).to_le_bytes());
        h.update(&content);
        files += 1;
        bytes += content.len() as u64;
    }
    (h.finalize().to_vec(), files, bytes)
}

struct LockPkg {
    name: String,
    version: String,
    source: Option<String>,
    checksum: Option<String>,
    deps: Vec<String>,
}

fn locked_subgraph(lockfile: &Path, locals: &BTreeMap<String, Local>) -> Vec<String> {
    let doc = read_toml(lockfile);
    let pkgs: Vec<LockPkg> = doc["package"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| LockPkg {
            name: p["name"].as_str().unwrap().into(),
            version: p["version"].as_str().unwrap().into(),
            source: p.get("source").and_then(|v| v.as_str()).map(Into::into),
            checksum: p.get("checksum").and_then(|v| v.as_str()).map(Into::into),
            deps: p
                .get("dependencies")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(|d| d.as_str().unwrap().to_string()).collect())
                .unwrap_or_default(),
        })
        .collect();
    let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, p) in pkgs.iter().enumerate() {
        by_name.entry(&p.name).or_default().push(i);
    }
    let resolve = |dep: &str| -> usize {
        let mut parts = dep.splitn(3, ' ');
        let name = parts.next().unwrap();
        let version = parts.next();
        let source = parts.next().map(|s| s.trim_matches(|c| c == '(' || c == ')'));
        *by_name[name]
            .iter()
            .find(|&&i| {
                version.is_none_or(|v| pkgs[i].version == v)
                    && source.is_none_or(|s| pkgs[i].source.as_deref() == Some(s))
            })
            .unwrap_or_else(|| panic!("unresolved lockfile dependency {dep}"))
    };

    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::new();
    for (name, local) in locals {
        let i = *by_name[name.as_str()]
            .iter()
            .find(|&&i| pkgs[i].source.is_none())
            .unwrap();
        for dep in &pkgs[i].deps {
            let dep_name = dep.split(' ').next().unwrap();
            if local.deps.contains(dep_name) {
                queue.push_back(resolve(dep));
            }
        }
    }
    while let Some(i) = queue.pop_front() {
        if pkgs[i].source.is_none() || !seen.insert(i) {
            continue;
        }
        for dep in &pkgs[i].deps {
            queue.push_back(resolve(dep));
        }
    }
    let mut lines: Vec<String> = seen
        .into_iter()
        .map(|i| {
            let p = &pkgs[i];
            format!(
                "{} {} {} {}",
                p.name,
                p.version,
                p.source.as_deref().unwrap_or(""),
                p.checksum.as_deref().unwrap_or("")
            )
        })
        .collect();
    lines.sort();
    lines
}

// ---------------------------------------------------------------------------
// Local build and cache

fn cargo_build(manifest: &Path, harness_dir: &Path) -> PathBuf {
    let mut cmd = Command::new("cargo");
    cmd.args(["build", "--quiet", "--message-format=json-render-diagnostics", "--profile", PROFILE]);
    for setting in PROFILE_SETTINGS {
        cmd.arg("--config").arg(format!("profile.{PROFILE}.{setting}"));
    }
    let output = cmd
        .arg("--manifest-path")
        .arg(manifest)
        .current_dir(harness_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .expect("cargo build");
    if !output.status.success() {
        eprintln!("rakko-launcher: cargo build failed");
        std::process::exit(output.status.code().unwrap_or(101));
    }
    let manifest_str = manifest.to_string_lossy();
    let mut executable = None;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if msg["reason"] == "compiler-artifact"
            && msg["manifest_path"].as_str() == Some(&*manifest_str)
            && let Some(exe) = msg["executable"].as_str()
        {
            executable = Some(PathBuf::from(exe));
        }
    }
    executable.expect("cargo build produced no executable for the harness")
}

fn store(cache: &Path, from: &Path, origin: &str) {
    let parent = cache.parent().unwrap();
    fs::create_dir_all(parent).unwrap();
    let tmp = parent.join(format!(
        ".{}.tmp-{}",
        cache.file_name().unwrap().to_string_lossy(),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::copy(from, tmp.join(format!("harness{}", env::consts::EXE_SUFFIX))).unwrap();
    fs::write(tmp.join("origin"), origin).unwrap();
    let _ = fs::remove_dir_all(cache);
    if fs::rename(&tmp, cache).is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
}

fn cache_root() -> PathBuf {
    if let Some(dir) = env::var_os("RAKKO_HARNESS_CACHE") {
        return PathBuf::from(dir);
    }
    let base = if cfg!(windows) {
        PathBuf::from(env::var_os("LOCALAPPDATA").unwrap())
    } else if cfg!(target_os = "macos") {
        PathBuf::from(env::var_os("HOME").unwrap()).join("Library/Caches")
    } else if let Some(xdg) = env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(xdg)
    } else {
        PathBuf::from(env::var_os("HOME").unwrap()).join(".cache")
    };
    base.join("rakko").join("harness")
}

fn cargo_home() -> Option<PathBuf> {
    env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).map(|h| PathBuf::from(h).join(".cargo")))
}

// ---------------------------------------------------------------------------
// Remote

fn github_token() -> Option<String> {
    for var in ["GITHUB_TOKEN", "GH_TOKEN"] {
        if let Ok(t) = env::var(var)
            && !t.is_empty()
        {
            return Some(t);
        }
    }
    let out = Command::new("gh").args(["auth", "token"]).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn fetch_remote(
    remote: &str,
    opts: &Opts,
    hash: &str,
    cache: &Path,
    binary: &Path,
) -> Result<String, String> {
    let start = Instant::now();
    let (registry, repo) = remote.split_once('/').ok_or("remote has no repository")?;
    let token = github_token();
    let token_ms = start.elapsed().as_millis();
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;

    let mut req = client.get(format!(
        "https://{registry}/token?scope=repository:{repo}:pull&service={registry}"
    ));
    if let Some(t) = &token {
        req = req.basic_auth("rakko-launcher", Some(t));
    }
    let resp = req.send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("registry token request: HTTP {}", resp.status()));
    }
    let bearer = json(resp)?["token"]
        .as_str()
        .ok_or("registry gave no token")?
        .to_string();

    // Spike only: read another tag, to show what the checks refuse.
    let tag = env::var("RAKKO_LAUNCHER_SPIKE_TAG").unwrap_or_else(|_| hash.to_string());
    let resp = client
        .get(format!("https://{registry}/v2/{repo}/manifests/{tag}"))
        .bearer_auth(&bearer)
        .header("Accept", "application/vnd.oci.image.manifest.v1+json")
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("no remote binary for this key".into());
    }
    if !resp.status().is_success() {
        return Err(format!("manifest request: HTTP {}", resp.status()));
    }
    let manifest_bytes = resp.bytes().map_err(|e| e.to_string())?;
    let manifest_digest = hex(&Sha256::digest(&manifest_bytes));
    let manifest: serde_json::Value =
        serde_json::from_slice(&manifest_bytes).map_err(|e| e.to_string())?;
    if manifest["annotations"][KEY_ANNOTATION].as_str() != Some(hash) {
        return Err("manifest is for another key".into());
    }
    let layer = &manifest["layers"][0];
    let layer_digest = layer["digest"].as_str().ok_or("manifest has no layer")?;
    let manifest_ms = start.elapsed().as_millis();

    let origin = verify_origin(&client, token.as_deref(), opts, &manifest_digest)?;
    let verify_ms = start.elapsed().as_millis();

    let mut resp = client
        .get(format!("https://{registry}/v2/{repo}/blobs/{layer_digest}"))
        .bearer_auth(&bearer)
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("blob request: HTTP {}", resp.status()));
    }
    let mut blob = Vec::new();
    resp.read_to_end(&mut blob).map_err(|e| e.to_string())?;
    if format!("sha256:{}", hex(&Sha256::digest(&blob))) != layer_digest {
        return Err("blob does not match its digest".into());
    }
    let content = if layer["mediaType"].as_str().is_some_and(|m| m.ends_with("+gzip")) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(&blob[..])
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
        out
    } else {
        blob.clone()
    };
    let download_ms = start.elapsed().as_millis();

    let tmp = cache.with_extension(format!("dl-{}", std::process::id()));
    fs::create_dir_all(cache.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&tmp, &content).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).unwrap();
    }
    store(cache, &tmp, &format!("download of {remote}:{hash}, vouched for by {origin}"));
    let _ = fs::remove_file(&tmp);
    debug_assert!(binary.is_file());
    Ok(format!(
        "download ({} KiB; token {token_ms} ms, manifest {} ms, verify {} ms, blob {} ms; {origin})",
        blob.len() / 1024,
        manifest_ms - token_ms,
        verify_ms - manifest_ms,
        download_ms - verify_ms
    ))
}

fn github_api<'a>(
    client: &'a reqwest::blocking::Client,
    token: Option<&'a str>,
    repo: &'a str,
) -> impl Fn(String) -> Result<serde_json::Value, String> + 'a {
    move |path: String| {
        let url = if path.starts_with("https://") {
            path.clone()
        } else {
            format!("https://api.github.com/repos/{repo}/{path}")
        };
        let mut req = client
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        let resp = req.send().map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("GitHub API {path}: HTTP {}", resp.status()));
        }
        json(resp)
    }
}

struct Origin<'a> {
    repo: &'a str,
    branch: &'a str,
    workflow: &'a str,
}

fn origin(opts: &Opts) -> Result<Origin<'_>, String> {
    Ok(Origin {
        repo: opts.origin_repo.as_deref().ok_or("no origin repository configured")?,
        branch: opts.origin_branch.as_deref().ok_or("no origin branch configured")?,
        workflow: opts.origin_workflow.as_deref().ok_or("no origin workflow configured")?,
    })
}

/// Checks that an artifact comes from a push run of the publishing workflow
/// on the trusted branch, at a commit that the branch contains.
fn check_run(
    api: &dyn Fn(String) -> Result<serde_json::Value, String>,
    origin: &Origin<'_>,
    artifact: &serde_json::Value,
) -> Result<String, String> {
    let run_id = artifact["workflow_run"]["id"].as_u64().unwrap_or(0);
    if artifact["workflow_run"]["head_branch"].as_str() != Some(origin.branch) {
        return Err(format!("run {run_id} is not on {}", origin.branch));
    }
    let run = api(format!("actions/runs/{run_id}"))?;
    if run["event"] != "push" || run["path"].as_str() != Some(origin.workflow) {
        return Err(format!("run {run_id} is a {} run of {}", run["event"], run["path"]));
    }
    let sha = run["head_sha"].as_str().unwrap_or("");
    let compare = api(format!("compare/{}...{sha}", origin.branch))?;
    if !matches!(compare["status"].as_str(), Some("identical" | "behind")) {
        return Err(format!("commit {sha} of run {run_id} is not on {}", origin.branch));
    }
    Ok(format!("run {}", run["html_url"].as_str().unwrap_or("?")))
}

/// Checks that a run of the publishing workflow, on the trusted branch and
/// started by a push, uploaded an artifact whose name carries the digest of
/// the manifest. Only that run can create such an artifact.
fn verify_origin(
    client: &reqwest::blocking::Client,
    token: Option<&str>,
    opts: &Opts,
    manifest_digest: &str,
) -> Result<String, String> {
    let origin = origin(opts)?;
    let api = github_api(client, token, origin.repo);
    let name = format!("harness-sha256-{manifest_digest}");
    let listing = api(format!("actions/artifacts?name={name}&per_page=20"))?;
    let artifacts = listing["artifacts"].as_array().cloned().unwrap_or_default();
    if artifacts.is_empty() {
        return Err(format!("origin check failed: no artifact {name}"));
    }
    let mut reasons = Vec::new();
    for artifact in &artifacts {
        match check_run(&api, &origin, artifact) {
            Ok(run) => return Ok(run),
            Err(reason) => reasons.push(reason),
        }
    }
    Err(format!("origin check failed: {}", reasons.join("; ")))
}

/// Spike only: the binary itself is an artifact of the publishing run, so
/// the storage and the proof of origin are one record of GitHub.
fn fetch_artifact(opts: &Opts, hash: &str, cache: &Path) -> Result<String, String> {
    let start = Instant::now();
    let token = github_token();
    let token_ms = start.elapsed().as_millis();
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;
    let origin = origin(opts)?;
    let api = github_api(&client, token.as_deref(), origin.repo);
    let name = format!("harness-bin-{hash}.gz");
    let listing = api(format!("actions/artifacts?name={name}&per_page=20"))?;
    let artifacts = listing["artifacts"].as_array().cloned().unwrap_or_default();
    if artifacts.is_empty() {
        return Err(format!("no artifact {name}"));
    }
    let mut reasons = Vec::new();
    let mut chosen = None;
    for artifact in &artifacts {
        if artifact["expired"] == true {
            reasons.push("expired".to_string());
            continue;
        }
        match check_run(&api, &origin, artifact) {
            Ok(run) => {
                chosen = Some((artifact.clone(), run));
                break;
            }
            Err(reason) => reasons.push(reason),
        }
    }
    let (artifact, run) = chosen.ok_or_else(|| format!("origin check failed: {}", reasons.join("; ")))?;
    let verify_ms = start.elapsed().as_millis();

    let mut req = client.get(artifact["archive_download_url"].as_str().ok_or("no download url")?);
    if let Some(t) = &token {
        req = req.bearer_auth(t);
    }
    let mut resp = req.send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("artifact download: HTTP {}", resp.status()));
    }
    let mut blob = Vec::new();
    resp.read_to_end(&mut blob).map_err(|e| e.to_string())?;
    let digest = format!("sha256:{}", hex(&Sha256::digest(&blob)));
    if artifact["digest"].as_str() != Some(&digest) {
        return Err(format!(
            "artifact does not match its digest ({} vs {digest}, {} bytes, starts {:02x?})",
            artifact["digest"], blob.len(), &blob[..blob.len().min(4)]
        ));
    }
    let mut content = Vec::new();
    flate2::read::GzDecoder::new(&blob[..])
        .read_to_end(&mut content)
        .map_err(|e| e.to_string())?;
    let download_ms = start.elapsed().as_millis();
    let tmp = cache.with_extension(format!("dl-{}", std::process::id()));
    fs::create_dir_all(cache.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&tmp, &content).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).unwrap();
    }
    store(cache, &tmp, &format!("artifact {name}, from {run}"));
    let _ = fs::remove_file(&tmp);
    Ok(format!(
        "artifact download ({} KiB; token {token_ms} ms, list+verify {} ms, download {} ms; {run})",
        blob.len() / 1024,
        verify_ms - token_ms,
        download_ms - verify_ms
    ))
}

// ---------------------------------------------------------------------------
// Run

#[cfg(unix)]
fn run(binary: &Path, args: &[OsString]) -> ExitCode {
    use std::os::unix::process::CommandExt;
    let err = Command::new(binary).args(args).exec();
    eprintln!("rakko-launcher: failed to start {}: {err}", binary.display());
    ExitCode::from(127)
}

#[cfg(not(unix))]
fn run(binary: &Path, args: &[OsString]) -> ExitCode {
    let status = Command::new(binary).args(args).status().expect("start harness");
    std::process::exit(status.code().unwrap_or(1));
}

// ---------------------------------------------------------------------------
// Helpers

fn read_toml(path: &Path) -> toml::Table {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.parse().unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn slash(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn json(resp: reqwest::blocking::Response) -> Result<serde_json::Value, String> {
    let bytes = resp.bytes().map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// Canonicalizes a path without the verbatim prefix of Windows, which cargo
/// does not print in its messages.
fn canonical(path: &Path) -> PathBuf {
    let p = fs::canonicalize(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    }
}
