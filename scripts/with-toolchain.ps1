<#
.SYNOPSIS
Runs a command with the Rust GNU toolchain and portable w64devkit binutils configured on PATH.
#>
param(
    [Parameter(Mandatory = $true, ValueFromRemainingArguments = $true)]
    [string[]]$Command
)

$toolchainBin = Join-Path $env:USERPROFILE ".rustup\toolchains\stable-x86_64-pc-windows-gnu\bin"
$selfContainedLinker = Join-Path $env:USERPROFILE ".rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained\x86_64-w64-mingw32-gcc.exe"
$w64DevkitBin = "D:\Aakesh\Tools\w64devkit\bin"

if (Test-Path $selfContainedLinker) {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $selfContainedLinker
}

$extraFront = if (Test-Path $toolchainBin) { "$toolchainBin;" } else { "" }
$extraBack = if (Test-Path $w64DevkitBin) { ";$w64DevkitBin" } else { "" }
$env:PATH = "$extraFront$env:PATH$extraBack"

$exe = $Command[0]
$rest = if ($Command.Length -gt 1) { $Command[1..($Command.Length - 1)] } else { @() }
& $exe @rest
exit $LASTEXITCODE
