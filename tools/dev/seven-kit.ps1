# seven-kit.ps1: brings the Windows 7 Aero masters (4x, the orb 8x; drawn new for Bevel95 from
# Windows 7's 100% pictures) into art\assets\seven4 as the raw files the program is built with.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\seven-kit.ps1 [-Kit <folder>]
#
# The kit folder is the delivery's root (the one holding Artwork.csv and Integration.csv); it
# defaults to ..\Bevel95-art-handoff\2026-12-15-seven-final beside this checkout. Every file the
# delivery recommends (Integration.csv's preferred buffers) is taken but the ones left out on
# purpose (the four -layout files, the two -transparent glyphs, the shield and the three standalone
# .a fields), each checked for its byte count and SHA-256 against Artwork.csv BEFORE anything is
# written: one mismatch and nothing is written at all. Every file is written afresh (a new
# modification time, so cargo sees a swap). A new file also needs its line in art\src\seven4.rs
# and in the private art inventory.
param([string]$Kit = '')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Kit) { $Kit = Join-Path (Split-Path -Parent $root) 'Bevel95-art-handoff\2026-12-15-seven-final' }
$integration = Join-Path $Kit 'Integration.csv'
$artwork = Join-Path $Kit 'Artwork.csv'
foreach ($f in @($integration, $artwork)) { if (-not (Test-Path -LiteralPath $f)) { throw "not a delivery folder (missing $(Split-Path -Leaf $f)): $Kit" } }

# Left out on purpose (2026-12-15): the exact-400% layout sheets, the optional transparent glyphs,
# the network shield, and the DWM shadow and silhouette fields the material already holds.
$leftOut = '-layout-400|-transparent-400|wifi-signal-shield|dwm-shadow-active|dwm-shadow-inactive|dwm-silhouette'
$wanted = Import-Csv -LiteralPath $integration | Where-Object { $_.preferred_buffer -notmatch $leftOut }
$sums = @{}
foreach ($row in Import-Csv -LiteralPath $artwork) { $sums[$row.filename] = $row }

$checked = @()
foreach ($w in $wanted) {
    $name = $w.preferred_buffer
    $row = $sums[$name]
    if (-not $row) { throw "Refused: $name is not in Artwork.csv. Nothing was written." }
    $file = Join-Path $Kit ($name -replace '/', '\')
    if (-not (Test-Path -LiteralPath $file)) { throw "Refused: missing in the delivery: $name. Nothing was written." }
    $bytes = [IO.File]::ReadAllBytes($file)
    if ($bytes.Length -ne [long]$row.bytes) { throw "Refused: $name has $($bytes.Length) bytes, Artwork.csv says $($row.bytes). Nothing was written." }
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $hex = -join ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }) } finally { $sha.Dispose() }
    if ($hex -ne $row.sha256.ToLowerInvariant()) { throw "Refused: $name's SHA-256 is $hex, Artwork.csv says $($row.sha256). Nothing was written." }
    $checked += , @((Split-Path -Leaf $file), $bytes)
}

$out = Join-Path $root 'art\assets\seven4'
New-Item -ItemType Directory -Force $out | Out-Null
$total = 0
foreach ($c in $checked) {
    [IO.File]::WriteAllBytes((Join-Path $out $c[0]), $c[1])
    $total += $c[1].Length
}
"Done: $($checked.Count) files, $total bytes, each as Artwork.csv says, in art\assets\seven4. Now build and install (tools\install.ps1)."
