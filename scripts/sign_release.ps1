param(
    [switch]$CheckOnly,
    [string]$Thumbprint = "",
    [string]$EnvThumbprintVar = "FF_SIGN_CERT_THUMBPRINT",
    [string]$PfxPath = "",
    [string]$PfxPasswordEnv = "",
    [string]$TimestampServer = "http://timestamp.digicert.com",
    [string]$ReleaseDir = "D:\Aakesh\H-Launcher\release\v0.1.0-rc"
)

$ErrorActionPreference = "Stop"

function Resolve-OfficialSignTool {
    $candidates = New-Object System.Collections.Generic.List[string]
    foreach ($root in @(
        "C:\Program Files (x86)\Windows Kits\10\bin",
        "D:\Aakesh\Tools\WinSDKBuildTools\bin",
        "$env:USERPROFILE\.nuget\packages\microsoft.windows.sdk.buildtools"
    )) {
        if (Test-Path $root) {
            Get-ChildItem $root -Recurse -Filter "signtool.exe" -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match "\\x64\\signtool\.exe$" } |
                Sort-Object FullName -Descending |
                ForEach-Object { $candidates.Add($_.FullName) }
        }
    }
    $pathCmd = Get-Command "signtool.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
    if ($pathCmd) { $candidates.Add($pathCmd) }

    foreach ($c in ($candidates | Select-Object -Unique)) {
        $stSig = Get-AuthenticodeSignature $c -ErrorAction SilentlyContinue
        if ($stSig -and $stSig.Status -eq "Valid" -and $stSig.SignerCertificate.Subject -match "Microsoft") {
            return [pscustomobject]@{ Path = $c; Signer = $stSig.SignerCertificate.Subject }
        }
    }
    return $null
}

function Assert-ValidProductionCertificate([System.Security.Cryptography.X509Certificates.X509Certificate2]$cert, [bool]$requirePrivateKey) {
    $now = Get-Date
    if ($cert.Subject -eq $cert.Issuer) {
        throw "Refusing self-signed certificate ($($cert.Subject)). Production release requires an accredited CA Authenticode certificate."
    }
    if ($now -lt $cert.NotBefore -or $now -gt $cert.NotAfter) {
        throw "Certificate ($($cert.Subject)) is outside its validity window ($($cert.NotBefore) .. $($cert.NotAfter))."
    }
    if ($requirePrivateKey -and -not $cert.HasPrivateKey) {
        throw "Certificate ($($cert.Subject)) has no associated private key on this host."
    }
    $chain = [System.Security.Cryptography.X509Certificates.X509Chain]::new()
    $chain.ChainPolicy.RevocationMode = [System.Security.Cryptography.X509Certificates.X509RevocationMode]::Online
    $chain.ChainPolicy.VerificationFlags = [System.Security.Cryptography.X509Certificates.X509VerificationFlags]::NoFlag
    if (-not $chain.Build($cert)) {
        $reasons = ($chain.ChainStatus | ForEach-Object { $_.StatusInformation.Trim() }) -join "; "
        throw "Certificate chain validation failed for $($cert.Subject): $reasons"
    }
}

function Invoke-SignAndVerify([string]$signtoolExe, [string[]]$signArgs, [string]$targetPath) {
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $signtoolExe @signArgs
        $sRc = $LASTEXITCODE
        if ($sRc -eq 0) {
            & $signtoolExe verify /pa /all $targetPath
            $vRc = $LASTEXITCODE
        } else {
            $vRc = 1
        }
    } finally {
        $ErrorActionPreference = $prevEap
    }
    if ($sRc -ne 0) { throw "signtool sign failed (exit=$sRc) on $targetPath" }
    if ($vRc -ne 0) { throw "signtool verify /pa /all failed (exit=$vRc) on $targetPath" }
    $psSig = Get-AuthenticodeSignature $targetPath
    if ($psSig.Status -ne "Valid") {
        throw "Post-signing Get-AuthenticodeSignature check returned $($psSig.Status) on $targetPath"
    }
}

$targets = @(
    "D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe",
    (Join-Path $ReleaseDir "FF Launcher_0.1.0_x64_en-US.msi"),
    (Join-Path $ReleaseDir "FF Launcher_0.1.0_x64-setup.exe")
)

$stInfo = Resolve-OfficialSignTool
$certs = @(Get-ChildItem Cert:\CurrentUser\My,Cert:\LocalMachine\My -CodeSigningCert -ErrorAction SilentlyContinue)

Write-Host "SIGNTOOL_PATH=$(if ($stInfo) { $stInfo.Path } else { 'NOT_INSTALLED' })"
if ($stInfo) { Write-Host "SIGNTOOL_SIGNER=$($stInfo.Signer)" }
Write-Host "HOST_CODE_SIGNING_CERTS=$($certs.Count)"
foreach ($c in $certs) {
    Write-Host "CERT_FOUND thumb=$($c.Thumbprint) subject=$($c.Subject) issuer=$($c.Issuer) expires=$($c.NotAfter.ToString('yyyy-MM-dd'))"
}

