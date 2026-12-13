param(
    [switch]$CheckOnly,
    [string]$Thumbprint = "",
    [string]$PfxPath = "",
    [string]$TimestampServer = "http://timestamp.digicert.com",
    [string]$ReleaseDir = "D:\Aakesh\H-Launcher\release\v0.1.0-rc"
)

$ErrorActionPreference = "Stop"

$targets = @(
    "D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe",
    (Join-Path $ReleaseDir "FF Launcher_0.1.0_x64_en-US.msi"),
    (Join-Path $ReleaseDir "FF Launcher_0.1.0_x64-setup.exe")
)

$signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Recurse -Filter "signtool.exe" -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match "\\x64\\signtool\.exe$" } |
    Select-Object -First 1 -ExpandProperty FullName

$certs = @(Get-ChildItem Cert:\CurrentUser\My,Cert:\LocalMachine\My -CodeSigningCert -ErrorAction SilentlyContinue)

Write-Host "SIGNTOOL_PATH=$(if ($signtool) { $signtool } else { 'NOT_INSTALLED' })"
Write-Host "HOST_CODE_SIGNING_CERTS=$($certs.Count)"
foreach ($t in $targets) {
    if (Test-Path $t) {
        $sig = Get-AuthenticodeSignature $t
        Write-Host "TARGET=$(Split-Path -Leaf $t) SIG_STATUS=$($sig.Status) SIGNER=$(if ($sig.SignerCertificate) { $sig.SignerCertificate.Subject } else { 'NONE' })"
    } else {
        Write-Host "TARGET=$(Split-Path -Leaf $t) MISSING"
    }
}

if ($CheckOnly) {
    exit 0
}

if (-not $signtool) {
    Write-Error "Windows SDK signtool.exe (x64) is required. Install Windows 11 SDK Signing Tools."
    exit 2
}

if ([string]::IsNullOrWhiteSpace($Thumbprint) -and [string]::IsNullOrWhiteSpace($PfxPath)) {
    Write-Error "Provide an authorized production -Thumbprint or -PfxPath. Self-signed test certificates are disallowed."
    exit 2
}

if (-not [string]::IsNullOrWhiteSpace($Thumbprint)) {
    $cert = $certs | Where-Object { $_.Thumbprint -eq $Thumbprint } | Select-Object -First 1
    if (-not $cert) { throw "Certificate thumbprint '$Thumbprint' not found in CurrentUser\My or LocalMachine\My." }
    if ($cert.Subject -eq $cert.Issuer) {
        throw "Refusing self-signed certificate ($($cert.Subject)). Production release requires an accredited CA Authenticode certificate."
    }
    foreach ($t in $targets) {
        $prevEap = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        try {
            & $signtool sign /fd SHA256 /tr $TimestampServer /td SHA256 /sha1 $Thumbprint $t
            $sRc = $LASTEXITCODE
            if ($sRc -eq 0) { & $signtool verify /pa /all $t; $vRc = $LASTEXITCODE } else { $vRc = 1 }
        } finally { $ErrorActionPreference = $prevEap }
        if ($sRc -ne 0) { throw "signtool sign failed on $t" }
        if ($vRc -ne 0) { throw "signtool verify failed on $t" }
    }
} else {
    if (-not (Test-Path $PfxPath)) { throw "PFX file not found: $PfxPath" }
    $secPass = Read-Host -Prompt "Enter PFX password" -AsSecureString
    $pfxCert = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($PfxPath, $secPass)
    if ($pfxCert.Subject -eq $pfxCert.Issuer) {
        throw "Refusing self-signed PFX certificate ($($pfxCert.Subject)). Production release requires an accredited CA Authenticode certificate."
    }
    $plainPass = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto([System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($secPass))
    try {
        foreach ($t in $targets) {
            $prevEap = $ErrorActionPreference
            $ErrorActionPreference = "Continue"
            try {
                & $signtool sign /fd SHA256 /tr $TimestampServer /td SHA256 /f $PfxPath /p $plainPass $t
                $sRc = $LASTEXITCODE
                if ($sRc -eq 0) { & $signtool verify /pa /all $t; $vRc = $LASTEXITCODE } else { $vRc = 1 }
            } finally { $ErrorActionPreference = $prevEap }
            if ($sRc -ne 0) { throw "signtool sign failed on $t" }
            if ($vRc -ne 0) { throw "signtool verify failed on $t" }
        }
    } finally {
        $plainPass = $null
    }
}

# Regenerate SHA256SUMS.txt after signing modifies PE/MSI/NSIS digests
$files = Get-ChildItem $ReleaseDir -File | Where-Object { $_.Extension -in ".exe", ".msi" } | Sort-Object Name
$lines = foreach ($f in $files) {
    $h = (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$h  $($f.Name)"
}
$lines | Set-Content (Join-Path $ReleaseDir "SHA256SUMS.txt") -Encoding UTF8
Write-Host "SIGNING_AND_VERIFY_COMPLETE=PASS"
