//! Operator-reviewed offline npm/PyPI closure. Reuses the marketplace
//! transaction owner and extractors; no registry requests or lifecycle scripts.
use super::*;
use mcp_gateway::security::linux_fs::reopen_regular;

const LOCK_MAX: u64 = 65536;
const ARCHIVE_MAX: u64 = 64 * 1024 * 1024;
const PROVENANCE: &str = "veyl-reviewed-package-v1:";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    schema: u8,
    id: String,
    kind: String,
    root: String,
    entrypoint: String,
    #[serde(default)]
    args: Vec<String>,
    packages: Vec<Package>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Package {
    name: String,
    version: String,
    archive: String,
    sha256: String,
}
fn err() -> String {
    "Invalid reviewed package lock or archive".into()
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    if !path.is_absolute() || path.canonicalize().map_err(|_| err())? != path {
        return Err(err());
    }
    let dir = open_absolute_dir(path.parent().ok_or_else(err)?).map_err(|_| err())?;
    let fd = rfs::openat(
        &dir,
        path.file_name().ok_or_else(err)?,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| err())?;
    let a = rfs::fstat(&fd).map_err(|_| err())?;
    if FileType::from_raw_mode(a.st_mode) != FileType::RegularFile
        || a.st_nlink != 1
        || a.st_mode & 0o7022 != 0
        || ![0, rustix::process::geteuid().as_raw()].contains(&a.st_uid)
        || a.st_size <= 0
        || a.st_size as u64 > limit
    {
        return Err(err());
    }
    let f = File::from(reopen_regular(&fd, OFlags::RDONLY).map_err(|_| err())?);
    let mut bytes = Vec::new();
    (&f).take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| err())?;
    let b = rfs::fstat(&f).map_err(|_| err())?;
    if bytes.len() as i64 != a.st_size
        || a.st_size != b.st_size
        || a.st_nlink != b.st_nlink
        || a.st_mode != b.st_mode
        || a.st_uid != b.st_uid
        || a.st_mtime != b.st_mtime
        || a.st_mtime_nsec != b.st_mtime_nsec
        || a.st_ctime != b.st_ctime
        || a.st_ctime_nsec != b.st_ctime_nsec
    {
        return Err(err());
    }
    Ok(bytes)
}
fn name(kind: ProviderKind, raw: &str) -> Result<String, String> {
    if kind == ProviderKind::Npm {
        validate_npm_pkg_name(raw)?;
        // Scoped names are exactly @scope/name, and neither component
        // may be dot, empty or begin with a dash.
        if raw.starts_with('@') != raw.contains('/')
            || raw
                .split('/')
                .any(|s| s.is_empty() || s.starts_with(['.', '-']) || s == "@")
        {
            return Err(err());
        }
        Ok(raw.into())
    } else {
        validate_pypi_pkg_name(raw)?;
        if !raw
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
            || !raw.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric)
        {
            return Err(err());
        }
        let mut out = String::new();
        for c in raw.to_ascii_lowercase().chars() {
            if matches!(c, '-' | '_' | '.') {
                if !out.ends_with('-') {
                    out.push('-');
                }
            } else {
                out.push(c);
            }
        }
        Ok(out)
    }
}
fn lock(path: &Path) -> Result<(Lock, String, ProviderKind), String> {
    let raw = read(path, LOCK_MAX)?;
    let digest = format!("{:x}", Sha256::digest(&raw));
    let lock: Lock = serde_json::from_value(crate::http::operator::parse_unique_json(&raw)?)
        .map_err(|_| err())?;
    let kind = match lock.kind.as_str() {
        "npm" => ProviderKind::Npm,
        "pypi" => ProviderKind::Pypi,
        _ => return Err(err()),
    };
    if lock.schema != 1
        || !server_name(&lock.id)
        || RECIPES.iter().any(|r| r.id == lock.id)
        || lock.packages.is_empty()
        || lock.packages.len() > 32
        || !super::super::native::safe_args(&lock.args)
    {
        return Err(err());
    }
    let mut names = BTreeSet::new();
    for pkg in &lock.packages {
        if name(kind, &pkg.name)? != pkg.name
            || !names.insert(pkg.name.clone())
            || !super::super::native::valid_hash(&pkg.sha256)
            || pkg.archive.len() > 1024
            || !pkg.archive.starts_with('/')
            || pkg.archive.chars().any(char::is_control)
        {
            return Err(err());
        }
        validate_version(&pkg.version)?;
    }
    if !names.contains(&lock.root) {
        return Err(err());
    }
    Ok((lock, digest, kind))
}
fn metadata(path: &Path) -> Result<Value, String> {
    crate::http::operator::parse_unique_json(&read(path, 1024 * 1024)?)
}
fn npm_deps(
    doc: &Value,
    pkg: &Package,
    versions: &BTreeMap<&str, &str>,
) -> Result<BTreeSet<String>, String> {
    if doc["name"] != pkg.name || doc["version"] != pkg.version {
        return Err("Package identity differs from lock".into());
    }
    check_npm_no_hooks(doc)?;
    for key in [
        "optionalDependencies",
        "peerDependencies",
        "bundledDependencies",
        "bundleDependencies",
    ] {
        if doc.get(key).is_some_and(|v| {
            !(v.as_object().is_some_and(serde_json::Map::is_empty)
                || v.as_array().is_some_and(Vec::is_empty)
                || v == false)
        }) {
            return Err(
                "Optional, peer or bundled dependencies require a different reviewed resolver"
                    .into(),
            );
        }
    }
    let mut deps = BTreeSet::new();
    if let Some(value) = doc.get("dependencies") {
        for (dep, range) in value.as_object().ok_or_else(err)? {
            let version = versions
                .get(dep.as_str())
                .ok_or("Missing locked dependency")?;
            let range = range.as_str().ok_or_else(err)?;
            let one = serde_json::Map::from_iter([(version.to_string(), Value::Null)]);
            if select_semver_version(&one, range) != Some(*version) {
                return Err("Locked npm dependency does not satisfy the supported range".into());
            }
            deps.insert(dep.clone());
        }
    }
    Ok(deps)
}
fn text_metadata(path: &Path) -> Result<String, String> {
    String::from_utf8(read(path, 1024 * 1024)?).map_err(|_| err())
}
fn headers<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines()
        .take_while(|l| !l.is_empty())
        .filter_map(move |l| {
            let (name, value) = l.split_once(':')?;
            name.eq_ignore_ascii_case(key.trim_end_matches(':'))
                .then_some(value.trim())
        })
}
fn wheel_deps(
    site: &Path,
    pkg: &Package,
    versions: &BTreeMap<&str, &str>,
    infos: &mut BTreeSet<String>,
) -> Result<BTreeSet<String>, String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(site).map_err(|_| err())? {
        let entry = entry.map_err(|_| err())?;
        let n = entry.file_name().into_string().map_err(|_| err())?;
        if n.ends_with(".pth") || matches!(n.as_str(), "sitecustomize.py" | "usercustomize.py") {
            return Err("Automatic Python startup files are forbidden".into());
        }
        if n.ends_with(".dist-info") && !infos.contains(&n) {
            found.push((n, entry.path()));
        }
    }
    let [(info, dir)] = found.as_slice() else {
        return Err("Each wheel must provide exactly one new dist-info".into());
    };
    let meta = text_metadata(&dir.join("METADATA"))?;
    let names = headers(&meta, "Name:").collect::<Vec<_>>();
    let vers = headers(&meta, "Version:").collect::<Vec<_>>();
    if names.len() != 1
        || name(ProviderKind::Pypi, names[0])? != pkg.name
        || vers != [pkg.version.as_str()]
    {
        return Err("Wheel identity differs from lock".into());
    }
    let wheel = text_metadata(&dir.join("WHEEL"))?;
    if headers(&wheel, "Root-Is-Purelib:").collect::<Vec<_>>() != ["true"]
        || headers(&wheel, "Tag:").collect::<Vec<_>>() != ["py3-none-any"]
    {
        return Err("Only pure py3-none-any wheels are admitted".into());
    }
    let mut deps = BTreeSet::new();
    for req in headers(&meta, "Requires-Dist:") {
        // Require exact pins rather than silently ignoring markers or
        // substituting latest. Unsupported PEP 508 syntax fails closed.
        let (raw, version) = req
            .split_once("==")
            .ok_or("Wheel dependencies require exact pins in this lock format")?;
        let dep = name(ProviderKind::Pypi, raw.trim())?;
        let version = version.trim().trim_end_matches(')').trim();
        if raw.trim().ends_with('(') || versions.get(dep.as_str()).copied() != Some(version) {
            return Err("Wheel dependency differs from lock".into());
        }
        deps.insert(dep);
    }
    infos.insert(info.clone());
    Ok(deps)
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        remove_dir_tree_safe(&self.0);
    }
}

