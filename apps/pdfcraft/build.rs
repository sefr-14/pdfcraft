// Modified by the PdfCraft Overlay fork (sefr-14/pdfcraft); changes are recorded in its Git history.
//! Windows only: embed the app icon and version info (VERSIONINFO) into `pdfcraft.exe`, so it
//! shows in Explorer, the taskbar, the Start menu and Alt-Tab. A separate PDF document icon
//! uses resource ID 2; the installer references it as `pdfcraft.exe,-2`.
//!
//! The build channel comes from `PDFCRAFT_BUILD_CHANNEL`: `nightly-v1` compiles a Nightly build
//! with its own icon and version, `stable`/unset is the stable build, and anything else is refused
//! rather than silently producing a stable binary with a nightly name.
//!
//! On every other target the Windows resource step does nothing. A missing resource compiler is a
//! warning, so a cross-compile from macOS or Linux still links, unless `PDFCRAFT_REQUIRE_WINRES=1`
//! turns it into an error (for release builds).

#[path = "src/build_channel.rs"]
mod build_channel;
#[path = "src/windows_manifest.rs"]
mod windows_manifest;

/// The in-box DLLs only printing uses (Windows.Data.Pdf draws the job, prntvpt reads the
/// driver's print capabilities). Trimmed Windows installations (NTLite) can lack them, and a
/// load-time import of a missing DLL stops the program before `main` (#2630). Delay-loaded, they
/// load on the first print; `pdfcraft_print::spool` checks they exist before calling in.
/// Same list in `apps/pdfcraft{,-cli}/build.rs`, `crates/print/build.rs` and `crates/print/src/spool.rs`.
const DELAY_LOADED: [&str; 2] = ["windows.data.pdf.dll", "prntvpt.dll"];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/build_channel.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon/pdfcraft.ico");
    println!("cargo:rerun-if-changed=../../assets/app-icon/pdfcraft-document.ico");
    println!("cargo:rerun-if-changed=src/windows_manifest.rs");
    println!("cargo:rerun-if-env-changed=PDFCRAFT_REQUIRE_WINRES");
    println!("cargo:rerun-if-env-changed=PDFCRAFT_BUILD_SHA");
    println!("cargo:rerun-if-env-changed=PDFCRAFT_BUILD_CHANNEL");
    println!("cargo:rerun-if-env-changed=PDFCRAFT_VERSION");
    println!("cargo:rustc-check-cfg=cfg(pdfcraft_nightly_v1)");
    let nightly = match std::env::var("PDFCRAFT_BUILD_CHANNEL").as_deref() {
        // This fork ships no nightly channel (its icons were derived from upstream's app icon,
        // which LIC.2 replaced): a nightly-v1 build is refused rather than branded as PdfCraft.
        Ok("nightly-v1") => {
            eprintln!("PDF Overlay has no nightly-v1 channel; build the stable channel");
            std::process::exit(1);
        }
        // An empty value (an unset CI input) means the default stable build.
        Ok("stable" | "") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            eprintln!("unsupported PDFCRAFT_BUILD_CHANNEL (expected stable or nightly-v1)");
            std::process::exit(1);
        }
    };
    let built_version = if nightly {
        match std::env::var("PDFCRAFT_VERSION") {
            Ok(version) if build_channel::is_nightly_version(&version) => version,
            _ => {
                eprintln!("nightly-v1 requires an explicit PDFCRAFT_VERSION feed identity");
                std::process::exit(1);
            }
        }
    } else {
        std::env::var("CARGO_PKG_VERSION").unwrap_or_default()
    };
    println!("cargo:rustc-env=PDFCRAFT_BUILT_VERSION={built_version}");

    build_identity();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for dll in DELAY_LOADED {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(build_channel::windows_icon_path(nightly))
        .set_manifest(windows_manifest::WINDOWS_MANIFEST)
        // This fork's name (LIC.1, BRAND.1); OriginalFilename, InternalName and the app id stay upstream's.
        .set("ProductName", "PDF Overlay")
        .set("FileDescription", "PDF Overlay (unofficial fork of PdfCraft)")
        .set("LegalCopyright", "Copyright (c) the PdfCraft contributors. MIT OR Apache-2.0.")
        .set("OriginalFilename", "pdfcraft.exe")
        .set("InternalName", "pdfcraft");
    if nightly {
        // The Launcher verifies the PE ProductVersion against the exact feed identity, not FileVersion.
        res.set("ProductVersion", &built_version);
    } else {
        res.set_icon_with_id("../../assets/app-icon/pdfcraft-document.ico", "2");
    }
    if let Err(e) = res.compile() {
        if std::env::var_os("PDFCRAFT_REQUIRE_WINRES").is_some() {
            println!("cargo::error=embedding Windows resources failed: {e}");
            return;
        }
        println!("cargo:warning=pdfcraft.exe built without icon/version resources: {e}");
    }
}

/// The build identity updates compare (UPD.1): the commit of a build of this fork. GitHub Actions
/// sets `GITHUB_SHA`, `GITHUB_RUN_ID` and `GITHUB_REPOSITORY` for every step, so the Windows
/// workflow needs no change; only builds of `sefr-14/pdfcraft` get one. A controlled local test
/// build may name its commit with `PDF_OVERLAY_BUILD_COMMIT`. Without one, the build is a
/// development build and never installs updates.
fn build_identity() {
    for var in ["GITHUB_SHA", "GITHUB_RUN_ID", "GITHUB_REPOSITORY", "PDF_OVERLAY_BUILD_COMMIT"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let env = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_ascii_lowercase());
    let commit = |c: String| (c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit())).then_some(c);
    let found = env("PDF_OVERLAY_BUILD_COMMIT")
        .and_then(commit)
        .or_else(|| (env("GITHUB_REPOSITORY").as_deref() == Some("sefr-14/pdfcraft")).then(|| env("GITHUB_SHA")).flatten().and_then(commit));
    if let Some(c) = found {
        println!("cargo:rustc-env=PDF_OVERLAY_COMMIT={c}");
    }
    if let Some(run) = env("GITHUB_RUN_ID").filter(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())) {
        println!("cargo:rustc-env=PDF_OVERLAY_RUN_ID={run}");
    }
}
