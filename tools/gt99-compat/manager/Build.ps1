param([Parameter(Mandatory=$true)][string]$Adapter,
      [Parameter(Mandatory=$true)][string]$Compatibility,
      [Parameter(Mandatory=$true)][string]$Benchmarks,
      [Parameter(Mandatory=$true)][string]$OutputFolder,
      [string]$Roslyn)
$ErrorActionPreference = 'Stop'
$flags = @()
if ($Roslyn) {
    $compiler = $Roslyn
    $flags = @('/deterministic+', '/debug-')
} else {
    $compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
}
if ((Get-FileHash -LiteralPath $Compatibility).Hash -ne '680752bb3c73b155f2f4830a51ee1c15388f9314b921c2e6dedb015464b6c721') {
    throw 'Use the verified Events-0.9.3.gtmod package.'
}
$homeDir = [IO.Path]::GetFullPath($OutputFolder)
$support = Join-Path $homeDir 'support'
[IO.Directory]::CreateDirectory($support) | Out-Null
if((Split-Path $Compatibility -Leaf) -ne "Events-0.9.3.gtmod" -or (Test-Path "$support/GT99LAB Player.exe")){throw "Keep the package name. Use a clean preview folder."}
foreach ($item in @($Adapter,$Compatibility)) {
    $target = Join-Path $support (Split-Path $item -Leaf)
    if ((Resolve-Path $item).Path -ne $target) {Copy-Item -LiteralPath $item -Destination $target}
}
& "$support/gt99-compat.exe" package-measurements (Resolve-Path -LiteralPath $Benchmarks).Path "$support/measurements.zst"
if ($LASTEXITCODE) {throw 'Use the matching GT99LAB benchmark sources and an empty output directory.'}
$hash = (Get-FileHash -LiteralPath "$support/gt99-compat.exe").Hash
$pin = Join-Path $env:TEMP ("gt99-" + [guid]::NewGuid().ToString('N') + '.cs')
try {
    Set-Content -LiteralPath $pin -Encoding ASCII -Value ('[assembly:System.Reflection.AssemblyProduct("GT99 Mod Manager")][assembly:System.Reflection.AssemblyInformationalVersion("0.3.0-rc.5")][assembly:System.Reflection.AssemblyFileVersion("0.3.0.11")] static class BuildPin { internal const string Adapter = "' + $hash + '"; }')
    & $compiler @flags /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /nowarn:0649 /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Web.Extensions.dll "/out:$homeDir\GT99 Mod Manager.exe" "$PSScriptRoot\Bridge.cs" "$PSScriptRoot\Manager.cs" "$PSScriptRoot\Editor.cs" "$PSScriptRoot\EventForms.cs" "$PSScriptRoot\Rivals.cs" "$PSScriptRoot\Compatibility.cs" $pin
    if ($LASTEXITCODE) {throw "csc exited $LASTEXITCODE"}
} finally {
    Remove-Item -LiteralPath $pin -ErrorAction SilentlyContinue
}

$readme = Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\..\..\README.md') -Encoding UTF8 -Raw
$readme = $readme -replace ' \[Get the Windows ZIP\].*?sha256\)\.', ''
[IO.File]::WriteAllText((Join-Path $homeDir 'README.md'),$readme.Replace("`r`n","`n"),[Text.UTF8Encoding]::new($false))
