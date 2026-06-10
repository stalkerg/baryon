language-system = 系统
language-english = English
language-russian = Русский
language-japanese = 日本語
language-chinese-simplified = 简体中文
language-chinese-traditional = 繁體中文
language-spanish = Español
language-german = Deutsch
language-change-applied = 语言已更新。

search-placeholder = 搜索发行方或账户
proton-username-placeholder = Proton 用户名或邮箱
proton-password-placeholder = Proton 密码
proton-2fa-placeholder = 2FA 代码
proton-key-password-placeholder = 用于解锁密钥的 Proton 密码
password-placeholder = 密码
new-password-placeholder = 新密码
confirm-new-password-placeholder = 确认新密码
import-password-placeholder = 导入密码
export-password-placeholder = 可选的导出密码
confirm-export-password-placeholder = 确认导出密码
backup-password-placeholder = 备份密码
confirm-backup-password-placeholder = 确认备份密码
issuer-placeholder = 发行方
title-account-placeholder = 标题、账户或标签
secret-key-placeholder = 密钥
authenticator-uri-placeholder = otpauth:// 或 steam:// URI
note-placeholder = 备注

action-add = 添加
action-create-new-code = 创建代码
action-import = 导入
action-export = 导出
action-reset = 重置
action-change = 更改
action-open = 打开
action-secure-now = 立即保护
action-unlock = 解锁
action-cancel = 取消
action-confirm = 确认
action-confirm-reset = 确认重置
action-close = 关闭
action-enable = 启用
action-disable = 禁用
action-show-codes = 显示代码
action-hide-codes = 隐藏代码
biometric-use-fingerprint = 使用指纹
biometric-waiting = 正在等待指纹…

nav-codes = 代码
nav-settings = 设置

status-syncing = 正在同步…
status-connected = 已连接
status-2fa-required = 需要 2FA
status-sync-error = 同步错误
token-next-code-label = 下一个

empty-search-title = 没有匹配的项目
empty-search-message = 请尝试其他发行方或账户名。
empty-vault-title = 还没有代码
empty-vault-message = 创建代码，或导入现有认证器导出文件。

unlock-title = 存储已锁定
unlock-message = 输入用于派生本地存储密钥的密码。
unlock-wrong-password = 密码错误。还剩 {$remaining} 次；达到上限后，本地数据和已保存的 Proton 会话将被清除。
unlock-attempt-one = 次
unlock-attempt-other = 次

