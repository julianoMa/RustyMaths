@echo off
rem Installe ce qu'il faut la premiere fois, puis lance ou reprend l'entrainement.
cd /d "%~dp0"
if exist venv\installe.txt goto lancer

set PY=
for %%v in (3.13 3.12 3.11 3.14) do if not defined PY py -%%v -c "" >nul 2>nul && set PY=py -%%v
if not defined PY (
    echo Python est introuvable. Installez-le avec cette commande, puis relancez ce fichier :
    echo     winget install -e --id Python.Python.3.13
    pause
    exit /b 1
)
echo Installation de PyTorch : quelques Go a telecharger, une seule fois.
%PY% -m venv venv || goto erreur
venv\Scripts\python -m pip install torch==2.14.1 numpy --index-url https://download.pytorch.org/whl/cu126 || goto erreur
echo ok> venv\installe.txt

:lancer
venv\Scripts\python entrainer.py %*
if errorlevel 1 goto erreur
pause
exit /b 0

:erreur
echo Echec : le message d'erreur est juste au-dessus.
pause
exit /b 1
