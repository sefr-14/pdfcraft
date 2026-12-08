# Fork-only (sefr-14/pdfcraft, SYNC.18c2): the PDF Overlay portable zip for Windows.
#
# .github/workflows/overlay-windows.yml runs this twice:
#   -Mode Check    before anything compiles: every file the zip will hold exists and is not empty,
#                  each craft-fonts family has its licence, the zip paths are ones the updater
#                  accepts, and NOTICE carries the IJG acknowledgement and option-ext's source.
#   -Mode Package  after the build: the same checks, then the zip, which is reopened and must hold
#                  exactly the expected files, at the expected sizes, under "<Package>/".
#
# $Files below is the one list of what the zip holds (licenses/README.txt describes it). To test the
# packaging without a Rust build, run it with pwsh and two placeholder executables:
#   pwsh packaging/windows/overlay-package.ps1 -Mode Package -Package <name> -BinDir <folder> -Dist <folder>
# after the workflow's "Collect the font licences" step has filled <Dist>/font-licences.

[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Check', 'Package')][string]$Mode,
    # The zip's name without ".zip", which is also its top folder (Package mode only).
    [string]$Package = '',
    # The repository checkout.
    [string]$Root = '.',
    # The folder holding pdfcraft.exe and pdfcraft-cli.exe (Package mode only).
    [string]$BinDir = '',
    # Where the font licences were collected and where the zip is written.
    [string]$Dist = 'dist'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Root = (Resolve-Path -LiteralPath $Root).Path
if (-not [System.IO.Path]::IsPathRooted($Dist)) { $Dist = Join-Path $Root $Dist }

# Source (relative to the repository) and path inside the zip's top folder.
$Files = @(
    @('packaging/windows/portable.txt', 'portable.txt'),
    @('LICENSE-MIT', 'LICENSE-MIT'),
    @('LICENSE-APACHE', 'LICENSE-APACHE'),
    @('NOTICE', 'NOTICE'),
    @('README.md', 'README.md'),
    @('assets/app-icon/LICENSE-document.txt', 'LICENSE-document.txt'),
    @('assets/app-icon/pdfcraft-document-orange.ico', 'pdfcraft-document-orange.ico'),
    @('licenses/README.txt', 'licenses/README.txt'),
    @('licenses/THIRD-PARTY-CRATES.txt', 'licenses/THIRD-PARTY-CRATES.txt'),
    @('ATTRIBUTION.md', 'licenses/ATTRIBUTION.md'),
    @('assets/icons/LICENSE-lucide.txt', 'licenses/LICENSE-lucide.txt'),
    @('assets/fonts/OFL-Inter.txt', 'licenses/OFL-Inter.txt'),
    @('assets/fonts/OFL-JetBrainsMono.txt', 'licenses/OFL-JetBrainsMono.txt'),
    @('assets/fonts/OFL-DancingScript.txt', 'licenses/OFL-DancingScript.txt'),
    # The shared PDF backend's bundled data (craft-libs' hayro-interpret and hayro-cmap, since
    # upstream #2068): the Foxit standard-14 fonts, the CGATS colour profile and the CMaps.
    @('licenses/pdf-backend/hayro-interpret/assets/LICENSE_FOXIT', 'licenses/LICENSE_FOXIT'),
    @('licenses/pdf-backend/hayro-interpret/assets/CGATS_LICENSE.txt', 'licenses/CGATS_LICENSE.txt'),
    @('licenses/pdf-backend/hayro-cmap/LICENSE.txt', 'licenses/LICENSE-adobe-cmaps.txt'),
    @('assets/app-icon/LICENSE.txt', 'licenses/LICENSE-app-icon.txt'),
    @('licenses/ICU4X-LICENSE.txt', 'licenses/ICU4X-LICENSE.txt'),
    @('licenses/prc-rs-LICENSE.txt', 'licenses/prc-rs-LICENSE.txt'),
    @('licenses/epaint_default_fonts/Hack-Regular.txt', 'licenses/epaint_default_fonts/Hack-Regular.txt'),
    @('licenses/epaint_default_fonts/OFL.txt', 'licenses/epaint_default_fonts/OFL.txt'),
    @('licenses/epaint_default_fonts/UFL.txt', 'licenses/epaint_default_fonts/UFL.txt'),
    @('licenses/epaint_default_fonts/emoji-icon-font-mit-license.txt', 'licenses/epaint_default_fonts/emoji-icon-font-mit-license.txt'),
    # jpeg-encoder's licences and its IJG and SIMD notices (SYNC.18b, the owner's approval of IJG),
    # flat in licenses/ because the updater accepts no other subfolder there.
    @('licenses/jpeg-encoder-0.6.1/LICENSE-MIT', 'licenses/jpeg-encoder-0.6.1-LICENSE-MIT.txt'),
    @('licenses/jpeg-encoder-0.6.1/LICENSE-APACHE', 'licenses/jpeg-encoder-0.6.1-LICENSE-APACHE.txt'),
    @('licenses/jpeg-encoder-0.6.1/IJG-NOTICE.txt', 'licenses/jpeg-encoder-0.6.1-IJG-NOTICE.txt'),
    @('licenses/jpeg-encoder-0.6.1/SIMD-NOTICE.txt', 'licenses/jpeg-encoder-0.6.1-SIMD-NOTICE.txt'),
    @('licenses/jpeg-encoder-0.6.1/SOURCE.json', 'licenses/jpeg-encoder-0.6.1-SOURCE.json.txt'),
    # option-ext's MPL-2.0 text and where its exact source is, and webpki-roots' CDLA text (SYNC.18c2,
    # the owner's approval of each licence for that crate only).
    @('licenses/option-ext-0.2.0/LICENSE.txt', 'licenses/option-ext-0.2.0-LICENSE-MPL-2.0.txt'),
    @('licenses/option-ext-0.2.0/SOURCE.txt', 'licenses/option-ext-0.2.0-SOURCE.txt'),
    @('licenses/webpki-roots-1.0.11/LICENSE', 'licenses/webpki-roots-1.0.11-LICENSE-CDLA-Permissive-2.0.txt'),
    @('licenses/webpki-roots-1.0.11/SOURCE.txt', 'licenses/webpki-roots-1.0.11-SOURCE.txt')
)

# Statements NOTICE must carry: the IJG licence's condition (SYNC.18b), and where option-ext's
# MPL-2.0 source is (MPL-2.0 section 3.2; SYNC.18c2).
$RequiredNotices = @(
    'This software is based in part on the work of the Independent JPEG Group.',
    'https://static.crates.io/crates/option-ext/option-ext-0.2.0.crate'
)

# Guard: the in-app updater refuses the whole package if any path is not one of these. This mirrors
# is_allowed in crates/overlay-update/src/paths.rs; change both together.
$RootFiles = @('pdfcraft.exe', 'pdfcraft-cli.exe', 'portable.txt', 'LICENSE-MIT', 'LICENSE-APACHE',
    'NOTICE', 'README.md', 'LICENSE-document.txt', 'pdfcraft-document-orange.ico')
function Test-PlainName([string]$s) {
    return ($s -cmatch '^[A-Za-z0-9._-]+$') -and -not $s.StartsWith('.')
}
function Test-UpdaterAllows([string]$p) {
    if ($RootFiles -ccontains $p) { return $true }
    $parts = $p.Split('/')
    if ($parts.Count -eq 2 -and $parts[0] -ceq 'licenses') {
        $n = $parts[1]
        return (Test-PlainName $n) -and ($n.EndsWith('.txt', 'Ordinal') -or $n.EndsWith('.md', 'Ordinal') -or $n -ceq 'LICENSE_FOXIT')
    }
    if ($parts.Count -eq 3 -and $parts[0] -ceq 'licenses' -and $parts[1] -ceq 'epaint_default_fonts') {
        return (Test-PlainName $parts[2]) -and $parts[2].EndsWith('.txt', 'Ordinal')
    }
    return $false
}

$problems = [System.Collections.Generic.List[string]]::new()
$items = [System.Collections.Generic.List[object]]::new()
foreach ($f in $Files) {
    $items.Add([pscustomobject]@{ From = (Join-Path $Root $f[0]); Source = $f[0]; To = $f[1] })
}

# Every craft-fonts family's licence (SYNC.18c1), collected from the pinned checkout by the workflow.
$fontDir = Join-Path $Dist 'font-licences'
$familiesFile = Join-Path $Dist 'font-families.txt'
if (-not (Test-Path -LiteralPath $familiesFile -PathType Leaf)) {
    $problems.Add("$familiesFile is missing: run the workflow's ""Collect the font licences"" step first")
} else {
    $families = @(Get-Content -LiteralPath $familiesFile | Where-Object { $_ -ne '' })
    if ($families.Count -eq 0) { $problems.Add("$familiesFile lists no craft-fonts family") }
    foreach ($family in $families) {
        $name = "OFL-$family.txt"
        $items.Add([pscustomobject]@{ From = (Join-Path $fontDir $name); Source = "font-licences/$name"; To = "licenses/$name" })
    }
    if (Test-Path -LiteralPath $fontDir -PathType Container) {
        foreach ($extra in Get-ChildItem -LiteralPath $fontDir -File) {
            if (-not ($extra.Name -cmatch '^OFL-(.+)\.txt$' -and $families -ccontains $Matches[1])) {
                $problems.Add("font-licences/$($extra.Name) belongs to no family in font-families.txt")
            }
        }
    }
}

if ($Mode -eq 'Package') {
    if ($Package -eq '') { $problems.Add('-Package is required in Package mode') }
    if ($BinDir -eq '') { $problems.Add('-BinDir is required in Package mode') }
    foreach ($exe in 'pdfcraft.exe', 'pdfcraft-cli.exe') {
        $items.Add([pscustomobject]@{ From = (Join-Path $BinDir $exe); Source = "$BinDir/$exe"; To = $exe })
    }
}

$targets = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($i in $items) {
    if (-not (Test-Path -LiteralPath $i.From -PathType Leaf)) {
        $problems.Add("$($i.Source) is missing (for $($i.To))")
    } elseif ((Get-Item -LiteralPath $i.From).Length -eq 0) {
        $problems.Add("$($i.Source) is empty (for $($i.To))")
    }
    if (-not $targets.Add($i.To)) { $problems.Add("$($i.To) would be written twice (names are compared ignoring case)") }
    if (-not (Test-UpdaterAllows $i.To)) { $problems.Add("$($i.To) is not a path the updater accepts (crates/overlay-update/src/paths.rs)") }
}

$notice = Join-Path $Root 'NOTICE'
if (Test-Path -LiteralPath $notice -PathType Leaf) {
    $text = (Get-Content -LiteralPath $notice -Raw) -replace '\s+', ' '
    foreach ($sentence in $RequiredNotices) {
        if (-not $text.Contains($sentence)) { $problems.Add("NOTICE lacks a required statement: $sentence") }
    }
}

if ($problems.Count -gt 0) {
    foreach ($p in $problems) { Write-Host "::error::$p" }
    throw "the packaging inputs are incomplete ($($problems.Count) problems)"
}

if ($Mode -eq 'Check') {
    Write-Host "packaging inputs: $($items.Count) files, all present, and every zip path one the updater accepts"
    return
}

# Package.
$stage = Join-Path $Dist $Package
$zip = Join-Path $Dist "$Package.zip"
foreach ($old in $stage, $zip) {
    if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Recurse -Force }
}
foreach ($i in $items) {
    $dest = Join-Path $stage $i.To
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest) | Out-Null
    Copy-Item -LiteralPath $i.From -Destination $dest
}
Compress-Archive -LiteralPath $stage -DestinationPath $zip