settings-title = 设置
settings-security = 安全
settings-backups = 备份
settings-appearance = 外观
settings-manage-data = 管理数据
settings-support = 支持
settings-about = 关于 Baryon
settings-current-value = 当前：{$value}
settings-language = 语言
settings-language-detail = 当前：{$value}
settings-sync-between-devices = 设备间同步
settings-sync-disabled = 已禁用
settings-sync-enabled-for = 已为 {$username} 启用
settings-sync-enabled-unavailable = 已启用，暂时不可用
settings-sync-two-factor-required = 需要两步验证代码
settings-app-lock = 应用锁
settings-app-lock-password = 当前：密码。本地存储会在启动时要求此密码。
settings-app-lock-fallback = 当前：无。存储使用本地备用密钥保存。
settings-app-lock-keyring = 当前：无。存储密钥保存在 Secret Service 中。
settings-app-lock-unavailable = 当前状态不可用。
settings-biometric-unlock = 指纹解锁
settings-biometric-unlock-enabled = 已启用：批准后可用指纹解锁此设备。
settings-biometric-unlock-disabled = 已禁用：启动时仍需要应用锁密码。
settings-biometric-unlock-needs-password = 添加指纹解锁前，请先启用密码应用锁。
settings-biometric-unlock-warning = 仅使用密码解锁更安全。指纹解锁会在 Secret Service 中保存一个额外的本地解锁密钥；安全性取决于你的密钥管理器及其批准提示。
settings-none = 无
settings-password = 密码
settings-change-password = 更改密码
settings-hide-codes = 隐藏代码
settings-hide-codes-detail = 在卡片上隐藏当前和下一个一次性代码。
settings-privacy-protection = 隐私保护
settings-privacy-protection-detail = 窗口非活动或最小化时隐藏敏感内容。
privacy-overlay-title = 敏感内容已隐藏
privacy-overlay-message = 窗口非活动时，Baryon 会隐藏敏感内容。
settings-automatic-backups = 自动备份
settings-backup-folder = 备份文件夹
settings-no-backup-folder = 未选择备份文件夹
settings-backup-retention = 仅保留最近 5 个每日备份。
settings-backup-not-configured = 未配置。{$retention}
settings-backup-enabled = 已启用：{$path}。{$retention}
settings-backup-enabled-with-date = 已启用：{$path}。{$date} {$retention}
settings-last-backup-today = 上次备份：今天。
settings-last-backup-yesterday = 上次备份：昨天。
settings-last-backup-days = 上次备份：{$days} 天前。
settings-theme = 主题
settings-theme-automatic = 自动
settings-theme-dark = 深色
settings-theme-light = 浅色
settings-digit-style = 数字样式
settings-digit-style-plain = 普通
settings-digit-style-boxed = 方框
settings-animate-code-change = 代码变化动画
settings-animate-code-change-detail = 新周期开始时淡入当前代码。
settings-import-detail = 选择认证器应用导出文件。
settings-export-detail = 保存 Proton Authenticator JSON 导出。
settings-reset-local-data = 重置本地数据
settings-reset-local-data-detail = 从此设备删除本地条目、密钥、设置和备份状态。
settings-how-to-use = 使用方法
settings-how-to-use-detail = 打开 Baryon 项目页面和文档。
settings-report-issue = 报告问题
settings-report-issue-detail = 打开 Baryon Radicle 问题跟踪器。
settings-view-logs = 查看日志
settings-view-logs-detail = 打开包含 baryon.log 的本地日志文件夹。
settings-storage-key-local-title = 存储密钥保存在本地
settings-storage-key-local-detail = 本地数据已加密，但使用 Secret Service 保存加密密钥更安全。
about-version = 版本 {$version}
about-note = 用于 Proton Authenticator 同步的非官方原生客户端。

