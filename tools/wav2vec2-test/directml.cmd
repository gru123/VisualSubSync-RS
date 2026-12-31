@echo off
setlocal
cd /d "%~dp0"
if not exist cache\vocab.json (
 echo Extract into the previous wav2vec2 test folder.
 exit /b 1
)
set "DMLVER="
call :probe python
for %%V in (12 11 13 14 10) do if not defined DMLVER call :probe py -3.%%V
if not defined DMLVER (
 echo Install standard CPython 3.12 x64 for Windows and run directml.cmd again.
 exit /b 1
)
set "ENV_DIR=cache\dml-cp%DMLVER%"
set "PY=%ENV_DIR%\Scripts\python.exe"
if not exist "%PY%" (
 %LAUNCHER% -m venv "%ENV_DIR%" || exit /b 1
)
"%PY%" -c "import sys; print(sys.version, sys.executable)"
set "PACKAGES=onnxruntime-directml==1.24.4 numpy==2.3.5"
if "%DMLVER%"=="310" set "PACKAGES=onnxruntime-directml==1.22.0 numpy==1.26.4"
"%PY%" -m pip install --only-binary=:all: %PACKAGES% || exit /b 1
"%PY%" directml.py %*
exit /b %errorlevel%

:probe
for /f %%I in ('%* -c "import sys,sysconfig; v=sys.version_info; print(300+v.minor) if sys.implementation.name=='cpython' and v.major==3 and v.minor in (10,11,12,13,14) and sysconfig.get_platform()=='win-amd64' and not sysconfig.get_config_var('Py_GIL_DISABLED') else None" 2^>nul') do set "DMLVER=%%I"
if defined DMLVER set "LAUNCHER=%*"
exit /b 0
