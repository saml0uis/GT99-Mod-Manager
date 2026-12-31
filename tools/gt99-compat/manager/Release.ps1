# The standalone manager has one packaging path for Windows releases.
param([Parameter(Mandatory)][string]$Original,[Parameter(Mandatory)][string]$Out,
      [string]$VS='C:\Program Files\Microsoft Visual Studio\2022\Community')
& "$PSScriptRoot\Private.ps1" -Original $Original -Out $Out -VS $VS