status-not-signed-in = 未登录
status-working = 正在处理
status-auth-error = 验证错误
sync-modal-title = 设备同步
sync-modal-unlock-title = 解锁 Proton 键
sync-device-title = 设备同步
sync-intro-detail-1 = 使用 Proton 的端到端加密身份验证器同步在设备之间同步代码。
sync-intro-detail-2 = Baryon 使用本机 SRP 登录。 Proton 密码仅用于登录/密钥解锁，不会存储。
sync-sign-in-help = 使用您的 Proton 帐户登录以启用本机同步。
sync-session-error-help = 解决 Proton 会话错误后重新登录。
sync-two-factor-required = {$account} 需要 Proton 二因素代码。
sync-two-factor-code = 二元代码
sync-verify-2fa = 验证 2FA
sync-signed-in = 以 {$account} 身份登录。会话凭据存储在 Secret Service 中。
sync-running = 同步正在运行...
sync-disable = 禁用同步
sync-now = 立即同步
sync-key-unlock-help = 输入 Proton 密码以解锁用于同步的帐户密钥。它只会在本次会话期间保存在内存中。
sync-key-password = Proton 密码/邮箱密码
sync-unlock-keys = 解锁钥匙
sync-create-account = 创建账户
sync-sign-in = 登入
username-or-email-label = 用户名或电子邮件
modal-app-lock-title = 应用锁
modal-backups-title = 自动备份
modal-export-title = 导出密码
app-lock-help = 设置用于解锁该设备上的本地加密存储的密码。
app-lock-set-password = 设置密码锁
import-codes-title = 导入代码
import-codes-from = 从 {$source} 导入代码
import-no-export-title = 没有可用的导出
import-protected-file-title = 受保护的文件
import-unsupported = 不支持
import-google-help = 使用相机扫描 Google Authenticator QR 代码，或导入 QR 图像。
import-scanning-camera = 扫描相机...
import-scan-qr-camera = 用相机扫描QR
import-cancel-scan = 取消扫描
import-qr-image = 导入 QR 图像
import-camera-waiting = 等待相机取景框...
import-password-message = 您的 {$source} 导入文件受密码保护。请输入密码以继续。
import-google-instruction-1 = 前往“设置”>“转移帐户”>“导出帐户”。
import-google-instruction-2 = 这将创建一个或多个可在此处导入的 QR 代码。
import-twofas-instruction-1 = 转至设置 > 2FAS 备份 > 导出。
import-twofas-instruction-2 = 这将创建一个可以在此处导入的 2FAS 文件。
import-aegis-instruction-1 = 转至设置 > 导入和导出 > 导出。
import-aegis-instruction-2 = 这将创建一个可以在此处导入的 JSON 或 TXT 文件。
import-bitwarden-instruction-1 = 转至设置 > 导出。
import-bitwarden-instruction-2 = 这将创建一个可以在此处导入的 JSON 或 CSV 文件。
import-ente-instruction-1 = 转至设置 > 数据 > 导出代码。
import-ente-instruction-2 = 选择纯文本。这将创建一个可以在此处导入的 TXT 文件。
import-lastpass-instruction-1 = 转至设置 > 转移帐户 > 将帐户导出到文件。
import-lastpass-instruction-2 = 这将创建一个可以在此处导入的 JSON 文件。
import-proton-authenticator-instruction-1 = 转至设置 > 导出。
import-proton-authenticator-instruction-2 = 这将创建一个可以在此处导入的 JSON 文件。
import-proton-pass-instruction-1 = 转至设置 > 导出。
import-proton-pass-instruction-2 = 选择ZIP。这将创建一个可以在此处导入的 ZIP 文件。
import-authy-instruction-1 = Authy 目前不提供支持的批量导出。
import-authy-instruction-2 = 现在手动导入您的代码。
import-microsoft-instruction-1 = Microsoft Authenticator 目前不提供支持的批量导出。
import-microsoft-instruction-2 = 现在手动导入您的代码。
import-hint-twofas = 预期文件：.2fas。
import-hint-aegis = 预期文件：.json 或.txt。
import-hint-bitwarden = 预期文件：.json 或.csv。
import-hint-ente = 预期文件：.txt。
import-hint-google = 使用相机或选择 PNG/JPEG QR 图像。
import-hint-lastpass = 预期文件：.json。
import-hint-proton-authenticator = 预期文件：.json。
import-hint-proton-pass = 预期文件：.zip。
import-hint-unsupported = 不支持导出格式。
export-password-help = 此密码仅保护此导出文件。它与您的 Proton 密码和应用程​​序解锁密码分开。
export-password-label = 导出密码
confirm-password-label = 确认密码
export-use-password = 使用此密码
export-without-password = 无密码导出
backup-folder-label = 备份文件夹
backup-folder-empty = 未选择备份目录
backup-choose-folder = 选择文件夹
backup-update = 更新备份
backup-enable = 启用自动备份
backup-password-label = 备份密码
backup-confirm-password-label = 确认备份密码
backup-run-now = 立即备份
backup-disable = 禁用备份
add-edit-title = 编辑代码
add-new-title = 新代码
add-tab-enter-key = 输入密钥
add-tab-qr-uri = QR / URI
add-review-imported = 验证器数据已导入。保存前查看详细信息。
add-title-label = 标题
add-secret-label = 秘密
add-issuer-label = 发行人
add-note-label = 笔记
add-advanced = 高级选项 +
add-digits = 数字
add-time-interval = 时间间隔
add-algorithm = 算法
add-type = 类型
add-scan-help = 扫描 QR 代码，选择 QR 图像，或粘贴身份验证器 URI。
add-start-camera = 启动相机
add-choose-qr-image = 选择QR图像
add-authenticator-uri-label = 验证器 URI
add-use-uri = 使用 URI
add-scan-again = 再次扫描
add-save-code = 保存代码
delete-title = 删除“{$name}”
delete-warning = 一旦删除，该代码将无法从本地存储中恢复。
reset-title = 重置本地数据
reset-warning = 这将从该设备中永久删除本地身份验证器条目、存储密钥、设置和备份状态。
reset-danger-warning = 仅当您有外部备份或接受丢失本地数据时才继续。
fallback-title = Secret Service 密钥环不可用
fallback-message = 回退模式仍然加密本地数据，但存储密钥保留在本地。仅当您接受较弱的密钥存储模型时才使用它。
fallback-accept = 我接受后备密钥存储
fatal-title = Baryon 无法继续
fatal-help = 打开日志了解详细信息，然后在修复根本问题后重新启动 Baryon。

