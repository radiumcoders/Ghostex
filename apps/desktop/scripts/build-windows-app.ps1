# Build the sidebar, desktop and native Windows session binaries, then stage
# the CEF runtime and bundled resources. The release workflow wraps this
# directory with Velopack to create the signed installer and update packages.
#
# Development layouts keep the conventional flat CEF payload beside the app.
# Release layouts stage a CEF-free native bootstrap plus an internal runtime;
# the bootstrap installs the sealed component and starts that runtime with the
# component directory on PATH.
#   build/windows/Ghostex/
#     Ghostex.exe
#     ghostex-gpui-cef-helper.exe      <- cef/windows.rs sets this as
#                                         browser_subprocess_path (sibling)
#     libcef.dll, chrome_elf.dll, ...  <- CEF Release/ payload
#     icudtl.dat, *.pak, locales/      <- CEF Resources/ payload
#     dist/sidebar/                    <- the CEF page bundles; the
#                                         /dist/sidebar/ path segment is
#                                         load-bearing for the CEF helper's
#                                         first-party URL check.

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$GpuiDir = Resolve-Path (Join-Path $ScriptDir "..")
$RepoRoot = Resolve-Path (Join-Path $GpuiDir "../..")

<#
CDXC:Build 2026-12-12 DECISION:
User (2026-12-12): "Work on the optimization stuff. The repo is optimized a little for dev server." Everything this script does only for `cargo xtask start` (GHOSTEX_LOCAL_START=1) is keyed on $LocalStart: the runtime half builds beside the desktop crate in a child of this script, the sidebar, prompt-editor page and WSL code-server sealing sit behind content-hash stamps, only the binaries a local install runs are compiled, and staging syncs into the existing folder instead of wiping and recopying ~1GB. The release workflow (tooling/release-gpui/windows.ps1) never sets GHOSTEX_LOCAL_START and keeps every original step. Timings and the list: ai/local-start-performance.md (Windows).
#>
$LocalStart = $env:GHOSTEX_LOCAL_START -eq "1"
# The parallel runtime child of a local start inherits the Visual Studio environment its parent just loaded (Launch-VsDevShell costs several seconds per run).
if (-not ($LocalStart -and $env:GHOSTEX_WINDOWS_PREREQUISITES_READY -eq "1")) {
    & (Join-Path $RepoRoot "tooling/prepare-windows-build.ps1")
}

<#
CDXC:Build 2026-09-18 WHY:
create-deterministic-tar.sh is a Git for Windows script: it takes Windows paths
and branches on a MINGW/MSYS/CYGWIN `uname`. Resolving it through `bash` on PATH
picked WSL's Linux bash on any machine with WSL installed, because Git for
Windows keeps bash.exe in Git\bin, which it deliberately leaves off PATH. WSL
bash cannot open `C:\...` arguments, so packaging died with no diagnostic.
Resolve bash beside git.exe, the same way build-windows-code-server.ps1 does.
Walk up from every git.exe on PATH rather than assuming one fixed depth: a
start launched from a Git Bash shell resolves git.exe to Git\mingw64\bin, two
levels below the install root, while a PowerShell start resolves it to Git\cmd,
one level below.
#>
function Get-GitBash {
    foreach ($GitPath in (Get-Command git.exe -All -ErrorAction Stop | Select-Object -ExpandProperty Source)) {
        $Candidate = Split-Path $GitPath -Parent
        for ($Level = 0; $Level -lt 3 -and $Candidate; $Level += 1) {
            $Candidate = Split-Path $Candidate -Parent
            if (!$Candidate) { break }
            $Bash = Join-Path $Candidate "bin/bash.exe"
            if (Test-Path $Bash) { return $Bash }
        }
    }
    throw "Git for Windows bash.exe was not found beside git.exe."
}
$GitBash = Get-GitBash

