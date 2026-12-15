# seven-kit.ps1: brings the Windows 7 masters (4x, the orb 8x; drawn new for Bevel95 from Windows
# 7's 100% pictures) into art\assets\seven4 as the raw files the program is built with: the Aero
# delivery into art\assets\seven4, the Windows 7 Basic delivery into art\assets\seven4\basic (kept
# apart: both have a bar-zone and a bar-fade, different pictures).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\seven-kit.ps1 [-Kit <folder>] [-Basic <folder>]
#
# Each kit folder is a delivery's root (the one holding Artwork.csv). They default to
# ..\Bevel95-art-handoff\2026-12-15-seven-final and ..\Bevel95-art-handoff\2026-12-15-seven-basic
# beside this checkout. From the Aero delivery every file it recommends (Integration.csv's preferred
# buffers) is taken but the ones left out on purpose (the four -layout files, the two -transparent
# glyphs, the shield and the three standalone .a fields); from the Basic delivery its smaller import
# (Import.csv: every row but those marked "reuse", which the Aero masters already give). Each file
# is checked for its byte count and SHA-256 against its delivery's Artwork.csv BEFORE anything is
# written: one mismatch and nothing is written at all. Every file is written afresh (a new
# modification time, so cargo sees a swap). A new file also needs its line in art\src\seven4.rs and
# in the private art inventory.
param([string]$Kit = '', [string]$Basic = '')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$handoffs = Join-Path (Split-Path -Parent $root) 'Bevel95-art-handoff'
if (-not $Kit) { $Kit = Join-Path $handoffs '2026-12-15-seven-final' }
if (-not $Basic) { $Basic = Join-Path $handoffs '2026-12-15-seven-basic' }

# Each wanted file of a delivery, checked against its Artwork.csv: @(file name, bytes).
function Get-Checked([string]$folder, [string[]]$names) {
    $artwork = Join-Path $folder 'Artwork.csv'
    if (-not (Test-Path -LiteralPath $artwork)) { throw "not a delivery folder (missing Artwork.csv): $folder" }
    $sums = @{}
    foreach ($row in Import-Csv -LiteralPath $artwork) { $sums[$row.filename] = $row }
    $out = @()
    foreach ($name in $names) {
        $row = $sums[$name]
        if (-not $row) { throw "Refused: $name is not in $artwork. Nothing was written." }
        $file = Join-Path $folder ($name -replace '/', '\')
        if (-not (Test-Path -LiteralPath $file)) { throw "Refused: missing in the delivery: $name. Nothing was written." }
        $bytes = [IO.File]::ReadAllBytes($file)
        if ($bytes.Length -ne [long]$row.bytes) { throw "Refused: $name has $($bytes.Length) bytes, Artwork.csv says $($row.bytes). Nothing was written." }
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $hex = -join ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }) } finally { $sha.Dispose() }
        if ($hex -ne $row.sha256.ToLowerInvariant()) { throw "Refused: $name's SHA-256 is $hex, Artwork.csv says $($row.sha256). Nothing was written." }
        $out += , @((Split-Path -Leaf $file), $bytes)
    }
    , $out
}

# Aero: left out on purpose (2026-12-15): the exact-400% layout sheets, the optional transparent
# glyphs, the network shield, and the DWM shadow and silhouette fields the material already holds.
$integration = Join-Path $Kit 'Integration.csv'
if (-not (Test-Path -LiteralPath $integration)) { throw "not a delivery folder (missing Integration.csv): $Kit" }
$leftOut = '-layout-400|-transparent-400|wifi-signal-shield|dwm-shadow-active|dwm-shadow-inactive|dwm-silhouette'
$aero = Get-Checked $Kit @(Import-Csv -LiteralPath $integration | Where-Object { $_.preferred_buffer -notmatch $leftOut } | ForEach-Object { $_.preferred_buffer })

# Basic: its smaller import (the rows marked "reuse" are given by the Aero masters).
$import = Join-Path $Basic 'Import.csv'
if (-not (Test-Path -LiteralPath $import)) { throw "not a delivery folder (missing Import.csv): $Basic" }
# (PowerShell's names know no case: this one must not be called $basic, the parameter's.)
$basicFiles = Get-Checked $Basic @(Import-Csv -LiteralPath $import | Where-Object { $_.action -ne 'reuse' } | ForEach-Object { $_.file })

$total = 0
foreach ($set in @(@((Join-Path $root 'art\assets\seven4'), $aero), @((Join-Path $root 'art\assets\seven4\basic'), $basicFiles))) {
    New-Item -ItemType Directory -Force $set[0] | Out-Null
    foreach ($c in $set[1]) {
        [IO.File]::WriteAllBytes((Join-Path $set[0] $c[0]), $c[1])
        $total += $c[1].Length
    }
}
"Done: $($aero.Count) Aero files in art\assets\seven4 and $($basicFiles.Count) Basic files in art\assets\seven4\basic, $total bytes, each as its Artwork.csv says. Now build and install (tools\install.ps1)."