notification-proton-session-restore-failed = Proton 会话无法恢复。再次登录以启用同步。

notification-failed-save-setting = 无法保存设置：{$error}

notification-backup-updated = {$message}；已更新加密备份。

notification-backup-updated-pruned = {$message}；已更新加密备份并删除 {$count} 个旧备份。

notification-backup-failed = {$message}；自动备份失败：{$error}

notification-fallback-accepted = 明确接受后备存储密钥

notification-opened-project-page = 打开Baryon项目页面

notification-opened-issue-tracker = 打开 Baryon Radicle 问题跟踪器

notification-opened-proton-signup = 开设 Proton 帐户注册

notification-opened-log-folder = 打开的日志文件夹：{$path}

notification-open-log-folder-failed = 无法打开日志文件夹：{$error}

notification-entry-not-found = 未找到条目

notification-camera-scan-cancelled = 相机扫描已取消。

notification-scanning-camera = 扫描相机中的 QR 代码...

notification-authenticator-data-read = 读取验证器数据。

notification-authenticator-data-review = 读取验证器数据。查看详细信息，然后保存。

notification-could-not-use-authenticator-data = 无法使用验证器数据：{$error}

notification-choose-qr-image = 选择 PNG 或 JPEG QR 图像。

notification-open-qr-image = 打开 QR 图像

notification-file-picker-failed = 无法打开文件选择器：{$error}

notification-qr-dialog-closed = QR 图像对话通道已关闭

notification-qr-image-wrong-extension = {$file}：QR 图像需要.png、.jpg 或.jpeg。

notification-read-file-failed = 无法读取 {$file}: {$error}

notification-read-qr-image-failed = 无法读取 QR 图像：{$error}

notification-paste-uri-first = 首先粘贴验证器 URI。

notification-scan-paste-uri = 扫描 QR 代码或粘贴验证码 URI。

notification-requesting-camera-access = 请求相机访问权限...

notification-camera-channel-closed = 相机扫描通道关闭

notification-storage-not-ready = 存储尚未准备好

notification-unlock-or-initialize-storage-add = 添加项目之前解锁或初始化存储

notification-saved-local-entry = 保存的本地条目

notification-deleted-local-entry = 已删除本地条目

notification-local-data-reset = 本地应用程序数据重置

notification-proton-session-cleared = {$message}； Proton 会话已清除。再次登录以同步。

notification-proton-session-clear-failed = {$message}； Proton 会话清除失败：{$error}

notification-clear-search-before-reorder = 在重新排序条目之前清除搜索

notification-entry-at-edge = 入口已经在那个边缘

notification-entries-reordered = 条目已重新排序

notification-entries-reordered-local-proton = 条目在本地和 Proton 中重新排序。

notification-entries-reordered-local-queued = 条目在本地重新排序。远程订单将排队，直到上传未同步的条目。

notification-entries-reordered-local-proton-queued = 条目在本地重新排序。同步条目在 Proton 中重新排序；剩余的本地订单将排队等待未同步的条目。

notification-reorder-proton-failed = 条目在本地重新排序，但 Proton 订单更新失败：{$message}

notification-enter-app-lock-password = 输入应用锁密码

notification-storage-unlocked = 存储已解锁

notification-max-unlock-attempts-reset = 达到最大解锁尝试次数；本地应用程序数据已重置

notification-unlock-failed = 解锁失败：{$error}。尝试：{$attempts}/{$max}

notification-enter-lock-password = 启用应用锁前请先输入密码

notification-password-confirmation-mismatch = 密码确认不匹配

notification-password-lock-updated = 密码锁已更新。使用密码派生密钥重新加密存储。
notification-biometric-touch-reader = 请触摸指纹读取器…
notification-biometric-enabled = 指纹解锁已启用。仍可使用密码解锁。
notification-biometric-disabled = 指纹解锁已禁用。
notification-biometric-unlocked = 已使用指纹解锁存储。
notification-biometric-failed = 指纹失败：{$error}
notification-biometric-requires-password-lock = 启用指纹解锁前，请先启用应用锁。
notification-biometric-not-enabled = 指纹解锁未启用。