fn stage(
    lock: &Lock,
    digest: &str,
    kind: ProviderKind,
    path: &Path,
    fd: &OwnedFd,
) -> Result<PreparedBundle, String> {
    let versions = lock
        .packages
        .iter()
        .map(|p| (p.name.as_str(), p.version.as_str()))
        .collect::<BTreeMap<_, _>>();
    let mut dependencies = BTreeMap::new();
    let mut budget = ExtractBudget { files: 0, bytes: 0 };
    let mut remaining = ARCHIVE_MAX;
    let mut infos = BTreeSet::new();
    let root = lock
        .packages
        .iter()
        .find(|p| p.name == lock.root)
        .ok_or_else(err)?;
    let order = std::iter::once(root).chain(lock.packages.iter().filter(|p| p.name != lock.root));
    for pkg in order {
        let bytes = read(Path::new(&pkg.archive), remaining)?;
        remaining -= bytes.len() as u64;
        verify_sha256_hex(&bytes, &pkg.sha256)?;
        let deps = if kind == ProviderKind::Npm {
            let rel = if pkg.name == lock.root {
                PathBuf::new()
            } else {
                Path::new("node_modules").join(&pkg.name)
            };
            let dest = ensure_dir_chain(fd, &rel).map_err(|_| err())?;
            let tar = gunzip_bounded(bytes)?;
            extract_tar_bytes_to_dir(&tar, &dest, Some("package"), &mut budget, true)?;
            let base = path.join(&rel);
            if base.join("node_modules").exists() {
                return Err(
                    "Nested/bundled node_modules require an explicit supported lock format".into(),
                );
            }
            npm_deps(&metadata(&base.join("package.json"))?, pkg, &versions)?
        } else {
            if !pkg.archive.ends_with("-py3-none-any.whl") {
                return Err("Expected pure wheel filename".into());
            }
            let dest = ensure_dir_chain(fd, Path::new("site-packages")).map_err(|_| err())?;
            extract_zip_bytes_to_dir(&bytes, &dest, &mut budget, true)?;
            wheel_deps(&path.join("site-packages"), pkg, &versions, &mut infos)?
        };
        dependencies.insert(pkg.name.clone(), deps);
        if budget.bytes > ARCHIVE_MAX as usize || budget.files > 8192 {
            return Err("Reviewed bundle exceeds limits".into());
        }
    }
    let mut seen = BTreeSet::new();
    let mut queue = vec![lock.root.clone()];
    while let Some(dep) = queue.pop() {
        if seen.insert(dep.clone()) {
            queue.extend(dependencies.get(&dep).ok_or_else(err)?.iter().cloned());
        }
    }
    if seen.len() != lock.packages.len() {
        return Err("Lock contains packages outside the root dependency closure".into());
    }
    let (command, mut args) = if kind == ProviderKind::Npm {
        let entry = validate_rel_path(&lock.entrypoint, None)?.ok_or_else(err)?;
        if !path.join(&entry).is_file()
            || entry.starts_with("node_modules")
            || !matches!(
                entry.extension().and_then(OsStr::to_str),
                Some("js" | "mjs" | "cjs")
            )
        {
            return Err("Unsafe or missing reviewed npm entrypoint".into());
        }
        (
            "/usr/bin/node".into(),
            vec![format!("/upstream/bundle/{}", entry.display())],
        )
    } else {
        let (module, func) = lock.entrypoint.split_once(':').ok_or_else(err)?;
        let ident = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .next()
                    .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        };
        if !module.split('.').all(ident) || !ident(func) {
            return Err("Invalid Python entrypoint".into());
        }
        let rel = module.replace('.', "/");
        let site = path.join("site-packages");
        if !site.join(format!("{rel}.py")).is_file()
            && !site.join(&rel).join("__init__.py").is_file()
        {
            return Err("Missing Python entrypoint module".into());
        }
        let boot = format!(
            "import sys\nsys.path.insert(0, '/upstream/bundle/site-packages')\nfrom {module} import {func}\nsys.exit({func}() or 0)\n"
        );
        write_regular_beneath(fd, Path::new("entrypoint.py"), boot.as_bytes(), false)?;
        (
            "/usr/bin/python3".into(),
            vec![
                "-I".into(),
                "-S".into(),
                "/upstream/bundle/entrypoint.py".into(),
            ],
        )
    };
    args.extend(lock.args.iter().cloned());
    let tree =
        super::super::bundle_identity::digest(fd).map_err(|_| "Cannot seal reviewed bundle")?;
    Ok(PreparedBundle {
        id: lock.id.clone(),
        kind,
        version: root.version.clone(),
        source_url: format!("local-lock:{digest}"),
        digest: digest.into(),
        command,
        args,
        tool_families: None,
        provenance: Some(format!("{PROVENANCE}{tree}")),
        is_skill: false,
        skill_name: None,
        skill_document: None,
        bundle_sha256: Some(tree),
    })
}

