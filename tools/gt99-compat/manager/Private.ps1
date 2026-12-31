# Standalone manager only. The two reviewed SHA-256 digests are source inputs.
param([Parameter(Mandatory)][string]$Out,
 [string]$Original,[string]$Worker,[string]$Compatibility,
 [string]$VS='C:\Program Files\Microsoft Visual Studio\2022\Community')
$ErrorActionPreference='Stop'
$repo=(Resolve-Path -LiteralPath "$PSScriptRoot\..\..\..").Path
$out=[IO.Path]::GetFullPath($Out)
if(Test-Path -LiteralPath $out){throw 'Use a fresh output directory'}
if((rustc -V) -ne 'rustc 1.92.0 (ded5c06cf 2025-12-08)'){throw 'Use Rust 1.92.0 MSVC'}
if(!(rustc -vV | Select-String '^host: x86_64-pc-windows-msvc$')){throw 'Use Windows x64'}
if(!$env:CARGO_HOME){$env:CARGO_HOME="$HOME\.cargo"}
$csc="$VS\MSBuild\Current\Bin\Roslyn\csc.exe"
$ml="$VS\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\ml64.exe"
New-Item -ItemType Directory "$out\dist"|Out-Null
if($Original){
 $Original=(Resolve-Path -LiteralPath $Original).Path
 if((Get-FileHash $Original).Hash -ne '21b71d34a7c3946bec9318a795dd2dc41867dbc88dd95f6ed786e3b9b989a599'){throw 'Expected the stock retail 0.9.3 binary'}
 $Worker="$out\worker.json"
 $Compatibility="$out\Events-0.9.3.gtmod"
 python -B "$PSScriptRoot\MeasureProfile.py" $repo $ml $Original $Worker
 if($LASTEXITCODE){throw 'Measurement profile failed'}
 python -B "$PSScriptRoot\Compatibility.py" $repo $ml $csc $Original $Compatibility
 if($LASTEXITCODE){throw 'Events generation failed'}
}
$env:GT99_WORKER_PROFILE=(Resolve-Path -LiteralPath $Worker).Path
$Compatibility=(Resolve-Path -LiteralPath $Compatibility).Path
if((Get-FileHash $env:GT99_WORKER_PROFILE).Hash -ne 'b77754318affed034ceb6f96fe0a13642ae6a12283893324a7376046c45e3627'){throw 'Worker profile mismatch'}
$env:CARGO_TARGET_DIR="$out\target"
$ErrorActionPreference='Stop'
function Set-Paths([string]$folder,[string]$ref){
 $env:CARGO_ENCODED_RUSTFLAGS=(@('-Awarnings','-Clink-arg=/Brepro','-Cdebuginfo=0',"--remap-path-prefix=$folder=/project","--remap-path-prefix=$env:CARGO_HOME=/registry","--remap-path-prefix=$($env:CARGO_HOME.Replace('\','/'))=/registry","--remap-path-prefix=$env:CARGO_TARGET_DIR=/build") -join [char]31)
 $env:CARGO_INCREMENTAL=0
 $env:CARGO_PROFILE_RELEASE_DEBUG=0
 $env:CARGO_BUILD_JOBS=4
}

Set-Paths $repo $repo
Push-Location $repo
try {
 cargo build --locked --offline --release -p gt99-compat
 if($LASTEXITCODE){throw 'Adapter failed'}
 & "$PSScriptRoot\Build.ps1" -Adapter "$env:CARGO_TARGET_DIR\release\gt99-compat.exe" -Compatibility $Compatibility -Benchmarks "$repo\benchmarks" -OutputFolder "$out\Portable" -Roslyn $csc
 python -B -X utf8 "$PSScriptRoot\Private.py" "$out\Portable" "$out\dist"
 if($LASTEXITCODE){throw 'Distribution failed'}
} finally {Pop-Location}

