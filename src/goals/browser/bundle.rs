//! Generate a reviewable native-host bundle. Never install it into a browser
//! profile or alter a running service. The wrapper supplies fixed arguments.
use serde_json::{Value, json};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
};

fn shell_arg(path: &Path) -> Result<String, String> {
    let s = path
        .to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or("Native host path must be printable UTF-8")?;
    Ok(format!("'{}'", s.replace('\'', "'\\''")))
}

pub(super) fn make(config: &Path, out: &Path, extension: &str) -> Result<Value, String> {
    if !out.is_absolute()
        || out.file_name().is_none()
        || extension.len() != 32
        || !extension.bytes().all(|b| matches!(b, b'a'..=b'p'))
    {
        return Err(
            "Absolute new bundle directory and exact Chromium extension ID required".into(),
        );
    }
    let executable = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|_| "Cannot resolve candidate executable")?;
    let config = fs::canonicalize(config).map_err(|_| "Cannot resolve candidate config")?;
    let parent = out.parent().ok_or("Bundle parent unavailable")?;
    let parent = fs::canonicalize(parent).map_err(|_| "Bundle parent unavailable")?;
    let out = parent.join(out.file_name().ok_or("Bundle name unavailable")?);
    let wrapper = out.join("veyl-browser-host");
    let manifest = out.join("org.veyl.goal_browser.json");
    let script = format!(
        "#!/bin/sh\nexec {} goal browser native --config {}\n",
        shell_arg(&executable)?,
        shell_arg(&config)?
    );
    let manifest_text = serde_json::to_string_pretty(&json!({
        "name":"org.veyl.goal_browser",
        "description":"Veyl scoped goal continuation host",
        "path":wrapper.to_str().ok_or("Bundle path must be UTF-8")?,
        "type":"stdio",
        "allowed_origins":[format!("chrome-extension://{extension}/")]
    }))
    .map_err(|_| "Cannot encode native host manifest")?;
    DirBuilder::new()
        .mode(0o700)
        .create(&out)
        .map_err(|_| "Bundle directory already exists or is unavailable")?;
    for (path, mode, contents) in [
        (&wrapper, 0o700, script.as_bytes()),
        (&manifest, 0o600, manifest_text.as_bytes()),
    ] {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(path)
            .map_err(|_| "Cannot create native host bundle file")?;
        file.write_all(contents)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Cannot write native host bundle file")?;
    }
    fs::File::open(&out)
        .and_then(|f| f.sync_all())
        .map_err(|_| "Cannot sync bundle directory")?;
    Ok(json!({"manifest":manifest,"wrapper":wrapper,"installed":false}))
}
