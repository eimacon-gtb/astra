//! Hidden PowerShell runner.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::system::CREATE_NO_WINDOW;

fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn stamp() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{}_{}", std::process::id(), millis)
}

pub fn is_admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

pub fn run(script: &str, require_admin: bool, timeout: Duration) -> (bool, String) {
    let id = stamp();
    let base = std::env::temp_dir();
    let script_path = base.join(format!("astra_tweak_{id}.ps1"));
    let wrapper_path = base.join(format!("astra_tweak_{id}_elevated.ps1"));
    let out_path = base.join(format!("astra_tweak_{id}.out.txt"));
    let status_path = base.join(format!("astra_tweak_{id}.status.txt"));

    let result = run_inner(
        script,
        require_admin && !is_admin(),
        &script_path,
        &wrapper_path,
        &out_path,
        &status_path,
        timeout,
    );

    for path in [&script_path, &wrapper_path, &out_path, &status_path] {
        let _ = std::fs::remove_file(path);
    }
    result
}

fn write_with_bom(path: &Path, text: &str) -> std::io::Result<()> {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(text.as_bytes());
    std::fs::write(path, bytes)
}

fn run_inner(
    script: &str,
    elevate: bool,
    script_path: &Path,
    wrapper_path: &Path,
    out_path: &Path,
    status_path: &Path,
    timeout: Duration,
) -> (bool, String) {
    if let Err(e) = write_with_bom(script_path, script) {
        return (false, format!("Could not write the tweak script: {e}"));
    }

    if elevate {
        let wrapper = format!(
            "$ErrorActionPreference = 'Continue'\n\
             $scriptPath = {script}\n\
             $outputPath = {out}\n\
             $statusPath = {status}\n\
             $global:LASTEXITCODE = 0\n\
             $output = @(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $scriptPath 2>&1 \\\n\
             | ForEach-Object {{ $_.ToString() }})\n\
             $code = $LASTEXITCODE\n\
             if ($null -eq $code) {{ $code = 0 }}\n\
             $output | Set-Content -LiteralPath $outputPath -Encoding UTF8\n\
             Set-Content -LiteralPath $statusPath -Value ([string]$code) -Encoding ASCII\n\
             exit $code\n",
            script = ps_quote(&script_path.display().to_string()),
            out = ps_quote(&out_path.display().to_string()),
            status = ps_quote(&status_path.display().to_string()),
        );
        if let Err(e) = write_with_bom(wrapper_path, &wrapper) {
            return (false, format!("Could not write the elevation wrapper: {e}"));
        }

        let args_line = format!(
            "-NoProfile -ExecutionPolicy Bypass -File \"{}\"",
            wrapper_path.display()
        );
        let command = format!(
            "$ErrorActionPreference='Stop'; $p = Start-Process -FilePath 'powershell.exe' -Verb RunAs \\\n\
             -Wait -PassThru -WindowStyle Hidden -ArgumentList {}; exit $p.ExitCode",
            ps_quote(&args_line)
        );

        let Ok((code, _)) = spawn_and_wait(&["-NoProfile", "-Command", &command], timeout) else {
            return (false, "The elevated tweak did not finish in time.".to_string());
        };

        let out = std::fs::read_to_string(out_path)
            .unwrap_or_default()
            .trim_matches('\u{feff}')
            .trim()
            .to_string();
        let status = std::fs::read_to_string(status_path)
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok());

        if code == Some(0) && status.unwrap_or(0) == 0 {
            return (
                true,
                if out.is_empty() {
                    "PowerShell completed successfully.".to_string()
                } else {
                    out
                },
            );
        }

        if code == Some(1223) || out.to_ascii_lowercase().contains("canceled by the user") {
            return (
                false,
                "Administrator approval was canceled. Run Astra as administrator and retry."
                    .to_string(),
            );
        }
        return (
            false,
            if out.is_empty() {
                format!("Elevated PowerShell exited with code {}.", code.unwrap_or(-1))
            } else {
                out
            },
        );
    }

    let Ok((code, out)) = spawn_and_wait(
        &[
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.display().to_string(),
        ],
        timeout,
    ) else {
        return (false, "The PowerShell command did not finish in time.".to_string());
    };

    let text = if out.is_empty() {
        if code == Some(0) {
            "PowerShell completed successfully.".to_string()
        } else {
            "PowerShell command failed.".to_string()
        }
    } else {
        out
    };
    (code == Some(0), text)
}

fn spawn_and_wait(args: &[&str], timeout: Duration) -> Result<(Option<i32>, String), ()> {
    let capture = std::env::temp_dir().join(format!("astra_ps_{}.log", stamp()));
    let file = std::fs::File::create(&capture).map_err(|_| ())?;
    let err = file.try_clone().map_err(|_| ())?;

    let mut child = Command::new("powershell.exe")
        .args(args)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(err)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|_| ())?;

    let start = Instant::now();
    let mut code = None;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                code = Some(status.code().unwrap_or(-1));
                break;
            }
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(&capture);
                    return Err(());
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(_) => break,
        }
    }

    let text = std::fs::read_to_string(&capture)
        .unwrap_or_default()
        .trim_matches('\u{feff}')
        .trim()
        .to_string();
    let _ = std::fs::remove_file(&capture);
    Ok((code, text))
}

pub fn run_quick(script: &str, timeout_secs: u64) -> (bool, String) {
    run(script, false, Duration::from_secs(timeout_secs))
}

pub fn build(commands: &[&str]) -> String {
    let mut script = String::from("$ErrorActionPreference=\"Stop\"\n");
    for command in commands {
        script.push_str(command);
        script.push('\n');
    }
    script
}
