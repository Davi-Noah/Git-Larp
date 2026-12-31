# Instala de verdade, faz um commit pelo app em segundo plano e desinstala. Roda na
# máquina descartável do GitHub Actions: apaga a configuração do Git Larp da pessoa.
$ErrorActionPreference = "Stop"
function Conferir($ok, $texto) { if (-not $ok) { throw "FALHOU: $texto" }; "ok: $texto" }

$instalador = Get-ChildItem dist\*-Instalador.exe
$argumentos = "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"
Conferir ((Start-Process $instalador $argumentos -Wait -PassThru).ExitCode -eq 0) "instala sem administrador"
$programa = "$env:LOCALAPPDATA\Programs\Git Larp\git-larp.exe"
Conferir (Test-Path $programa) "programa instalado"
Conferir (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Git Larp.lnk") "atalho no menu Iniciar"

$raiz = "$env:TEMP\ensaio com espaço"
New-Item -ItemType Directory -Force $raiz | Out-Null
git init -q --bare -b main "$raiz\remoto.git"
git init -q -b main "$raiz\repo"
git -C "$raiz\repo" remote add origin "$raiz\remoto.git"
$pasta = "$env:USERPROFILE\.config\git-larp"
New-Item -ItemType Directory -Force $pasta | Out-Null
$config = @{
    repo = "$raiz\repo"; email = "fulano@exemplo.com"; min = 30; max = 30; folga = 0
    inicio = "00:00"; fim = "23:59"; fuso = "Etc/GMT+12"; persona = "dev-ia"; seed = "ensaio"
    criadoEm = (Get-Date).ToUniversalTime().AddHours(-20).ToString("yyyy-MM-ddTHH:mm:ssZ")
} | ConvertTo-Json
[IO.File]::WriteAllText("$pasta\config.json", $config)

$fundo = Start-Process $programa "--fundo" -PassThru
Start-Sleep 20
Get-Content "$pasta\larp.log" -Encoding UTF8 -ErrorAction SilentlyContinue
Conferir (-not $fundo.HasExited) "segundo plano continua aberto"
Conferir ([int](git -C "$raiz\remoto.git" rev-list --count main) -gt 0) "commits enviados"
Conferir (-not (Select-String "$pasta\larp.log" -Pattern "bandeja" -Quiet)) "ícone na bandeja"
"memória: {0:N1} MB" -f ((Get-Process -Id $fundo.Id).PrivateMemorySize64 / 1MB)

$janela = Start-Process $programa -PassThru
Start-Sleep 8
Conferir (-not $janela.HasExited) "a janela abre"
"memória da janela: {0:N1} MB" -f ((Get-Process -Id $janela.Id).PrivateMemorySize64 / 1MB)
Stop-Process $janela

# Atualizar por cima, com o app aberto.
Conferir ((Start-Process $instalador $argumentos -Wait -PassThru).ExitCode -eq 0) "atualiza com o app aberto"

$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
Set-ItemProperty $run "Git Larp" "x"
Start-Process $programa "--fundo"
Start-Sleep 2
$desinstalador = "$env:LOCALAPPDATA\Programs\Git Larp\unins000.exe"
Start-Process $desinstalador $argumentos -Wait
Start-Sleep 5
Conferir (-not (Test-Path $programa)) "desinstala"
Conferir (-not (Get-Process git-larp -ErrorAction SilentlyContinue)) "encerra o segundo plano"
Conferir (-not (Get-ItemProperty $run "Git Larp" -ErrorAction SilentlyContinue)) "limpa o início automático"
Remove-Item -Recurse -Force $pasta
