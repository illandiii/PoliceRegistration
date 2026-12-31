param([string]$GameExe = (Join-Path $PSScriptRoot '..\..\build\game_scarlett_master.exe'))
$ErrorActionPreference = 'Stop'
$revision = '4e6f1473ef2384a24f3f5149c839bb2c933d2428'
$release = 'target\x86_64-pc-windows-msvc\release'
function Invoke-ProjectTool([string]$Tool, [string[]]$Arguments) {
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed with code $LASTEXITCODE" }
}
Push-Location -LiteralPath $PSScriptRoot
try {
    if (!(Test-Path -LiteralPath '.build\viper')) {
        Invoke-ProjectTool git @('clone','--no-checkout','https://github.com/viper-community/viper.git','.build/viper')
        Invoke-ProjectTool git @('-C','.build/viper','checkout','--detach',$revision)
    }
    if ((git -C .build/viper rev-parse HEAD) -ne $revision) { throw 'Unexpected VIper revision' }
    Invoke-ProjectTool rustc @('--edition','2021','--test','verify/shop_tests.rs','-o','.build/policy-tests.exe')
    Invoke-ProjectTool '.\.build\policy-tests.exe' @()
    Invoke-ProjectTool rustc @('--edition','2021','--test','verify/registered_tests.rs','-o','.build/registered-tests.exe')
    Invoke-ProjectTool '.\.build\registered-tests.exe' @()
    foreach ($project in @('.build\viper\loader\asi','.build\viper\loader\core','.')) {
        Push-Location -LiteralPath $project
        try { Invoke-ProjectTool cargo @('build','--release','--locked') }
        finally { Pop-Location }
    }
    $dll = Join-Path $PSScriptRoot "$release\police_registration.dll"
    # Run host code outside the mod's DLL-only linker configuration.
    $verify = @('run','--locked','--manifest-path',"$PSScriptRoot\verify\Cargo.toml",'--',$dll,
        "$PSScriptRoot\.build\viper\loader\asi\$release\viper_asi.dll",
        "$PSScriptRoot\.build\viper\loader\core\$release\viper_core.dll")
    if ($GameExe) { $verify += (Resolve-Path -LiteralPath $GameExe).Path }
    Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
    try { Invoke-ProjectTool cargo $verify }
    finally { Pop-Location }
    $package = 'dist\mods'
    New-Item -ItemType Directory -Force -Path "$package\viper\core","$package\viper\mods" | Out-Null
    Copy-Item -LiteralPath ".build\viper\loader\asi\$release\viper_asi.dll" -Destination $package
    Copy-Item -LiteralPath ".build\viper\loader\core\$release\viper_core.dll" -Destination "$package\viper\core"
    Invoke-ProjectTool python @('verify/stage_layout.py',$dll)
    Copy-Item -LiteralPath README.md,VALIANT_VERIFICATION.md,LICENSE -Destination dist
    Copy-Item -LiteralPath registry\Kerosene-LICENSE.txt -Destination dist
    Get-ChildItem -LiteralPath $package -Recurse -File | Where-Object { !$_.LinkType } | ForEach-Object {
        $path = $_.FullName.Substring((Resolve-Path 'dist').Path.Length + 1)
        '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash,$path
    } | Set-Content -LiteralPath dist\SHA256SUMS.txt -Encoding ASCII
    Write-Output 'Verified and packaged in dist. No live installation.'
} finally { Pop-Location }