notification-proton-sync-started = Proton 同步开始

notification-proton-sync-already-running = Proton 同步已在运行

notification-sign-in-proton-before-syncing = 同步前登录 Proton

notification-unlock-storage-before-syncing = 同步前解锁本地存储

notification-unlock-storage-before-disabling-sync = 在禁用设备同步之前解锁本地存储

notification-sign-in-proton-before-unlocking-keys = 解锁密钥之前登录 Proton

notification-enter-proton-password-unlock-keys = 输入 Proton 密码以解锁密钥

notification-unlocking-proton-keys = 解锁 Proton 帐户密钥...

notification-proton-keys-unlocked = Proton 帐户密钥已解锁；开始同步...

notification-sync-disabled = 同步已禁用

notification-final-sync-did-not-complete = 最终同步未完成

notification-remote-session-revoke-did-not-complete = 远程会话撤销未完成

notification-disable-sync-failed = 无法禁用同步：{$message}

notification-enter-proton-username = 输入 Proton 用户名或电子邮件

notification-signing-in-proton = 正在登录 Proton...

notification-proton-session-stored = Proton 会话已存储；开始同步...

notification-enter-proton-2fa-full = 输入 Proton 双重身份验证代码。

notification-proton-signin-failed = Proton 登录失败：{$message}

notification-start-proton-signin-first = 首先开始 Proton 登录

notification-verifying-proton-2fa = 正在验证 Proton 2FA...

notification-proton-2fa-accepted = Proton 2FA 接受；开始同步...

notification-proton-2fa-failed = Proton 2FA 失败：{$message}

notification-proton-signin-cancelled = Proton 登录已取消

notification-device-sync-busy = 设备同步当前正忙

notification-code-copied = 代码已复制到剪贴板

notification-sync-key-unlock-required = 输入 Proton 密码以解锁用于同步的帐户密钥。

notification-proton-sync-failed = Proton 同步失败：{$message}

notification-app-lock-disabled = 应用程序锁定已禁用；存储现在使用 Secret Service。

notification-storage-key-secured = 存储密钥已移至 Secret Service。

notification-storage-key-secure-failed = 无法保护存储密钥：{$error}

import-camera-google-only = 相机导入适用于 Google Authenticator QR 代码。

import-camera-point-google = 将相机对准 Google Authenticator QR 代码。

export-enter-password-or-without = 输入导出密码，或选择无密码导出

export-password-confirmation-mismatch = 导出密码确认不匹配

export-dialog-closed = 导出对话通道已关闭

export-success = 将条目导出到 {$file}

export-write-failed = 无法写入导出文件：{$error}

backup-use-folder = 使用文件夹

backup-dialog-closed = 备份目录对话框通道已关闭

backup-choose-folder-first = 首先选择备份目录

backup-enter-password = 启用自动备份前请输入备份密码

backup-password-mismatch = 备份密码确认不匹配

backup-configured = 配置自动加密备份

backup-disabled-notification = 自动加密备份已禁用

backup-written = 加密备份写入 {$file}。修剪了 {$count} 旧备份。

backup-not-configured-notification = 未配置自动加密备份

notification-enter-proton-password = 输入 Proton 密码

notification-enter-proton-2fa = 输入 Proton 2FA 代码

action-clear-search = 清除搜索

action-edit = 编辑

action-move-up = 向上移动

action-move-down = 下移

action-delete = 删除

import-action-label = 进口

import-dialog-closed = 导入对话通道已关闭

import-password-required-feedback = 输入文件密码以继续。

import-choose-file-again = 再次选择导入文件。

import-wrong-password-feedback = 由于密码错误，导入失败。请再试一次。

import-unsupported-source-file = {$source} 不提供支持的导入文件。

import-file-picker-failed = 无法打开文件选择器：{$error}

