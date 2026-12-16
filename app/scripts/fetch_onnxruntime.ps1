# 公式の ONNX Runtime(GitHub の microsoft/onnxruntime のリリース、Windows x64)を取ってきて SHA-256 を確かめ、
# onnxruntime.dll と LICENSE・ThirdPartyNotices を置く。Linux 版は fetch_onnxruntime.sh(同じ版)。
# 使い方: pwsh app/scripts/fetch_onnxruntime.ps1 [-Dest 保存先フォルダ]   (既定: app/src-tauri/resources/onnxruntime)
param([string]$Dest = '')

$ErrorActionPreference = 'Stop'

$OrtVersion = '1.32.0'
# 公式の zip の SHA-256。空のままでは取らずに止まる(確かめずに入れないため)。
# メンテナが、リリースのページの値(または最初の CI で取ったファイルの Get-FileHash)をここに書く。
$OrtSha256WinX64 = 'aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127'

$Root = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrEmpty($Dest)) { $Dest = Join-Path $Root 'src-tauri\resources\onnxruntime' }

if ([string]::IsNullOrEmpty($OrtSha256WinX64)) {
    throw "OrtSha256WinX64 が空です。リリースの SHA-256 を書いてから実行してください(確かめずには入れません)"
}

$Asset = "onnxruntime-win-x64-$OrtVersion.zip"
$Url = "https://github.com/microsoft/onnxruntime/releases/download/v$OrtVersion/$Asset"
$Work = Join-Path ([System.IO.Path]::GetTempPath()) ("ort-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $Work | Out-Null
try {
    $Zip = Join-Path $Work $Asset
    Write-Output "get   $Asset"
    Invoke-WebRequest -Uri $Url -OutFile $Zip -UseBasicParsing

    $Got = (Get-FileHash -Algorithm SHA256 -Path $Zip).Hash.ToLowerInvariant()
    if ($Got -ne $OrtSha256WinX64.ToLowerInvariant()) {
        throw "$Asset の SHA-256 が合いません(期待 $OrtSha256WinX64、実際 $Got)"
    }

    # SHA-256 が合ってから展開する
    Expand-Archive -Path $Zip -DestinationPath $Work
    $Src = Join-Path $Work "onnxruntime-win-x64-$OrtVersion"
    New-Item -ItemType Directory -Path $Dest -Force | Out-Null
    # アプリは onnxruntime.dll を読む(ocr_paths)。System32 の古いものを拾わないよう、フルパスで読ませる
    Copy-Item -Path (Join-Path $Src 'lib\onnxruntime.dll') -Destination $Dest -Force
    Copy-Item -Path (Join-Path $Src 'LICENSE') -Destination $Dest -Force
    Copy-Item -Path (Join-Path $Src 'ThirdPartyNotices.txt') -Destination $Dest -Force
    Write-Output "ok    $(Join-Path $Dest 'onnxruntime.dll') (ONNX Runtime $OrtVersion)"
}
finally {
    Remove-Item -Recurse -Force $Work -ErrorAction SilentlyContinue
}