pub(crate) fn uninstall(config: &Path, id: &str, hash: &str) -> Result<Value, String> {
    if rustix::process::geteuid().is_root()
        || !server_name(id)
        || !super::super::native::valid_hash(hash)
    {
        return Err(err());
    }
    uninstall_inner(config, id, Some(hash))
}

pub(crate) fn manage(config: &Path, params: &[&str]) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the unprivileged operator identity".into());
    }
    let (path, approved, previous) = match params {
        ["plan", path] => (*path, None, None),
        ["install", path, digest] => (*path, Some(*digest), None),
        ["update", path, digest, old] => (*path, Some(*digest), Some(*old)),
        _ => return Err(
            "Expected package plan PATH | install PATH SHA256 | update PATH SHA256 CURRENT_SHA256"
                .into(),
        ),
    };
    let (lock, digest, kind) = lock(Path::new(path))?;
    if approved.is_some_and(|x| x != digest)
        || previous.is_some_and(|x| !super::super::native::valid_hash(x) || x == digest)
    {
        return Err("Reviewed package lock changed".into());
    }
    let root = state_root_of(config)?;
    // Preview and installation use the same existing lease. The stage
    // is private and removed before returning; no policy write on preview.
    let _lease = transaction::lease(&root)?.ok_or("Marketplace operation already active")?;
    transaction::require_no_journal(&root)?;
    let staging = ensure_private_dir(&root, "upstream-staging")?;
    let op = new_op_id()?;
    let path = ensure_private_dir(&staging, &op)?;
    let _cleanup = Stage(path.clone());
    let fd = open_absolute_dir(&path).map_err(|_| err())?;
    let prepared = stage(&lock, &digest, kind, &path, &fd)?;
    if approved.is_none() {
        return Ok(
            json!({"lock_sha256":digest,"bundle_sha256":prepared.bundle_sha256,"lock":lock,"command":prepared.command,"args":prepared.args,"read_only_policy":true,"network":false,"scripts_executed":false,"enabled":false}),
        );
    }
    ensure_private_dir(&root, "upstream-bundles")?;
    ensure_private_dir(&root, "upstream-installs")?;
    let req = InstallRequest {
        id: lock.id,
        update: previous.is_some(),
        reviewed_previous: previous.map(str::to_owned),
        ..Default::default()
    };
    transaction::install(
        config,
        &op,
        &req,
        None,
        &AtomicBool::new(false),
        &prepared,
        &path,
    )
}
