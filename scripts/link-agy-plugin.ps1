[CmdletBinding()]
param(
  [switch]$SkipBuild,
  [switch]$CheckOnly,
  [switch]$Force
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$parentDir = Split-Path -Parent $repoRoot
$pluginDirName = Split-Path -Leaf $repoRoot

function Normalize-PathKey([string]$p) {
  if ([string]::IsNullOrWhiteSpace($p)) { return '' }
  return $p.Trim().Replace('\', '/').TrimEnd('/').ToLowerInvariant()
}

Write-Host "[feishu-docs-sync] 仓库目录：$repoRoot"

# 1. 增量构建 AGY 单文件前端（dist/agy-app.html）与纯 Rust 无头 MCP 二进制（无改动自动跳过）
if (-not $SkipBuild -and -not $CheckOnly) {
  $incScript = Join-Path $PSScriptRoot 'build-release.ps1'
  Write-Host "[feishu-docs-sync] 正在增量构建 AGY 插件产物（agy, mcp）..."
  $LASTEXITCODE = 0
  & $incScript -Target @('agy', 'mcp') -Force:$Force
  if ($null -ne $LASTEXITCODE -and $LASTEXITCODE -ne 0) {
    throw "增量构建 scripts/build-release.ps1 失败（exit=$LASTEXITCODE）"
  }
}

# 2. 校验产物存在与体积上限
$agyHtmlPath = Join-Path $repoRoot 'dist\agy-app.html'
$mcpExePath = Join-Path $repoRoot 'target\release\feishu-docs-sync-mcp.exe'

if (-not (Test-Path -LiteralPath $agyHtmlPath)) {
  throw "缺少单文件界面：$agyHtmlPath（请去掉 -SkipBuild 重新执行）"
}
$htmlSize = (Get-Item -LiteralPath $agyHtmlPath).Length
if ($htmlSize -le 0 -or $htmlSize -ge 10485760) {
  throw "dist/agy-app.html 体积异常（$htmlSize bytes，必须 > 0 且 < 10 MiB）"
}
if (-not (Test-Path -LiteralPath $mcpExePath)) {
  throw "缺少纯 Rust 无头 MCP 二进制：$mcpExePath（请去掉 -SkipBuild 重新执行）"
}
$exeSize = (Get-Item -LiteralPath $mcpExePath).Length
Write-Host ("[feishu-docs-sync] 产物就绪：dist/agy-app.html ({0:N0} bytes), feishu-docs-sync-mcp.exe ({1:N0} bytes)" -f $htmlSize, $exeSize)

# 3. 幂等更新 ~/.gemini/config/plugins.json（绝不触碰 config.json，完整保留其他插件）
$geminiConfigDir = Join-Path $env:USERPROFILE '.gemini\config'
$pluginsJsonPath = Join-Path $geminiConfigDir 'plugins.json'
if (-not (Test-Path -LiteralPath $pluginsJsonPath)) {
  if ($CheckOnly) {
    throw "未找到本机 plugins.json：$pluginsJsonPath"
  }
  New-Item -ItemType Directory -Force -Path $geminiConfigDir | Out-Null
  $rootObj = [pscustomobject]@{ entries = @() }
} else {
  $rawJson = Get-Content -LiteralPath $pluginsJsonPath -Raw -Encoding UTF8
  $rootObj = $rawJson | ConvertFrom-Json
  if (-not $rootObj.entries) {
    $rootObj | Add-Member -NotePropertyName entries -NotePropertyValue @() -Force
  }
}

$parentKey = Normalize-PathKey $parentDir
$parentSlash = $parentDir.Replace('\', '/')
$entriesList = @($rootObj.entries)
$matchedEntry = $null
foreach ($entry in $entriesList) {
  if ((Normalize-PathKey $entry.path) -eq $parentKey) {
    $matchedEntry = $entry
    break
  }
}

$changed = $false
if ($null -eq $matchedEntry) {
  if (-not $CheckOnly) {
    $newEntry = [pscustomobject]@{
      path         = $parentSlash
      include_only = @($pluginDirName)
    }
    $entriesList = @($entriesList + $newEntry)
    $rootObj.entries = $entriesList
    $changed = $true
  }
} else {
  $curList = @($matchedEntry.include_only | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
  $alreadyPresent = $false
  foreach ($item in $curList) {
    if ($item.Trim().ToLowerInvariant() -eq $pluginDirName.ToLowerInvariant()) {
      $alreadyPresent = $true
      break
    }
  }
  if (-not $alreadyPresent) {
    if ($CheckOnly) {
      Write-Warning "[feishu-docs-sync] $pluginsJsonPath 尚未包含 $pluginDirName"
    } else {
      $matchedEntry.include_only = @($curList + $pluginDirName)
      $changed = $true
    }
  }
}

if ($changed) {
  $outJson = ConvertTo-Json -InputObject $rootObj -Depth 6
  [System.IO.File]::WriteAllText($pluginsJsonPath, $outJson + "`r`n", [System.Text.UTF8Encoding]::new($false))
  Write-Host "[feishu-docs-sync] 已将 `"$pluginDirName`" 幂等写入 $pluginsJsonPath（其余插件与配置完全保留）。"
} elseif (-not $CheckOnly) {
  Write-Host "[feishu-docs-sync] `"$pluginDirName`" 已存在于 $pluginsJsonPath，无需重复写入。"
}

# 4. 若当前处于 Antigravity 会话，只读调用 GetAllPlugins 核验发现结果（严格字段投影）
if ($env:ANTIGRAVITY_LS_ADDRESS) {
  $headers = @{}
  if ($env:ANTIGRAVITY_CSRF_TOKEN) {
    $headers['x-codeium-csrf-token'] = $env:ANTIGRAVITY_CSRF_TOKEN
  }
  $wsUri = 'file:///' + $repoRoot.Replace('\', '/')
  $body = @{ workspaceUris = @($wsUri) } | ConvertTo-Json -Compress
  try {
    $resp = Invoke-RestMethod -Method Post `
      -Uri "http://$($env:ANTIGRAVITY_LS_ADDRESS)/exa.language_server_pb.LanguageServerService/GetAllPlugins" `
      -ContentType 'application/json' `
      -Headers $headers `
      -Body $body `
      -TimeoutSec 8
    $found = @($resp.plugins | Where-Object { $_ -and $_.name -eq 'feishu-docs-sync' } | ForEach-Object {
      [pscustomobject]@{
        name     = $_.name
        dir      = if ($_.path) { ($_.path.TrimEnd('/', '\') -split '[/\\]')[-1] } else { '' }
        disabled = [bool]$_.disabled
        skills   = @($_.skills | Where-Object { $_ } | ForEach-Object { $_.name })
        hooks    = [bool]($_.hooksJson -and $_.hooksJson.Length -gt 0)
        mcp      = @($_.mcpServers | Where-Object { $_ } | ForEach-Object { $_.serverName })
      }
    })
    if ($found.Count -gt 0) {
      Write-Host "[feishu-docs-sync] Antigravity GetAllPlugins 实时发现成功："
      ConvertTo-Json -InputObject $found -Depth 4
    } else {
      Write-Warning "[feishu-docs-sync] GetAllPlugins 暂未返回 feishu-docs-sync（可能需要刷新或重启 Antigravity 插件目录缓存）。"
    }
  } catch {
    Write-Warning "[feishu-docs-sync] 查询 GetAllPlugins 失败：$($_.Exception.Message)"
  }
} else {
  Write-Host "[feishu-docs-sync] 未检测到 ANTIGRAVITY_LS_ADDRESS，跳过在线 GetAllPlugins 探测。"
}
