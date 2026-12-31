# Runs without elevation. All paths are supplied by the Rust process.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$zip = Join-Path $env:VSS_STAGE 'uv.zip'
$url = 'https://files.pythonhosted.org/packages/38/82/94f08992eeb193dc3d5baac437d1867cd37f040f34c7b1a4b1bde2bc4b4b/uv-0.8.22-py3-none-win_amd64.whl'
Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne 'cda349c9ea53644d8d9ceae30db71616b733eb5330375ab4259765aef494b74e') {
    throw 'Invalid uv checksum'
}
Expand-Archive -LiteralPath $zip -DestinationPath $env:VSS_STAGE
$uv = Join-Path $env:VSS_STAGE 'uv-0.8.22.data/scripts/uv.exe'
& $uv --no-config venv --managed-python --python 3.11 --seed $env:VSS_ENV
if ($LASTEXITCODE -ne 0) { throw 'Python setup failed' }