# Reopen the zip: exactly the expected files, with "/" separators, at their sizes.
$expected = [System.Collections.Generic.Dictionary[string, long]]::new([StringComparer]::Ordinal)
foreach ($i in $items) { $expected["$Package/$($i.To)"] = (Get-Item -LiteralPath $i.From).Length }
$seen = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$inventory = [System.Collections.Generic.List[string]]::new()
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::OpenRead($zip)
try {
    foreach ($e in $archive.Entries) {
        $n = $e.FullName
        if ($n.Contains('\')) { $problems.Add("zip entry $n uses '\' instead of '/'"); continue }
        if ($n.EndsWith('/')) {
            $isRoot = $n -ceq "$Package/"
            $holdsFiles = @($expected.Keys | Where-Object { $_.StartsWith($n, 'Ordinal') }).Count -gt 0
            if (-not ($isRoot -or $holdsFiles)) { $problems.Add("zip has an unexpected folder $n") }
            continue
        }
        if (-not $seen.Add($n)) { $problems.Add("zip entry $n appears twice"); continue }
        if (-not $expected.ContainsKey($n)) { $problems.Add("zip has an unexpected file $n"); continue }
        if ($e.Length -ne $expected[$n]) { $problems.Add("zip entry $n is $($e.Length) bytes, not $($expected[$n])") }
        $inventory.Add(('{0,10}  {1}' -f $e.Length, $n))
    }
} finally {
    $archive.Dispose()
}
foreach ($k in $expected.Keys) {
    if (-not $seen.Contains($k)) { $problems.Add("zip is missing $k") }
}
if ($problems.Count -gt 0) {
    foreach ($p in $problems) { Write-Host "::error::$p" }
    throw "the zip is not what was packed ($($problems.Count) problems)"
}
Write-Host "$Package.zip holds $($seen.Count) files:"
$inventory | Sort-Object { $_.Substring(12) } -CaseSensitive | ForEach-Object { Write-Host $_ }
Get-Item -LiteralPath $zip | Format-Table Name, Length