$allSignedValid = $true
foreach ($t in $targets) {
    if (Test-Path $t) {
        $sig = Get-AuthenticodeSignature $t
        if ($sig.Status -ne "Valid") { $allSignedValid = $false }
        Write-Host "TARGET=$(Split-Path -Leaf $t) SIG_STATUS=$($sig.Status) SIGNER=$(if ($sig.SignerCertificate) { $sig.SignerCertificate.Subject } else { 'NONE' })"
    } else {
        $allSignedValid = $false
        Write-Host "TARGET=$(Split-Path -Leaf $t) MISSING"
    }
}

if ($CheckOnly) {
    if (-not $stInfo) {
        Write-Host "SIGNING_STATUS=BLOCKED (Official Windows SDK signtool.exe missing)"
    } elseif (-not $allSignedValid -and $certs.Count -eq 0 -and [string]::IsNullOrWhiteSpace($PfxPath)) {
        Write-Host "SIGNING_STATUS=BLOCKED (No trusted OV/EV code-signing certificate installed; artifacts remain NotSigned)"
    } elseif ($allSignedValid) {
        Write-Host "SIGNING_STATUS=PASS (All release targets Authenticode Valid)"
    } else {
        Write-Host "SIGNING_STATUS=PENDING (Certificate present or ready; run without -CheckOnly to sign)"
    }
    exit 0
}

if (-not $stInfo) {
    Write-Error "Official Microsoft signtool.exe (x64) is required. Install Windows 11 SDK Signing Tools or Microsoft.Windows.SDK.BuildTools."
    exit 2
}

if ([string]::IsNullOrWhiteSpace($Thumbprint) -and -not [string]::IsNullOrWhiteSpace($EnvThumbprintVar)) {
    $fromEnv = [Environment]::GetEnvironmentVariable($EnvThumbprintVar)
    if (-not [string]::IsNullOrWhiteSpace($fromEnv)) { $Thumbprint = $fromEnv.Trim() }
}

if ([string]::IsNullOrWhiteSpace($Thumbprint) -and [string]::IsNullOrWhiteSpace($PfxPath)) {
    Write-Error "BLOCKED: Provide an authorized CA-issued -Thumbprint (or `$env:$EnvThumbprintVar) or -PfxPath. Self-signed certificates are strictly refused."
    exit 2
}

if (-not [string]::IsNullOrWhiteSpace($Thumbprint)) {
    $cert = $certs | Where-Object { $_.Thumbprint -ieq $Thumbprint } | Select-Object -First 1
    if (-not $cert) {
        Write-Error "Certificate thumbprint '$Thumbprint' not found in CurrentUser\My or LocalMachine\My."
        exit 2
    }
    Assert-ValidProductionCertificate -cert $cert -requirePrivateKey $true
    foreach ($t in $targets) {
        if (-not (Test-Path $t)) { throw "Missing target to sign: $t" }
        Invoke-SignAndVerify -signtoolExe $stInfo.Path -signArgs @("sign", "/fd", "SHA256", "/tr", $TimestampServer, "/td", "SHA256", "/sha1", $cert.Thumbprint, $t) -targetPath $t
    }
} else {
    if (-not (Test-Path $PfxPath)) { throw "PFX file not found: $PfxPath" }
    $secPass = if (-not [string]::IsNullOrWhiteSpace($PfxPasswordEnv) -and [Environment]::GetEnvironmentVariable($PfxPasswordEnv)) {
        ConvertTo-SecureString ([Environment]::GetEnvironmentVariable($PfxPasswordEnv)) -AsPlainText -Force
    } else {
        Read-Host -Prompt "Enter PFX password" -AsSecureString
    }
    $pfxCert = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($PfxPath, $secPass)
    Assert-ValidProductionCertificate -cert $pfxCert -requirePrivateKey $false

    $bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($secPass)
    $plainPass = [System.Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
    try {
        foreach ($t in $targets) {
            if (-not (Test-Path $t)) { throw "Missing target to sign: $t" }
            Invoke-SignAndVerify -signtoolExe $stInfo.Path -signArgs @("sign", "/fd", "SHA256", "/tr", $TimestampServer, "/td", "SHA256", "/f", $PfxPath, "/p", $plainPass, $t) -targetPath $t
        }
    } finally {
        [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
        $plainPass = $null
    }
}

$files = Get-ChildItem $ReleaseDir -File | Where-Object { $_.Extension -in ".exe", ".msi" } | Sort-Object Name
$lines = foreach ($f in $files) {
    $h = (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$h  $($f.Name)"
}
$lines | Set-Content (Join-Path $ReleaseDir "SHA256SUMS.txt") -Encoding UTF8
Write-Host "SIGNING_AND_VERIFY_COMPLETE=PASS"