<#
CDXC:Build 2026-10-11 WHY:
Every release build here records the units it used in target/release/ghostex-build-units.jsonl (cargo's JSON messages on stdout; diagnostics and progress still render on the console). `cargo xtask start` reads it to delete the stale artifacts cargo never removes (tooling/xtask/src/start/sweep.rs).
#>
function Invoke-CargoReleaseBuild([string[]]$CargoArguments) {
    $ReleaseDir = Join-Path (Get-Location) "target/release"
    New-Item -ItemType Directory -Force -Path $ReleaseDir | Out-Null
    # `--timings` only writes target/cargo-timings/*.html; it is not a rustc flag, so the
    # artifacts and the kache keys are unchanged. Opt-in (GHOSTEX_CARGO_TIMINGS=1) from the
    # release workflow, as on macOS (tooling/release-gpui/macos.sh).
    $TimingsArguments = @(if ($env:GHOSTEX_CARGO_TIMINGS -eq "1") { "--timings" })
    cargo build --release @CargoArguments @TimingsArguments --message-format=json-render-diagnostics |
        Set-Content -Encoding UTF8 -Path (Join-Path $ReleaseDir "ghostex-build-units.jsonl")
}
<#
CDXC:Build 2026-11-25 DECISION:
`cargo xtask start` (GHOSTEX_LOCAL_START=1) builds the two leaf crates, ghostex-gpui and gxserver, the way the macOS and Linux starts do: opt-level 0 with incremental codegen, unless `--optimized` (GHOSTEX_START_OPTIMIZED=1). Every dependency keeps release optimization and its profile hash, so kache still serves it. The release workflow runs this script without GHOSTEX_LOCAL_START and keeps the plain release profile.
SEE-ALSO: build-linux-rust.sh, build-macos-rust.sh, tooling/xtask/src/util.rs (KACHE_INCREMENTAL_CRATES, without which kache strips the incremental flag).
#>
function Get-LocalStartProfileArguments([string]$Package) {
    if ($env:GHOSTEX_LOCAL_START -ne "1") { return @() }
    $Arguments = @("--config", "profile.release.package.$Package.incremental=true")
    if ($env:GHOSTEX_START_OPTIMIZED -ne "1") {
        $Arguments += @("--config", "profile.release.package.$Package.opt-level=0")
    }
    <#
    CDXC:Build 2026-12-12 WHY:
    Experimental and opt-in only: GHOSTEX_START_LLD=1 links a local start's desktop app and gxserver with rust-lld instead of MSVC link.exe. It is unmeasured, the first build with it misses kache for every crate (the linker is part of the compile key), and lld-link cannot read /GL (LTCG) objects if the CEF wrapper or another C++ dependency is built with them. MSVC link.exe stays the default and the only release linker.
    #>
    if ($env:GHOSTEX_START_LLD -eq "1") {
        $Triple = if ($env:GHOSTEX_WINDOWS_ARCH -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
        $Arguments += @("--config", "target.$Triple.linker='rust-lld'")
    }
    return $Arguments
}
$AppName = "Ghostex"
$AppDir = Join-Path $GpuiDir "build/windows/$AppName"
$OnDemandComponents = $env:GHOSTEX_ON_DEMAND_ASSETS -eq "1"
# CDXC:Release 2026-10-20 DECISION: the user chose to ship the native Windows editor as a download-on-first-use component instead of inside the installer (about 727 MB unpacked). An on-demand build that has the verified published archive (GHOSTEX_WINDOWS_NATIVE_CODE_SERVER_ARCHIVE, from release-gpui-code-server-windows.yml) seals it as code-server windows-native-<arch>; a build without it (local starts, a standalone dispatch that compiled the editor) still bundles code-server/, since that archive was never published.
# SEE-ALSO: source_code_server_local_component_platform in apps/desktop/src/app/helpers/source_server/code_server.rs, tooling/release-gpui/windows.ps1, tooling/release-gpui/assemble.mjs.
$NativeCodeServerArchive = $env:GHOSTEX_WINDOWS_NATIVE_CODE_SERVER_ARCHIVE
$NativeCodeOnDemand = $OnDemandComponents -and $NativeCodeServerArchive -and (Test-Path -LiteralPath $NativeCodeServerArchive)
$ReleaseArch = if ($env:GHOSTEX_WINDOWS_ARCH) { $env:GHOSTEX_WINDOWS_ARCH } else { "x64" }
$ReleaseVersion = if ($env:GHOSTEX_GPUI_MARKETING_VERSION) {
    $env:GHOSTEX_GPUI_MARKETING_VERSION
} else {
    (Get-Content -Raw (Join-Path $RepoRoot "package.json") | ConvertFrom-Json).version
}
if ($ReleaseArch -notin @("x64", "arm64")) {
    throw "GHOSTEX_WINDOWS_ARCH must be x64 or arm64, got $ReleaseArch"
}
# CDXC:Release 2026-09-02: tooling/release-gpui/windows.ps1 runs
# this script in two watched release steps. "compile" stops after the Rust
# builds and "stage" skips them (reusing that compile's dist/ and target/
# output); unset runs everything, which is what every other caller does.
# "compile-app" (sidebar bundle + desktop crate) and "compile-runtime" (native
# gxserver, wmx, prompt editor) are the two halves of "compile", which the
# release builds on separate runners (see windows.ps1).
$BuildPhase = if ($env:GHOSTEX_WINDOWS_BUILD_PHASE) { $env:GHOSTEX_WINDOWS_BUILD_PHASE } else { "all" }
if ($BuildPhase -notin @("all", "compile", "compile-app", "compile-runtime", "stage")) {
    throw "GHOSTEX_WINDOWS_BUILD_PHASE must be compile, compile-app, compile-runtime, stage, or unset, got $BuildPhase"
}
$BuildApp = $BuildPhase -in @("all", "compile", "compile-app")
$BuildRuntime = $BuildPhase -in @("all", "compile", "compile-runtime")

# Content-hash stamps for local starts, the Windows counterpart of apps/desktop/scripts/build-cache.sh.
$LocalBuildCacheDir = Join-Path $RepoRoot "build/windows-$ReleaseArch/build-cache"
function Get-InputFingerprint([string[]]$Arguments) {
    $Digest = (& node (Join-Path $RepoRoot "tooling/fingerprint-build-inputs.mjs") @Arguments | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $Digest) { throw "Could not fingerprint the build inputs" }
    return $Digest
}
function Get-TextSha256([string]$Text) {
    $Hasher = [Security.Cryptography.SHA256]::Create()
    try { return -join ($Hasher.ComputeHash([Text.Encoding]::UTF8.GetBytes($Text)) | ForEach-Object { $_.ToString("x2") }) }
    finally { $Hasher.Dispose() }
}
function Test-LocalStamp([string]$Key, [string]$Digest, [string[]]$Outputs) {
    $Stamp = Join-Path $LocalBuildCacheDir "$Key.sha256"
    if (-not (Test-Path -LiteralPath $Stamp -PathType Leaf)) { return $false }
    if ((Get-Content -LiteralPath $Stamp -Raw).Trim() -ne $Digest) { return $false }
    foreach ($Output in $Outputs) {
        if (-not (Test-Path -LiteralPath $Output)) { return $false }
    }
    return $true
}
function Write-LocalStamp([string]$Key, [string]$Digest) {
    New-Item -ItemType Directory -Force -Path $LocalBuildCacheDir | Out-Null
    [IO.File]::WriteAllText((Join-Path $LocalBuildCacheDir "$Key.sha256"), "$Digest`n", [Text.UTF8Encoding]::new($false))
}

<#
CDXC:Build 2026-12-12 WHY:
A local start compiles the runtime half (gxserver, wmx, the tray helper, the prompt editor) in a child of this script while this process builds the sidebar and the desktop crate, as the macOS and Linux starts already build their two Rust halves side by side: the two share no target folder and each spends most of its time in one leaf crate. The child runs the existing compile-runtime phase, writes its own log in build/local-start-logs/, and this script waits for it before staging; a failure there fails the start with the log's last lines. GHOSTEX_START_SERIAL_BUILD=1 builds everything in one process again.
#>
function Start-ParallelRuntimeBuild {
    $LogDir = Join-Path $RepoRoot "build/local-start-logs"
    New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
    $LogBase = Join-Path $LogDir ("{0}-{1}-windows-runtime-build" -f [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds(), $PID)
    $env:GHOSTEX_WINDOWS_BUILD_PHASE = "compile-runtime"
    $env:GHOSTEX_WINDOWS_PREREQUISITES_READY = "1"
    try {
        $Process = Start-Process -FilePath "powershell.exe" `
            -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "`"$PSCommandPath`"") `
            -RedirectStandardOutput "$LogBase.log" `
            -RedirectStandardError "$LogBase.stderr.log" `
            -NoNewWindow -PassThru
    }
    finally {
        Remove-Item Env:GHOSTEX_WINDOWS_BUILD_PHASE -ErrorAction SilentlyContinue
        Remove-Item Env:GHOSTEX_WINDOWS_PREREQUISITES_READY -ErrorAction SilentlyContinue
    }
    # Reading Handle now keeps ExitCode available after the process ends (Windows PowerShell drops it otherwise).
    $null = $Process.Handle
    Write-Host "Building the native runtime (gxserver, wmx, tray helper, prompt editor) alongside; log: $LogBase.log"
    return [pscustomobject]@{ Process = $Process; LogBase = $LogBase; Started = [Diagnostics.Stopwatch]::StartNew() }
}
function Wait-ParallelRuntimeBuild($Build) {
    $Build.Process.WaitForExit()
    $ExitCode = $Build.Process.ExitCode
    if ($ExitCode -ne 0) {
        foreach ($Log in @("$($Build.LogBase).log", "$($Build.LogBase).stderr.log")) {
            if (Test-Path -LiteralPath $Log) {
                Write-Host "--- last lines of $Log ---"
                Get-Content -LiteralPath $Log -Tail 60 | ForEach-Object { Write-Host $_ }
            }
        }
        throw "The native Windows runtime build failed with exit code $ExitCode. Full logs: $($Build.LogBase).log and $($Build.LogBase).stderr.log"
    }
    Write-Host ("Native runtime build finished in {0:N1}s." -f $Build.Started.Elapsed.TotalSeconds)
    Remove-Item -LiteralPath "$($Build.LogBase).log", "$($Build.LogBase).stderr.log" -Force -ErrorAction SilentlyContinue
}
function Stop-ParallelRuntimeBuild($Build) {
    if ($Build -and -not $Build.Process.HasExited) {
        # The whole tree: the child script, its cargo and rustc processes. Only processes this script started.
        & taskkill.exe /PID $Build.Process.Id /T /F 2>&1 | Out-Null
        $global:LASTEXITCODE = 0
    }
}

# Same CEF cache location contract as build-macos-app.sh: cef-dll-sys's build
# script downloads the CEF binary distribution into CEF_PATH.
$CefCacheDir = Join-Path $GpuiDir "build/cef-cache"
$env:CEF_PATH = $CefCacheDir
# cef-dll-sys uses CEF_PATH/<CEF build>/ only when that folder exists and
# otherwise accepts an older distribution sitting in CEF_PATH, so create the
# pinned build's folder first and stage only from it (see cef-distribution.sh).
# The runtime half links no CEF and runs without the cef-rs reference checkout.
if ($BuildPhase -ne "compile-runtime") {
    $CefRsManifest = Join-Path $RepoRoot ".dependencies/cef-rs/Cargo.toml"
    $CefBuildMatch = Select-String -Path $CefRsManifest -Pattern '^version = "[^"+]*\+([^"]+)"$' |
        Select-Object -First 1
    if (-not $CefBuildMatch) {
        throw "Could not read the pinned CEF build from $CefRsManifest"
    }
    $CefVersionedDir = Join-Path $CefCacheDir $CefBuildMatch.Matches[0].Groups[1].Value
    New-Item -ItemType Directory -Force -Path $CefVersionedDir | Out-Null
}
$env:ZIG_GLOBAL_CACHE_DIR = Join-Path $RepoRoot "build/zig-global-cache"
New-Item -ItemType Directory -Force -Path $env:ZIG_GLOBAL_CACHE_DIR | Out-Null

$RuntimeBuild = $null
if ($LocalStart -and $BuildPhase -eq "all" -and $env:GHOSTEX_START_SERIAL_BUILD -ne "1") {
    $RuntimeBuild = Start-ParallelRuntimeBuild
    $BuildRuntime = $false
}
try {
    if ($BuildApp) {
        # 1) Sidebar bundle (same steps as the macOS script).
        # CDXC:Build 2026-12-12 WHY: a local start skips Tailwind and Vite when the pages' inputs match the last build, with the inputs build-macos-sidebar.sh hashes (generated CSS is an output, so it is excluded).
        $SidebarStampKey = "cef-sidebar-bundle"
        $SidebarOutputs = @(
            (Join-Path $RepoRoot "packages/core-ui/styles/shadcn.generated.css"),
            (Join-Path $GpuiDir "dist/sidebar/manage.html"),
            (Join-Path $GpuiDir "dist/sidebar/work.html")
        )
        $SidebarDigest = if ($LocalStart) {
            Get-InputFingerprint @(
                "--value", "cef-sidebar-bundle-windows-v1",
                "--exclude-path", (Join-Path $RepoRoot "packages/core-ui/styles/shadcn.generated.css"),
                "--value", "bun=$((& bun --version | Out-String).Trim())",
                "--path", $PSCommandPath,
                "--path", (Join-Path $GpuiDir "vite.config.ts"),
                "--path", (Join-Path $GpuiDir "tsconfig.json"),
                "--path", (Join-Path $GpuiDir "manage.html"),
                "--path", (Join-Path $GpuiDir "work.html"),
                "--path", (Join-Path $GpuiDir "sidebar"),
                "--path", (Join-Path $GpuiDir "views"),
                "--path", (Join-Path $RepoRoot "packages/core-ui"),
                "--path", (Join-Path $RepoRoot "packages/components"),
                "--path", (Join-Path $RepoRoot "packages/shared"),
                "--path", (Join-Path $RepoRoot "tooling/docs-classic-assets.ts"),
                "--path", (Join-Path $RepoRoot "package.json"),
                "--path", (Join-Path $RepoRoot "bun.lock"),
                "--path", (Join-Path $RepoRoot "tsconfig.json")
            )
        }
        if ($SidebarDigest -and (Test-LocalStamp $SidebarStampKey $SidebarDigest $SidebarOutputs)) {
            Write-Host "CEF sidebar bundle is current; skipping web build."
        }
        else {
            Push-Location $RepoRoot
            try {
                bun x tailwindcss -i packages/core-ui/styles/shadcn.css -o packages/core-ui/styles/shadcn.generated.css --minify
                if ($LASTEXITCODE -ne 0) { throw "tailwindcss (sidebar CSS) failed" }
                & (Join-Path $RepoRoot "node_modules/.bin/vite.exe") build --config (Join-Path $GpuiDir "vite.config.ts")
                if ($LASTEXITCODE -ne 0) { throw "vite build failed" }
            }
            finally {
                Pop-Location
            }
            if ($SidebarDigest) { Write-LocalStamp $SidebarStampKey $SidebarDigest }
        }

        # 2) Rust binaries (bootstrap, main app, CEF helper, and installer launcher). Requires MSVC toolchain, cmake,
        # and ninja (cef-dll-sys builds libcef_dll_wrapper), plus Zig 0.17.x for
        # libghostty-vt (GHOSTEX_ZIG override honored by apps/desktop/build.rs).
        # CDXC:Build 2026-12-12 WHY: a local start stages ghostex-gpui.exe as Ghostex.exe (no on-demand components, so no CEF-free bootstrap) and never packs an installer, so it compiles only the app and its CEF helper; the bins share no library crate, so leaving the others out changes nothing else.
        $DesktopBins = if ($LocalStart -and -not $OnDemandComponents) {
            @("--bin", "ghostex-gpui", "--bin", "ghostex-gpui-cef-helper")
        }
        else {
            @("--bin", "ghostex-gpui-cef-bootstrap", "--bin", "ghostex-gpui", "--bin", "ghostex-gpui-cef-helper", "--bin", "ghostex-windows-installer", "--bin", "ghostex-windows-installer-pack")
        }
        Push-Location $GpuiDir
        try {
            Invoke-CargoReleaseBuild ($DesktopBins + (Get-LocalStartProfileArguments "ghostex-gpui"))
            if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
        }
        finally {
            Pop-Location
        }
    }

    if ($RuntimeBuild) {
        Wait-ParallelRuntimeBuild $RuntimeBuild
    }
}
finally {
    Stop-ParallelRuntimeBuild $RuntimeBuild
}

if ($BuildRuntime) {
    Push-Location (Join-Path $RepoRoot "server")
    try {
        # The app ships gxserver.exe alone (ghostex.exe is made on the PC, apps/desktop/src/windows_cli_link.rs); ghostex.exe is still compiled because .github/workflows/release-gpui-windows.yml checks and uploads it.
        # CDXC:Build 2026-12-12 WHY: a local start skips ghostex.exe; it is a second link of the whole gxserver library on every server edit, and nothing local reads it.
        $ServerBins = if ($LocalStart) { @("--bin", "gxserver") } else { @("--bin", "gxserver", "--bin", "ghostex") }
        Invoke-CargoReleaseBuild ($ServerBins + (Get-LocalStartProfileArguments "gxserver"))
        if ($LASTEXITCODE -ne 0) { throw "Native Windows runtime build failed" }
    }
    finally { Pop-Location }
    # CDXC:HelperNames 2026-11-21: wmx.exe's Windows version information names it "Ghostex Sessions" in Firewall and Defender dialogs and Task Manager (.dependencies/wmx/build.rs reads these).
    $env:WMX_FILE_DESCRIPTION = "Ghostex Sessions"
    $env:WMX_PRODUCT_NAME = "Ghostex"
    $env:WMX_PRODUCT_VERSION = $ReleaseVersion
    Push-Location (Join-Path $RepoRoot ".dependencies/wmx")
    try {
        Invoke-CargoReleaseBuild @("--locked")
        if ($LASTEXITCODE -ne 0) { throw "wmx build failed" }
    }
    finally { Pop-Location }
    # The tray icon's helper, which gxserver starts from beside itself (CDXC:Tray in server/src/tray/supervisor.rs).
    Push-Location (Join-Path $RepoRoot "apps/tray-helper")
    try {
        Invoke-CargoReleaseBuild @("--locked")
        if ($LASTEXITCODE -ne 0) { throw "Tray helper build failed" }
    }
    finally { Pop-Location }
}

# CDXC:PromptEditor 2026-09-16 WHY:
# Ctrl+G needs the standalone helper as well as Code. Omitting it made every Windows build report the prompt editor unavailable.
if ($BuildRuntime) {
    # CDXC:Build 2026-12-12 WHY: a local start skips the prompt editor page when its inputs match the last build (the macOS start stamps the same editor sources; the client-storage check this script also runs is done by the xtask on every start).
    $EditorWebStampKey = "prompt-editor-web"
    $EditorWebOutputs = @((Join-Path $RepoRoot "apps/editor/dist/web/index.html"))
    $EditorWebDigest = if ($LocalStart) {
        Get-InputFingerprint @(
            "--value", "prompt-editor-web-windows-v1",
            # The page does not import Tailwind's output, which the parallel sidebar build may be rewriting right now.
            "--exclude-path", (Join-Path $RepoRoot "packages/core-ui/styles/shadcn.generated.css"),
            "--value", "bun=$((& bun --version | Out-String).Trim())",
            "--path", (Join-Path $RepoRoot "apps/editor/web"),
            "--path", (Join-Path $RepoRoot "apps/editor/scripts/build-editor-web.mjs"),
            "--path", (Join-Path $RepoRoot "packages/core-ui"),
            "--path", (Join-Path $RepoRoot "packages/components"),
            "--path", (Join-Path $RepoRoot "packages/shared"),
            "--path", (Join-Path $RepoRoot "package.json"),
            "--path", (Join-Path $RepoRoot "bun.lock"),
            "--path", (Join-Path $RepoRoot "tsconfig.json")
        )
    }
    if ($EditorWebDigest -and (Test-LocalStamp $EditorWebStampKey $EditorWebDigest $EditorWebOutputs)) {
        Write-Host "Prompt editor page is current; skipping its build."
    }
    else {
        Push-Location $RepoRoot
        try {
            bun apps/editor/scripts/build-editor-web.mjs
            if ($LASTEXITCODE -ne 0) { throw "Prompt editor page build failed" }
        }
        finally { Pop-Location }
        if ($EditorWebDigest) { Write-LocalStamp $EditorWebStampKey $EditorWebDigest }
    }
    # Built from inside its folder so cargo reads apps/editor/desktop/.cargo/config.toml (the static C runtime).
    Push-Location (Join-Path $RepoRoot "apps/editor/desktop")
    try {
        Invoke-CargoReleaseBuild @()
        if ($LASTEXITCODE -ne 0) { throw "Prompt editor helper build failed" }
    }
    finally { Pop-Location }
}

if ($BuildPhase -like "compile*") {
    Write-Host "Compiled $AppName ($ReleaseArch, $BuildPhase); staging deferred to the stage phase"
    exit 0
}

# CDXC:Release 2026-09-14 WHY:
# The native editor payload is consumed only by staging. Building it during compile made both Windows Rust cache jobs fail on the editor's pinned Node requirement before reaching cargo.
# CDXC:Release 2026-09-16 WHY:
# The release workflow hands the verified native editor component archive to the script through GHOSTEX_WINDOWS_NATIVE_CODE_SERVER_ARCHIVE.
# Without it the script reuses the published component when the code-server tree is clean and builds from source otherwise, so local builds keep working without CI.
if (-not $NativeCodeOnDemand) {
    & (Join-Path $ScriptDir "build-windows-code-server.ps1")
}

# 3) Locate the extracted CEF distribution. cef-dll-sys may export either a
# flat Windows payload or the upstream Release/ + Resources/ layout.
$LibCef = Get-ChildItem -Path $CefVersionedDir -Recurse -File -Filter "libcef.dll" |
    Select-Object -First 1
if (-not $LibCef) {
    throw "cef-rs did not produce libcef.dll under $CefVersionedDir"
}
$CefRelease = $LibCef.Directory
$CefResources = $CefRelease.FullName
if (-not (Test-Path (Join-Path $CefResources "icudtl.dat"))) {
    $CefResources = Join-Path (Split-Path -Parent $CefRelease.FullName) "Resources"
    if (-not (Test-Path (Join-Path $CefResources "icudtl.dat"))) {
        throw "CEF resources with icudtl.dat were not found beside libcef.dll or at $CefResources"
    }
}
$CefDistributionRoot = if (Test-Path (Join-Path $CefRelease.FullName "include/cef_version.h")) {
    $CefRelease.FullName
} else {
    Split-Path -Parent $CefRelease.FullName
}
$CefVersionHeader = Join-Path $CefDistributionRoot "include/cef_version.h"
if (-not (Test-Path $CefVersionHeader)) {
    throw "Could not locate cef_version.h for $($CefRelease.FullName)"
}
$CefVersionMatch = Select-String -Path $CefVersionHeader -Pattern '^#define CEF_VERSION "([^"]+)"$' |
    Select-Object -First 1
if (-not $CefVersionMatch) {
    throw "Could not resolve the CEF component version from $CefVersionHeader"
}
$CefComponentVersion = $CefVersionMatch.Matches[0].Groups[1].Value -replace '[^A-Za-z0-9._-]', '-'

# CDXC:PlatformSupport 2026-09-14 WHY:
# Native session hosts outlive the app and keep their executable mapped.
# Retire the old runtime before staging so rebuilding does not kill agents or fail on a locked host executable.
$PreviousNativeRuntime = Join-Path $AppDir "resources/native"
if (Test-Path $PreviousNativeRuntime) {
    $RetiredNativeRoot = Join-Path $GpuiDir "build/windows/retired-native-runtimes"
    New-Item -ItemType Directory -Force -Path $RetiredNativeRoot | Out-Null
    Get-ChildItem -LiteralPath $RetiredNativeRoot -Directory | ForEach-Object {
        try { Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction Stop }
        catch { Write-Verbose "A retired native runtime is still in use." }
    }
    Move-Item -LiteralPath $PreviousNativeRuntime -Destination (Join-Path $RetiredNativeRoot ([Guid]::NewGuid().ToString("N")))
}

<#
CDXC:Build 2026-12-12 WHY:
A local start no longer empties the staged folder and copies ~1GB back into it (the CEF payload, the native editor's ~6,000 files, skills, pages). It syncs instead: a file is copied only when its size or time differs (Copy-Item and robocopy keep the source's time), whole trees are mirrored with robocopy /MIR, and at the end every entry this run did not stage is deleted, so a file the build stopped producing still disappears from the staged app. Release staging keeps the empty-and-copy path.
#>
$SyncStaging = $LocalStart -and -not $OnDemandComponents
$AppDirFull = [IO.Path]::GetFullPath($AppDir).TrimEnd('\')
$StagedWhole = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
$StagedAncestors = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
function Add-StagedPath([string]$Path) {
    $Full = [IO.Path]::GetFullPath($Path).TrimEnd('\')
    [void]$StagedWhole.Add($Full)
    $Parent = Split-Path -Parent $Full
    while ($Parent -and $Parent.Length -gt $AppDirFull.Length) {
        [void]$StagedAncestors.Add($Parent)
        $Parent = Split-Path -Parent $Parent
    }
}
function Copy-StagedFile([string]$Source, [string]$Destination) {
    if (-not $SyncStaging) {
        Copy-Item -LiteralPath $Source -Destination $Destination
        return
    }
    $From = Get-Item -LiteralPath $Source -Force
    $To = Get-Item -LiteralPath $Destination -Force -ErrorAction SilentlyContinue
    if (-not $To -or $To.Length -ne $From.Length -or $To.LastWriteTimeUtc -ne $From.LastWriteTimeUtc) {
        Copy-Item -LiteralPath $Source -Destination $Destination -Force
    }
    Add-StagedPath $Destination
}
function Copy-StagedFiles([string]$SourceDir, [string]$Pattern, [string]$DestinationDir) {
    if (-not $SyncStaging) {
        Copy-Item (Join-Path $SourceDir $Pattern) $DestinationDir
        return
    }
    foreach ($File in @(Get-ChildItem -LiteralPath $SourceDir -File -Force | Where-Object { $_.Name -like $Pattern })) {
        Copy-StagedFile $File.FullName (Join-Path $DestinationDir $File.Name)
    }
}
function Copy-StagedTree([string]$Source, [string]$Destination, [switch]$Force) {
    if (-not $SyncStaging) {
        Copy-Item -Recurse -LiteralPath $Source -Destination $Destination -Force:$Force
        return
    }
    $From = [IO.Path]::GetFullPath($Source).TrimEnd('\')
    $To = [IO.Path]::GetFullPath($Destination).TrimEnd('\')
    & robocopy $From $To /MIR /R:2 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Could not sync $From into $To (robocopy exit code $LASTEXITCODE)" }
    $global:LASTEXITCODE = 0
    Add-StagedPath $To
}
# Deletes what this run did not stage: entries staged whole are kept as they are, folders that only hold staged entries are walked.
function Remove-UnstagedEntries([string]$Directory) {
    foreach ($Entry in @(Get-ChildItem -LiteralPath $Directory -Force)) {
        $Full = $Entry.FullName.TrimEnd('\')
        if ($StagedWhole.Contains($Full)) { continue }
        if ($StagedAncestors.Contains($Full) -and $Entry.PSIsContainer) {
            Remove-UnstagedEntries $Full
            continue
        }
        Remove-Item -LiteralPath $Full -Recurse -Force
    }
}

# 4) Stage the app directory. Clear generated contents without deleting the
# directory inode, because a terminal may still have the staged directory as
# its working directory after the previous app process exits.
if ((Test-Path $AppDir) -and -not $SyncStaging) {
    Get-ChildItem -LiteralPath $AppDir -Force | Remove-Item -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $AppDir | Out-Null

# CDXC:CefRuntime 2026-09-28 WHY: with on-demand components Ghostex.exe only launches
# ghostex-gpui-runtime.exe. The runtime delay-loads libcef.dll and downloads the sealed `cef`
# component only when the user installs the web runtime, so the app folder carries no CEF files.
if ($OnDemandComponents) {
    Copy-Item (Join-Path $GpuiDir "target/release/ghostex-gpui-cef-bootstrap.exe") (Join-Path $AppDir "Ghostex.exe")
    Copy-Item (Join-Path $GpuiDir "target/release/ghostex-gpui.exe") (Join-Path $AppDir "ghostex-gpui-runtime.exe")
}
else {
    Copy-StagedFile (Join-Path $GpuiDir "target/release/ghostex-gpui.exe") (Join-Path $AppDir "Ghostex.exe")
}
Copy-StagedFile (Join-Path $GpuiDir "target/release/ghostex-gpui-cef-helper.exe") (Join-Path $AppDir "ghostex-gpui-cef-helper.exe")
$SwiftshaderIcd = @(
    (Join-Path $CefRelease.FullName "vk_swiftshader_icd.json"),
    (Join-Path $CefResources "vk_swiftshader_icd.json")
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
$Locales = @(
    (Join-Path $CefRelease.FullName "locales"),
    (Join-Path $CefResources "locales")
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $Locales) {
    throw "CEF locales were not found beside libcef.dll or at $CefResources"
}
if (-not $OnDemandComponents) {
    Copy-StagedFiles $CefRelease.FullName "*.dll" $AppDir
    Copy-StagedFiles $CefRelease.FullName "*.pak" $AppDir
    Copy-StagedFiles $CefRelease.FullName "*.dat" $AppDir
    Copy-StagedFiles $CefRelease.FullName "*.bin" $AppDir
    if ($CefResources -ne $CefRelease.FullName) {
        Copy-StagedFiles $CefResources "*.pak" $AppDir
        Copy-StagedFiles $CefResources "*.dat" $AppDir
        Copy-StagedFiles $CefResources "*.bin" $AppDir
    }
    if ($SwiftshaderIcd) { Copy-StagedFile $SwiftshaderIcd (Join-Path $AppDir (Split-Path -Leaf $SwiftshaderIcd)) }
    Copy-StagedTree $Locales (Join-Path $AppDir "locales")
}
New-Item -ItemType Directory -Force -Path (Join-Path $AppDir "dist") | Out-Null
Copy-StagedTree (Join-Path $GpuiDir "dist/sidebar") (Join-Path $AppDir "dist/sidebar")
# Completion and copy sounds, played from resources/sounds beside the executable.
# Keep in step with build-windows-app-wsl.sh, build-linux-app.sh and the macOS asset list in build-macos-app.sh.
$SoundResources = Join-Path $AppDir "resources/sounds"
New-Item -ItemType Directory -Force -Path $SoundResources | Out-Null
Copy-StagedFiles (Join-Path $RepoRoot "media/sounds") "*.mp3" $SoundResources
# The licence notices of the bundled third-party parts (the theme preset palettes among them).
Copy-StagedFile (Join-Path $RepoRoot "THIRD_PARTY_NOTICES.md") (Join-Path $AppDir "resources/THIRD_PARTY_NOTICES.md")

$ComponentRoot = Join-Path $RepoRoot "build/on-demand-components"
$ComponentAssetDir = Join-Path $ComponentRoot "assets"
$ComponentManifest = Join-Path $ComponentRoot "components.json"
if ($OnDemandComponents) {
    $CefComponentStage = Join-Path $ComponentRoot "cef-windows-$ReleaseArch-stage"
    $CefComponentAsset = Join-Path $ComponentAssetDir "cef-$CefComponentVersion-windows-$ReleaseArch.tar.gz"
    New-Item -ItemType Directory -Force -Path $ComponentAssetDir | Out-Null
    # CDXC:Build 2026-10-18 WHY: Windows PowerShell 5.1 (what local `cargo xtask start` runs) writes UTF8 with a BOM, which the Node component sealer rejects.
    [IO.File]::WriteAllText($ComponentManifest, '{"components":{}}' + "`n", [Text.UTF8Encoding]::new($false))
    if (Test-Path $CefComponentStage) { Remove-Item -Recurse -Force $CefComponentStage }
    New-Item -ItemType Directory -Force -Path $CefComponentStage | Out-Null
    foreach ($sourceRoot in @($CefRelease.FullName, $CefResources) | Select-Object -Unique) {
        foreach ($pattern in @("*.dll", "*.pak", "*.dat", "*.bin")) {
            Copy-Item (Join-Path $sourceRoot $pattern) $CefComponentStage -ErrorAction SilentlyContinue
        }
    }
    if ($SwiftshaderIcd) { Copy-Item -LiteralPath $SwiftshaderIcd $CefComponentStage }
    Copy-Item -Recurse -LiteralPath $Locales -Destination (Join-Path $CefComponentStage "locales")
    & $GitBash (Join-Path $RepoRoot "tooling/release-gpui/create-deterministic-tar.sh") $CefComponentStage $CefComponentAsset --windows-component
    if ($LASTEXITCODE -ne 0) { throw "Could not create the deterministic Windows CEF component asset" }
    Remove-Item -Recurse -Force $CefComponentStage
    & node (Join-Path $RepoRoot "tooling/release-gpui/publish-component.mjs") `
        --metadata-only `
        --require-published-match `
        --component cef `
        --version $CefComponentVersion `
        --platform "windows-$ReleaseArch" `
        --asset-dir $ComponentAssetDir `
        --output $ComponentManifest
    if ($LASTEXITCODE -ne 0) { throw "Could not seal Windows CEF component metadata" }
}

$PromptEditorResources = Join-Path $AppDir "resources/GhostexEditor"
New-Item -ItemType Directory -Force -Path $PromptEditorResources | Out-Null
Copy-StagedFile (Join-Path $RepoRoot "apps/editor/desktop/target/release/ghostex-editor.exe") (Join-Path $PromptEditorResources "GhostexEditor.exe")
Copy-StagedTree (Join-Path $RepoRoot "apps/editor/dist/web") (Join-Path $PromptEditorResources "web")

# Both environments ship their matching runtime. Source/code-server remains
# an optional WSL component.
$NativeResources = Join-Path $AppDir "resources/native"
New-Item -ItemType Directory -Force -Path $NativeResources | Out-Null
# ghostex.exe is gxserver.exe under the CLI's name: the app makes it a hard link on the PC, because the installer package cannot hold links (CDXC:Release 2026-10-23 in server/src/main.rs).
Copy-StagedFile (Join-Path $RepoRoot "server/target/release/gxserver.exe") (Join-Path $NativeResources "gxserver.exe")
Copy-StagedFile (Join-Path $RepoRoot ".dependencies/wmx/target/release/wmx.exe") (Join-Path $NativeResources "wmx.exe")
Copy-StagedFile (Join-Path $RepoRoot "apps/tray-helper/target/release/ghostex-tray.exe") (Join-Path $NativeResources "ghostex-tray.exe")
# CDXC:AgentSkills 2026-09-27 WHY:
# The native CLI resolves its offline skill catalog next to resources/native.
# First-run setup must work without a source checkout or a GitHub download.
Copy-StagedTree (Join-Path $RepoRoot "skills") (Join-Path $AppDir "resources/skills")
& (Join-Path $PSScriptRoot "write-windows-native-identity.ps1") -AppDir $AppDir
Add-StagedPath (Join-Path $AppDir "resources/build-identity.json")
$WslArchive = $env:GHOSTEX_WINDOWS_WSL_GXSERVER_ARCHIVE
$WslCodeServerArchive = $env:GHOSTEX_WINDOWS_WSL_CODE_SERVER_ARCHIVE
$RequireWslArchive = $env:GHOSTEX_WINDOWS_REQUIRE_WSL_RUNTIME -ne "0"
$RequireSourceArchive = $OnDemandComponents
$WslOnDemandAssets = @()
# CDXC:Release 2026-10-20 WHY: release builds list the WSL gxserver archive in the sealed on-demand manifest instead of bundling it (27 MB): it is the same gxserver-linux-<arch>.tar.gz every release already attaches, and the app downloads it on the first WSL setup or update. Dev builds keep bundling the archive they rebuild from source, which is never uploaded.
# SEE-ALSO: resolve_packaged_gxserver in apps/desktop/src/windows_terminal_backend/platform/packaged_install.rs, tooling/release-gpui/windows.ps1, tooling/release-gpui/assemble.mjs.
if ($OnDemandComponents -and $WslArchive -and (Test-Path $WslArchive)) {
    $WslOnDemandAssets = @([ordered]@{
        bytes = (Get-Item -LiteralPath $WslArchive).Length
        key = "gxserver-linux-$ReleaseArch"
        name = "gxserver-linux-$ReleaseArch.tar.gz"
        sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $WslArchive).Hash.ToLowerInvariant()
    })
}
elseif ($WslArchive -and (Test-Path $WslArchive)) {
    $WslResources = Join-Path $AppDir "resources/wsl"
    New-Item -ItemType Directory -Force -Path $WslResources | Out-Null
    $StagedWslArchive = Join-Path $WslResources "gxserver-linux-$ReleaseArch.tar.gz"
    Copy-StagedFile $WslArchive $StagedWslArchive
    Add-StagedPath "$StagedWslArchive.sha256"
    $Sha256 = [Security.Cryptography.SHA256]::Create()
    $ArchiveStream = [IO.File]::OpenRead($StagedWslArchive)
    try {
        $StagedWslSha = -join ($Sha256.ComputeHash($ArchiveStream) | ForEach-Object {
            $_.ToString("x2")
        })
    }
    finally {
        $ArchiveStream.Dispose()
        $Sha256.Dispose()
    }
    [IO.File]::WriteAllText(
        "$StagedWslArchive.sha256",
        "$StagedWslSha`n",
        [Text.UTF8Encoding]::new($false)
    )
}
elseif ($RequireWslArchive) {
    throw "Required WSL gxserver archive is missing: $WslArchive"
}
if ($WslCodeServerArchive -and (Test-Path $WslCodeServerArchive)) {
    $ComponentVersion = $env:GHOSTEX_CODE_SERVER_COMPONENT_VERSION
    if (-not $ComponentVersion) {
        $ComponentVersion = (& node (Join-Path $RepoRoot "tooling/release-gpui/code-server-component-identity.mjs") --root (Join-Path $RepoRoot ".dependencies/code-server")).Trim()
        if ($LASTEXITCODE -ne 0 -or -not $ComponentVersion) {
            throw "Could not resolve the code-server component payload identity"
        }
    }
    $ExpectedArchiveName = "code-server-$ComponentVersion-linux-$ReleaseArch.tar.gz"
    if ((Split-Path -Leaf $WslCodeServerArchive) -ne $ExpectedArchiveName) {
        throw "WSL code-server archive identity mismatch: expected $ExpectedArchiveName"
    }
    <#
    CDXC:Build 2026-12-12 WHY:
    Sealing the WSL code-server component re-verifies the 268MB archive, copies it, re-tars and gzips it, hashes it, and has publish-component.mjs download the published copy to compare (--require-published-match), on every start. Its result depends only on the archive (named by its content identity, plus its size, time and sidecar), the sealing tools and the platform, so a local start reuses the sealed asset and the components.json it wrote while those and the sealed files themselves are unchanged. A run with a component signing key always seals, and releases (no GHOSTEX_LOCAL_START) always seal.
    #>
    $SealComponentAsset = Join-Path $ComponentAssetDir "code-server-$ComponentVersion-windows-$ReleaseArch.tar.gz"
    $SealStampKey = "wsl-code-server-component-$ReleaseArch"
    $SealedManifestCopy = Join-Path $LocalBuildCacheDir "$SealStampKey.components.json"
    $SealInputs = $null
    if ($LocalStart -and -not $NativeCodeOnDemand -and -not $env:GHOSTEX_COMPONENT_SIGNING_KEY) {
        $SealArchiveItem = Get-Item -LiteralPath $WslCodeServerArchive
        $SealToolHashes = foreach ($Tool in @("create-deterministic-tar.sh", "publish-component.mjs", "verify-code-server-archive.mjs", "component-signing.mjs")) {
            (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $RepoRoot "tooling/release-gpui/$Tool")).Hash
        }
        $SealInputs = @(
            "wsl-code-server-seal-v1",
            "platform=windows-$ReleaseArch",
            "archive=$ExpectedArchiveName|$($SealArchiveItem.Length)|$($SealArchiveItem.LastWriteTimeUtc.Ticks)",
            "sidecar=$((Get-Content -LiteralPath "$WslCodeServerArchive.sha256" -Raw).Trim())",
            "tools=$($SealToolHashes -join ',')"
        ) -join "`n"
    }
    # What the sealing left behind: every code-server asset of this version (the sealer reads them all) and the components.json copy.
    function Get-SealDigest {
        $Outputs = @(Get-ChildItem -LiteralPath $ComponentAssetDir -File -Filter "code-server-$ComponentVersion-*" -ErrorAction SilentlyContinue |
            Sort-Object Name | ForEach-Object { "$($_.Name)|$($_.Length)|$($_.LastWriteTimeUtc.Ticks)" })
        $Manifest = if (Test-Path -LiteralPath $SealedManifestCopy) { (Get-FileHash -Algorithm SHA256 -LiteralPath $SealedManifestCopy).Hash } else { "missing" }
        return Get-TextSha256 ("$SealInputs`n" + ($Outputs -join "`n") + "`nmanifest=$Manifest")
    }
    if ($SealInputs -and (Test-LocalStamp $SealStampKey (Get-SealDigest) @($SealComponentAsset, "$SealComponentAsset.sha256", $SealedManifestCopy))) {
        Copy-Item -LiteralPath $SealedManifestCopy -Destination $ComponentManifest -Force
        Write-Host "WSL code-server component is already sealed for $ComponentVersion; reusing it."
    }
    else {
        & node (Join-Path $RepoRoot "tooling/release-gpui/verify-code-server-archive.mjs") `
            --archive $WslCodeServerArchive `
            --version $ComponentVersion `
            --platform "linux-$ReleaseArch"
        if ($LASTEXITCODE -ne 0) {
            throw "WSL code-server archive verification failed"
        }
        $ComponentStage = Join-Path $ComponentRoot "windows-$ReleaseArch-stage"
        $InnerArchiveName = $ExpectedArchiveName
        $ComponentAsset = Join-Path $ComponentAssetDir "code-server-$ComponentVersion-windows-$ReleaseArch.tar.gz"
        New-Item -ItemType Directory -Force -Path $ComponentAssetDir | Out-Null
        if (Test-Path $ComponentStage) { Remove-Item -Recurse -Force $ComponentStage }
        New-Item -ItemType Directory -Force -Path $ComponentStage | Out-Null
        Copy-Item $WslCodeServerArchive (Join-Path $ComponentStage $InnerArchiveName)
        Copy-Item "$WslCodeServerArchive.sha256" (Join-Path $ComponentStage "$InnerArchiveName.sha256")
        & $GitBash (Join-Path $RepoRoot "tooling/release-gpui/create-deterministic-tar.sh") $ComponentStage $ComponentAsset --windows-component
        if ($LASTEXITCODE -ne 0) { throw "Could not create the deterministic Windows code-server component asset" }
        Remove-Item -Recurse -Force $ComponentStage
        if ($NativeCodeOnDemand) {
            # The sealer below reads every code-server-<version>-<platform>.tar.gz in the asset folder, so the native editor joins the same component entry.
            $NativeArchiveName = "code-server-$ComponentVersion-windows-native-$ReleaseArch.tar.gz"
            if ((Split-Path -Leaf $NativeCodeServerArchive) -ne $NativeArchiveName) {
                throw "Native Windows editor archive identity mismatch: expected $NativeArchiveName"
            }
            & node (Join-Path $RepoRoot "tooling/release-gpui/verify-windows-native-code-server-archive.mjs") `
                --archive $NativeCodeServerArchive `
                --version $ComponentVersion `
                --platform "windows-native-$ReleaseArch"
            if ($LASTEXITCODE -ne 0) { throw "Native Windows editor archive verification failed" }
            Copy-Item -LiteralPath $NativeCodeServerArchive, "$NativeCodeServerArchive.sha256" -Destination $ComponentAssetDir
        }
        $ComponentAssetSha = (Get-FileHash -Algorithm SHA256 $ComponentAsset).Hash.ToLowerInvariant()
        [IO.File]::WriteAllText(
            "$ComponentAsset.sha256",
            "$ComponentAssetSha  $(Split-Path -Leaf $ComponentAsset)`n",
            [Text.UTF8Encoding]::new($false)
        )
        & node (Join-Path $RepoRoot "tooling/release-gpui/publish-component.mjs") `
            --metadata-only `
            --require-published-match `
            --component code-server `
            --version $ComponentVersion `
            --platform "windows-$ReleaseArch" `
            --asset-dir $ComponentAssetDir `
            --require-sha256-sidecars `
            --output $ComponentManifest
        if ($LASTEXITCODE -ne 0) { throw "Could not seal Windows code-server component metadata" }
        if ($SealInputs) {
            New-Item -ItemType Directory -Force -Path $LocalBuildCacheDir | Out-Null
            Copy-Item -LiteralPath $ComponentManifest -Destination $SealedManifestCopy -Force
            Write-LocalStamp $SealStampKey (Get-SealDigest)
        }
    }
}
elseif ($RequireSourceArchive) {
    throw "Required WSL Source archive is missing: $WslCodeServerArchive"
}

if ($OnDemandComponents -or ($WslCodeServerArchive -and (Test-Path $WslCodeServerArchive))) {
    $OnDemandBuildManifest = Join-Path $ComponentRoot "windows-$ReleaseArch-assets.json"
    $OnDemandBuildPayload = [ordered]@{ assets = $WslOnDemandAssets; version = $ReleaseVersion } |
        ConvertTo-Json -Depth 4
    [IO.File]::WriteAllText(
        $OnDemandBuildManifest,
        "$OnDemandBuildPayload`n",
        [Text.UTF8Encoding]::new($false)
    )
    $ResourcesDir = Join-Path $AppDir "resources"
    New-Item -ItemType Directory -Force -Path $ResourcesDir | Out-Null
    # Collab, the sharing extension gxserver downloads when the owner installs it
    # (server/src/collab_shim/install.rs); release builds only (GHOSTEX_COLLAB_SEAL=1).
    if ($env:GHOSTEX_COLLAB_SEAL -eq "1") {
        if (!(Test-Path $ComponentManifest)) {
            New-Item -ItemType Directory -Force -Path $ComponentRoot | Out-Null
            [IO.File]::WriteAllText($ComponentManifest, '{"components":{}}' + "`n", [Text.UTF8Encoding]::new($false))
        }
        & $GitBash (Join-Path $RepoRoot "tooling/collab/seal-component.sh") "windows-$ReleaseArch" $ComponentManifest
        if ($LASTEXITCODE -ne 0) { throw "Could not record the Collab component" }
    }
    # The language files gxserver downloads when the Language setting picks one
    # (server/src/languages.rs); release builds only (GHOSTEX_LANGUAGES_SEAL=1).
    if ($env:GHOSTEX_LANGUAGES_SEAL -eq "1") {
        if (!(Test-Path $ComponentManifest)) {
            New-Item -ItemType Directory -Force -Path $ComponentRoot | Out-Null
            [IO.File]::WriteAllText($ComponentManifest, '{"components":{}}' + "`n", [Text.UTF8Encoding]::new($false))
        }
        & $GitBash (Join-Path $RepoRoot "tooling/i18n/seal-languages.sh") $ComponentManifest
        if ($LASTEXITCODE -ne 0) { throw "Could not record the language files" }
    }
    # The grammars of the ten heaviest languages, downloaded on first use
    # (apps/desktop/src/app/native_docs/code_grammars.rs); release builds only (GHOSTEX_CODE_GRAMMARS_SEAL=1).
    if ($env:GHOSTEX_CODE_GRAMMARS_SEAL -eq "1") {
        if (!(Test-Path $ComponentManifest)) {
            New-Item -ItemType Directory -Force -Path $ComponentRoot | Out-Null
            [IO.File]::WriteAllText($ComponentManifest, '{"components":{}}' + "`n", [Text.UTF8Encoding]::new($false))
        }
        & $GitBash (Join-Path $RepoRoot "tooling/code-grammars/seal-component.sh") "windows-$ReleaseArch" $ComponentManifest
        if ($LASTEXITCODE -ne 0) { throw "Could not record the code-grammars component" }
    }
    & node (Join-Path $RepoRoot "tooling/release-gpui/on-demand-manifest.mjs") seal `
        --build-manifest $OnDemandBuildManifest `
        --component-manifest $ComponentManifest `
        --output (Join-Path $ResourcesDir "on-demand-resources.json") `
        --repo "maddada/Ghostex"
    if ($LASTEXITCODE -ne 0) { throw "Could not seal the Windows on-demand manifest" }
    Add-StagedPath (Join-Path $ResourcesDir "on-demand-resources.json")
}

# A build without the published native editor archive packages the editor beside the desktop runtime; the WSL editor remains a separate Linux component.
if (-not $NativeCodeOnDemand) {
    $NativeCodeRoot = Join-Path $GpuiDir "build/native-code-server"
    if (!(Test-Path (Join-Path $NativeCodeRoot "lib/node.exe")) -or
        !(Test-Path (Join-Path $NativeCodeRoot "lib/vscode/out/server-main.js"))) {
        throw "The native Windows editor build did not produce the required staging payload."
    }
    Copy-StagedTree $NativeCodeRoot (Join-Path $AppDir "code-server") -Force
    # CDXC:Release 2026-09-16 WHY:
    # The native editor payload is an immutable, version-free component reused across releases, so the app version and commit are stamped on the staged copy here, not at build time.
    # A reused payload therefore reports the current release exactly like a freshly built one. The on-demand copy keeps code-server's own version, like the macOS and WSL editors.
    $StagedPackagePath = Join-Path $AppDir "code-server/package.json"
    $StagedPackage = Get-Content $StagedPackagePath -Raw | ConvertFrom-Json
    $StagedPackage.version = $ReleaseVersion
    # The wrapper reports the code-server revision it was built from; the gitlink resolves even when the submodule is not initialized.
    $StagedPackage | Add-Member -NotePropertyName commit -NotePropertyValue ((& git -C $RepoRoot rev-parse "HEAD:.dependencies/code-server").Trim()) -Force
    [IO.File]::WriteAllText($StagedPackagePath, ($StagedPackage | ConvertTo-Json -Depth 100), [Text.UTF8Encoding]::new($false))
}
# A local build (`cargo xtask start`) bundles the grammar library of the ten heaviest languages in
# resources/code-grammars, so they colour with nothing to download; a release seals the downloadable
# component instead (CDXC:Highlighting 2026-12-03 in apps/desktop/src/app/native_docs/code_grammars.rs).
# Built from its own folder so its .cargo/config.toml links the C runtime statically.
if (-not $OnDemandComponents -and $env:GHOSTEX_LOCAL_CODE_GRAMMARS -ne "0") {
    $CodeGrammarsTarget = Join-Path $RepoRoot "build/code-grammars/target"
    Push-Location (Join-Path $RepoRoot "tooling/code-grammars")
    try {
        cargo build --release --locked --lib --target-dir $CodeGrammarsTarget
        if ($LASTEXITCODE -ne 0) { throw "The code-grammars library build failed" }
    }
    finally { Pop-Location }
    $CodeGrammarsLibrary = (Join-Path $CodeGrammarsTarget "release/ghostex_code_grammars.dll").Replace('\', '/')
    $CodeGrammarsDir = (Join-Path $AppDir "resources/code-grammars").Replace('\', '/')
    # A synced staging folder still holds the last run's copy; start it empty as a wiped folder would.
    if ($SyncStaging -and (Test-Path -LiteralPath $CodeGrammarsDir)) { Remove-Item -LiteralPath $CodeGrammarsDir -Recurse -Force }
    Add-StagedPath $CodeGrammarsDir
    & $GitBash (Join-Path $RepoRoot "tooling/code-grammars/build-component.sh") --platform "windows-$ReleaseArch" `
        --library $CodeGrammarsLibrary --stage-only $CodeGrammarsDir | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not stage the code-grammars library" }
}
# A local build carries its own copy of every language file in resources/languages/<code>/strings.json,
# since it has no sealed record to download one from (CDXC:Languages 2026-12-03 in
# apps/desktop/scripts/build-macos-app.sh). GHOSTEX_LOCAL_LANGUAGE_FILES=0 leaves it out.
if (-not $OnDemandComponents -and $env:GHOSTEX_LOCAL_LANGUAGE_FILES -ne "0") {
    $LanguageFilesDir = Join-Path $AppDir "resources/languages"
    if (Test-Path -LiteralPath $LanguageFilesDir) { Remove-Item -LiteralPath $LanguageFilesDir -Recurse -Force }
    & node (Join-Path $RepoRoot "tooling/i18n/build-language-files.mjs") --files-only --out $LanguageFilesDir | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not stage the language files" }
    Remove-Item -LiteralPath (Join-Path $LanguageFilesDir "languages.json") -Force -ErrorAction SilentlyContinue
    Add-StagedPath $LanguageFilesDir
}
if ($SyncStaging) {
    Remove-UnstagedEntries $AppDirFull
}
Write-Host "Staged $AppDir"