import-extension-unsupported = {$file}: 不支持从 {$source} 导入。
import-extension-expected = {$file}: {$source} 导入需要 {$extensions}。
import-provider-unsupported = {$file}: 不支持 {$source}。
import-read-file-failed = {$file}: 读取文件失败：{$error}
import-run-detail = 已从 {$files} 个文件导入 {$imported} 条记录。已跳过 {$skipped} 条。
import-run-failed-files = 失败文件数：{$count}。
import-run-details = 详情：{$details}
import-run-examples = 示例：{$examples}
import-notification-success = 已导入 {$codes}
import-notification-skipped = 已跳过 {$items}
import-notification-failed = {$files} 失败
import-empty-selected-file-failed = 无法导入所选文件中的代码
import-empty-files-failed = 无法导入 {$files} 中的代码
import-empty-nothing-skipped = 没有可导入的内容；已跳过 {$items}
import-empty-nothing = 没有可导入的内容
import-code-count =
    { $count ->
       *[other] {$count} 个代码
    }
import-item-count =
    { $count ->
       *[other] {$count} 项
    }
import-file-count =
    { $count ->
       *[other] {$count} 个文件
    }
import-failure-needs-password = {$source} 需要密码。请输入密码并重新选择文件。
import-failure-protected-not-supported = {$file}: 不支持受保护的 {$source} 导出。请导出未受保护的文件后重试。
import-failure-wrong-password = 密码错误。请重试。
import-failure-generic = {$file}: {$error}
import-camera-scan-source = 摄像头扫描
add-uri-wrong-tab = 请在 QR / URI 标签页粘贴认证器链接。
add-google-export-qr-use-import = 这是 Google Authenticator 导出 QR。请使用导入来添加多个代码。
add-uri-expected = 需要 otpauth:// 或 steam:// 认证器 URI。
option-custom = 自定义
option-30-seconds = 30 秒
option-60-seconds = 60 秒
sync-summary-primary = Proton 同步完成：获取远程记录 {$fetched} 条，本地更新 {$upserts} 条，本地删除 {$deletes} 条。
sync-summary-remote = 远程更改：创建 {$creates} 条，更新 {$updates} 条，删除 {$deletes} 条。
sync-summary-reorders = 已重放 {$count} 个远程排序请求。
sync-summary-order-queued = 本地排序仍在等待未同步记录完成同步。
proton-key-unlock-failed-password = Proton 密钥解锁失败。请检查 Proton 邮箱密码 / 第二密码后重试。
proton-password-not-accepted = Proton 未接受该密码。请重试。
proton-reauth-required = Proton 需要在密钥同步前重新认证。如果持续出现，请重新登录。
proton-key-unlock-failed-generic = Proton 密钥解锁失败：{$error}
proton-error-unknown = 未知 Proton 错误
proton-account-fallback = Proton 账户

camera-error-no-qr-in-image = 图像中未找到认证器 QR 码。
camera-status-opening-device = 正在打开摄像头设备…
camera-status-portal-fallback = 摄像头门户未返回画面。正在尝试直接访问摄像头…
camera-status-requesting-access = 正在请求摄像头访问权限…
camera-status-connected = 摄像头已连接。正在查找 QR 码…
camera-status-waiting-frames = 已找到摄像头流。正在等待画面…
camera-status-receiving-frames = 正在接收摄像头画面：{$size}
camera-error-cancelled = 摄像头扫描已取消。
camera-error-no-portal-camera = 桌面门户中没有可用摄像头。
camera-error-timeout = 摄像头扫描超时，未找到 QR 码。
camera-error-stream-ended = 找到 QR 码前摄像头流已结束。
camera-error-no-portal-stream = 摄像头门户未公开摄像头流。
camera-error-no-device = 未找到摄像头设备。在 Flatpak 中，请确保摄像头门户可用。
camera-error-linux-only = 摄像头导入目前仅支持 Linux。
camera-error-task-failed = 摄像头扫描任务失败：{$error}
camera-error-portal-stream-failed = 摄像头门户流失败：{$error}
camera-error-open-portal-failed = 无法打开摄像头门户：{$error}
camera-error-query-portal-failed = 无法查询摄像头门户：{$error}
camera-error-google-qr-not-found = 摄像头扫描未找到 Google Authenticator QR 码。{$details}
camera-error-scan-failed = 摄像头扫描失败。{$details}
