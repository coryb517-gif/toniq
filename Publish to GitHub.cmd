@echo off
rem Publishes TONIQ to a new public GitHub repo.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\publish.ps1"
