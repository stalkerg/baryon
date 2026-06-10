language-system = システム
language-english = English
language-russian = Русский
language-japanese = 日本語
language-chinese-simplified = 简体中文
language-chinese-traditional = 繁體中文
language-spanish = Español
language-german = Deutsch
language-change-applied = 言語を更新しました。

search-placeholder = 発行元またはアカウントを検索
proton-username-placeholder = Proton のユーザー名またはメール
proton-password-placeholder = Proton パスワード
proton-2fa-placeholder = 2FA コード
proton-key-password-placeholder = キー解除用の Proton パスワード
password-placeholder = パスワード
new-password-placeholder = 新しいパスワード
confirm-new-password-placeholder = 新しいパスワードを確認
import-password-placeholder = インポート用パスワード
export-password-placeholder = 任意のエクスポート用パスワード
confirm-export-password-placeholder = エクスポート用パスワードを確認
backup-password-placeholder = バックアップ用パスワード
confirm-backup-password-placeholder = バックアップ用パスワードを確認
issuer-placeholder = 発行元
title-account-placeholder = タイトル、アカウント、またはラベル
secret-key-placeholder = シークレットキー
authenticator-uri-placeholder = otpauth:// または steam:// URI
note-placeholder = メモ

action-add = 追加
action-create-new-code = コードを作成
action-import = インポート
action-export = エクスポート
action-reset = リセット
action-change = 変更
action-open = 開く
action-secure-now = 保護する
action-unlock = 解除
action-cancel = キャンセル
action-confirm = 確認
action-confirm-reset = リセットを確認
action-close = 閉じる
action-enable = 有効化
action-disable = 無効化
action-show-codes = コードを表示
action-hide-codes = コードを隠す
biometric-use-fingerprint = 指紋を使用
biometric-waiting = 指紋を待機中…

nav-codes = コード
nav-settings = 設定

status-syncing = 同期中…
status-connected = 接続済み
status-2fa-required = 2FA が必要
status-sync-error = 同期エラー
token-next-code-label = 次

empty-search-title = 検索に一致する項目がありません
empty-search-message = 別の発行元またはアカウント名を試してください。
empty-vault-title = まだコードがありません
empty-vault-message = コードを作成するか、既存の認証アプリのエクスポートをインポートしてください。

unlock-title = ストレージはロックされています
unlock-message = ローカルストレージキーの生成に使うパスワードを入力してください。
unlock-wrong-password = パスワードが違います。残り {$remaining} 回です。上限に達すると、ローカルデータと保存済み Proton セッションが消去されます。
unlock-attempt-one = 回
unlock-attempt-other = 回

settings-title = 設定
settings-security = セキュリティ
settings-backups = バックアップ
settings-appearance = 表示
settings-manage-data = データ管理
settings-support = サポート
settings-about = Baryon について
settings-current-value = 現在: {$value}
settings-language = 言語
settings-language-detail = 現在: {$value}
settings-sync-between-devices = デバイス間同期
settings-sync-disabled = 無効
settings-sync-enabled-for = {$username} で有効
settings-sync-enabled-unavailable = 有効、一時的に利用できません
settings-sync-two-factor-required = 2FA コードが必要です
settings-app-lock = アプリロック
settings-app-lock-password = 現在: パスワード。起動時にローカルストレージのパスワードが必要です。
settings-app-lock-fallback = 現在: なし。ローカルのフォールバックキー保存を使用しています。
settings-app-lock-keyring = 現在: なし。ストレージキーは Secret Service に保存されています。
settings-app-lock-unavailable = 現在の状態を取得できません。
settings-biometric-unlock = 指紋ロック解除
settings-biometric-unlock-enabled = 有効: 承認後、このデバイスを指紋でロック解除できます。
settings-biometric-unlock-disabled = 無効: 起動時には引き続きアプリロックのパスワードが必要です。
settings-biometric-unlock-needs-password = 指紋ロック解除を追加する前に、パスワードのアプリロックを有効にしてください。
settings-biometric-unlock-warning = パスワードのみのロック解除の方が安全です。指紋ロック解除は追加のローカル解除シークレットを Secret Service に保存します。安全性はシークレットマネージャーと承認プロンプトに依存します。
settings-none = なし
settings-password = パスワード
settings-change-password = パスワードを変更
settings-hide-codes = コードを隠す
settings-hide-codes-detail = カード上の現在と次のワンタイムコードをマスクします。
settings-privacy-protection = プライバシー保護
settings-privacy-protection-detail = ウィンドウが非アクティブまたは最小化されている間、機密内容を隠します。
privacy-overlay-title = 機密内容を非表示にしています
privacy-overlay-message = ウィンドウが非アクティブな間、Baryon は機密内容を隠します。
settings-automatic-backups = 自動バックアップ
settings-backup-folder = バックアップフォルダー
settings-no-backup-folder = バックアップフォルダーが選択されていません
settings-backup-retention = 直近 5 日分のバックアップのみ保持します。
settings-backup-not-configured = 未設定。{$retention}
settings-backup-enabled = 有効: {$path}。{$retention}
settings-backup-enabled-with-date = 有効: {$path}。{$date} {$retention}
settings-last-backup-today = 最終バックアップ: 今日。
settings-last-backup-yesterday = 最終バックアップ: 昨日。
settings-last-backup-days = 最終バックアップ: {$days} 日前。
settings-theme = テーマ
settings-theme-automatic = 自動
settings-theme-dark = ダーク
settings-theme-light = ライト
settings-digit-style = 数字の表示
settings-digit-style-plain = 通常
settings-digit-style-boxed = ボックス
settings-animate-code-change = コード変更のアニメーション
settings-animate-code-change-detail = 新しい期間が始まるときに現在のコードをフェードします。
settings-import-detail = 認証アプリのエクスポートを選択します。
settings-export-detail = Proton Authenticator の JSON エクスポートを保存します。
settings-reset-local-data = ローカルデータをリセット
settings-reset-local-data-detail = このデバイスのローカル項目、キー、設定、バックアップ状態を削除します。
settings-how-to-use = 使い方
settings-how-to-use-detail = Baryon のプロジェクトページとドキュメントを開きます。
settings-report-issue = 問題を報告
settings-report-issue-detail = Baryon の Radicle 課題トラッカーを開きます。
settings-view-logs = ログを表示
settings-view-logs-detail = baryon.log を含むネイティブログフォルダーを開きます。
settings-storage-key-local-title = ストレージキーはローカルに保存されています
settings-storage-key-local-detail = ローカルデータは暗号化されていますが、暗号化キーの保存には Secret Service の方が安全です。
about-version = バージョン {$version}
about-note = Proton Authenticator 同期用の非公式ネイティブクライアントです。

status-not-signed-in = サインインしていません
status-working = 処理中
status-auth-error = 認証エラー
sync-modal-title = デバイス同期
sync-modal-unlock-title = Proton キーのロックを解除する
sync-device-title = デバイスの同期
sync-intro-detail-1 = Proton のエンドツーエンドの暗号化された認証同期を使用して、デバイス間でコードを同期します。
sync-intro-detail-2 = Baryon はネイティブ SRP ログインを使用します。 Proton パスワードはログイン/キーのロック解除にのみ使用され、保存されません。
sync-sign-in-help = Proton アカウントでサインインして、ネイティブ同期を有効にします。
sync-session-error-help = Proton セッション エラーを解決した後、再度サインインします。
sync-two-factor-required = {$account} には Proton 2 要素コードが必要です。
sync-two-factor-code = 2要素コード
sync-verify-2fa = 2FA を確認してください
sync-signed-in = {$account} としてサインインしています。セッション資格情報は Secret Service に保存されます。
sync-running = 同期が実行中です…
sync-disable = 同期を無効にする
sync-now = 今すぐ同期する
sync-key-unlock-help = 同期用のアカウントキーを解除するには Proton パスワードを入力してください。このセッション中だけメモリに保持されます。
sync-key-password = Proton パスワード / メールボックスのパスワード
sync-unlock-keys = キーのロックを解除する
sync-create-account = アカウントを作成する
sync-sign-in = サインイン
username-or-email-label = ユーザー名またはメールアドレス
modal-app-lock-title = アプリロック
modal-backups-title = 自動バックアップ
modal-export-title = エクスポートパスワード
app-lock-help = このデバイス上のローカル暗号化ストレージのロックを解除するパスワードを設定します。
app-lock-set-password = パスワードロックを設定する
import-codes-title = コードをインポート
import-codes-from = {$source} からコードをインポートする
import-no-export-title = エクスポートは利用できません
import-protected-file-title = 保護されたファイル
import-unsupported = サポートされていません
import-google-help = カメラで Google Authenticator QR コードをスキャンするか、QR 画像をインポートします。
import-scanning-camera = カメラをスキャン中…
import-scan-qr-camera = QR をカメラでスキャンします
import-cancel-scan = スキャンのキャンセル
import-qr-image = QR イメージをインポート
import-camera-waiting = カメラフレームを待っています…
import-password-message = {$source} のインポートファイルはパスワードで保護されています。続行するにはパスワードを入力してください。
import-google-instruction-1 = [設定] > [アカウントの転送] > [アカウントのエクスポート] に移動します。
import-google-instruction-2 = これにより、ここにインポートできる 1 つ以上の QR コードが作成されます。
import-twofas-instruction-1 = [設定] > [2FAS] [バックアップ] > [エクスポート] に移動します。
import-twofas-instruction-2 = これにより、ここにインポートできる 2FAS ファイルが作成されます。
import-aegis-instruction-1 = [設定] > [インポートとエクスポート] > [エクスポート] に移動します。
import-aegis-instruction-2 = これにより、ここにインポートできる JSON または TXT ファイルが作成されます。
import-bitwarden-instruction-1 = [設定] > [エクスポート] に移動します。
import-bitwarden-instruction-2 = これにより、ここにインポートできる JSON または CSV ファイルが作成されます。
import-ente-instruction-1 = [設定] > [データ] > [コードのエクスポート] に移動します。
import-ente-instruction-2 = 「プレーンテキスト」を選択します。これにより、ここにインポートできる TXT ファイルが作成されます。
import-lastpass-instruction-1 = [設定] > [アカウントの転送] > [アカウントをファイルにエクスポート] に移動します。
import-lastpass-instruction-2 = これにより、ここにインポートできる JSON ファイルが作成されます。
import-proton-authenticator-instruction-1 = [設定] > [エクスポート] に移動します。
import-proton-authenticator-instruction-2 = これにより、ここにインポートできる JSON ファイルが作成されます。
import-proton-pass-instruction-1 = [設定] > [エクスポート] に移動します。
import-proton-pass-instruction-2 = ZIP を選択します。これにより、ここにインポートできる ZIP ファイルが作成されます。
import-authy-instruction-1 = Authy は現在、サポートされている一括エクスポートを提供していません。
import-authy-instruction-2 = 現時点ではコードを手動でインポートしてください。
import-microsoft-instruction-1 = Microsoft Authenticator は現在、サポートされている一括エクスポートを提供していません。
import-microsoft-instruction-2 = 現時点ではコードを手動でインポートしてください。
import-hint-twofas = 予期されるファイル:.2fas。
import-hint-aegis = 予期されるファイル:.json または.txt。
import-hint-bitwarden = 予期されるファイル:.json または.csv。
import-hint-ente = 予期されるファイル:.txt。
import-hint-google = カメラを使用するか、PNG/JPEG QR 画像を選択します。
import-hint-lastpass = 予期されるファイル:.json。
import-hint-proton-authenticator = 予期されるファイル:.json。
import-hint-proton-pass = 予期されるファイル:.zip。
import-hint-unsupported = サポートされているエクスポート形式はありません。
export-password-help = このパスワードは、このエクスポート ファイルのみを保護します。これは、Proton パスワードやアプリのロック解除パスワードとは別のものです。
export-password-label = エクスポートパスワード
confirm-password-label = パスワードを認証する
export-use-password = このパスワードを使用してください
export-without-password = パスワードなしでエクスポート
backup-folder-label = バックアップフォルダ
backup-folder-empty = バックアップ ディレクトリが選択されていません
backup-choose-folder = フォルダーを選択してください
backup-update = バックアップを更新する
backup-enable = 自動バックアップを有効にする
backup-password-label = バックアップパスワード
backup-confirm-password-label = バックアップパスワードの確認
backup-run-now = 今すぐバックアップしてください
backup-disable = バックアップを無効にする
add-edit-title = コードを編集
add-new-title = 新しいコード
add-tab-enter-key = キーを入力
add-tab-qr-uri = QR / URI
add-review-imported = 認証データがインポートされました。保存する前に詳細を確認してください。
add-title-label = タイトル
add-secret-label = 秘密
add-issuer-label = 発行者
add-note-label = 注記
add-advanced = 高度なオプション +
add-digits = 数字
add-time-interval = 時間間隔
add-algorithm = アルゴリズム
add-type = タイプ
add-scan-help = QR コードをスキャンするか、QR 画像を選択するか、認証コード URI を貼り付けます。
add-start-camera = カメラを起動する
add-choose-qr-image = QR 画像を選択してください
add-authenticator-uri-label = 認証者 URI
add-use-uri = URI を使用してください
add-scan-again = 再度スキャンしてください
add-save-code = コードを保存する
delete-title = 「{$name}」を削除します
delete-warning = このコードを削除すると、ローカル ストレージから復元できなくなります。
reset-title = ローカルデータをリセット
reset-warning = これにより、ローカル認証エントリ、ストレージ キー、設定、およびバックアップ状態がこのデバイスから永久に削除されます。
reset-danger-warning = 外部バックアップがある場合、またはローカル データの損失を受け入れる場合にのみ続行してください。
fallback-title = Secret Service キーリングは使用できません
fallback-message = フォールバック モードでもローカル データは暗号化されますが、ストレージ キーはローカルに保持されます。弱いキー ストレージ モデルを受け入れる場合にのみ使用してください。
fallback-accept = フォールバックキーの保管を受け入れます
fatal-title = Baryon を続行できません
fatal-help = ログを開いて詳細を確認し、根本的な問題を修正した後、Baryon を再起動します。

notification-proton-session-restore-failed = Proton セッションを復元できませんでした。再度サインインして同期を有効にします。

notification-failed-save-setting = 設定を保存できませんでした: {$error}

notification-backup-updated = {$message};暗号化されたバックアップが更新されました。

notification-backup-updated-pruned = {$message};暗号化されたバックアップが更新され、{$count} 個の古いバックアップが削除されました。

notification-backup-failed = {$message};自動バックアップが失敗しました: {$error}

notification-fallback-accepted = フォールバック ストレージ キーが明示的に受け入れられました

notification-opened-project-page = Baryonプロジェクトページをオープンしました

notification-opened-issue-tracker = Baryon Radicle 問題トラッカーをオープンしました

notification-opened-proton-signup = Proton アカウントのサインアップを開始しました

notification-opened-log-folder = 開いたログ フォルダー: {$path}

notification-open-log-folder-failed = ログ フォルダーを開けませんでした: {$error}

notification-entry-not-found = エントリが見つかりませんでした

notification-camera-scan-cancelled = カメラスキャンがキャンセルされました。

notification-scanning-camera = カメラで QR コードをスキャンしています…

notification-authenticator-data-read = 認証データが読み取られました。

notification-authenticator-data-review = 認証データが読み取られました。詳細を確認して保存します。

notification-could-not-use-authenticator-data = 認証データを使用できませんでした: {$error}

notification-choose-qr-image = PNG または JPEG QR 画像を選択します。

notification-open-qr-image = QR画像を開く

notification-file-picker-failed = ファイル ピッカーを開けませんでした: {$error}

notification-qr-dialog-closed = QR イメージ ダイアログ チャネルが閉じられました

notification-qr-image-wrong-extension = {$file}: QR イメージには.png、.jpg、または.jpeg が必要です。

notification-read-file-failed = {$file} の読み取りに失敗しました: {$error}

notification-read-qr-image-failed = QR 画像を読み取れませんでした: {$error}

notification-paste-uri-first = 最初に認証子 URI を貼り付けます。

notification-scan-paste-uri = QR コードをスキャンするか、認証コード URI を貼り付けます。

notification-requesting-camera-access = カメラへのアクセスをリクエストしています…

notification-camera-channel-closed = カメラスキャンチャンネルが閉じられています

notification-storage-not-ready = ストレージの準備ができていません

notification-unlock-or-initialize-storage-add = アイテムを追加する前にストレージのロックを解除または初期化してください

notification-saved-local-entry = 保存されたローカルエントリ

notification-deleted-local-entry = 削除されたローカルエントリ

notification-local-data-reset = ローカルアプリデータのリセット

notification-proton-session-cleared = {$message}; Proton セッションがクリアされました。同期するには再度サインインしてください。

notification-proton-session-clear-failed = {$message}; Proton セッションのクリアに失敗しました: {$error}

notification-clear-search-before-reorder = エントリを並べ替える前に検索をクリアします

notification-entry-at-edge = エントリーはすでにそのエッジにあります

notification-entries-reordered = エントリの並べ替え

notification-entries-reordered-local-proton = ローカルおよび Proton 内のエントリが並べ替えられました。

notification-entries-reordered-local-queued = エントリはローカルで並べ替えられました。リモート注文は、同期されていないエントリがアップロードされるまでキューに入れられます。

notification-entries-reordered-local-proton-queued = エントリはローカルで並べ替えられました。同期されたエントリは Proton で並べ替えられました。残りのローカル注文は、非同期エントリのキューに入れられます。

notification-reorder-proton-failed = エントリはローカルで並べ替えられましたが、Proton 順序の更新に失敗しました: {$message}

notification-enter-app-lock-password = アプリロックのパスワードを入力してください

notification-storage-unlocked = ストレージのロックが解除されました

notification-max-unlock-attempts-reset = 最大ロック解除試行回数に達しました。ローカルアプリデータがリセットされました

notification-unlock-failed = ロック解除に失敗しました: {$error}。試行回数: {$attempts}/{$max}

notification-enter-lock-password = アプリロックを有効にする前にパスワードを入力してください

notification-password-confirmation-mismatch = パスワード確認が一致しません

notification-password-lock-updated = パスワードロックが更新されました。ストレージはパスワード派生キーを使用して再暗号化されました。
notification-biometric-touch-reader = 指紋リーダーに触れてください…
notification-biometric-enabled = 指紋ロック解除を有効にしました。パスワード解除も引き続き使用できます。
notification-biometric-disabled = 指紋ロック解除を無効にしました。
notification-biometric-unlocked = 指紋でストレージをロック解除しました。
notification-biometric-failed = 指紋に失敗しました: {$error}
notification-biometric-requires-password-lock = 指紋ロック解除を有効にする前に、アプリロックを有効にしてください。
notification-biometric-not-enabled = 指紋ロック解除は有効ではありません。

notification-proton-sync-started = Proton 同期が開始されました

notification-proton-sync-already-running = Proton 同期はすでに実行中です

notification-sign-in-proton-before-syncing = 同期する前に Proton にサインインしてください

notification-unlock-storage-before-syncing = 同期する前にローカルストレージのロックを解除する

notification-unlock-storage-before-disabling-sync = デバイスの同期を無効にする前にローカル ストレージのロックを解除してください

notification-sign-in-proton-before-unlocking-keys = キーのロックを解除する前に Proton にサインインしてください

notification-enter-proton-password-unlock-keys = キーを解除するには Proton パスワードを入力してください

notification-unlocking-proton-keys = Proton アカウント キーのロックを解除しています…

notification-proton-keys-unlocked = Proton アカウント キーのロックが解除されました。同期を開始しています…

notification-sync-disabled = 同期は無効です

notification-final-sync-did-not-complete = 最終同期が完了しませんでした

notification-remote-session-revoke-did-not-complete = リモートセッションの取り消しが完了しませんでした

notification-disable-sync-failed = 同期を無効にできませんでした: {$message}

notification-enter-proton-username = Proton のユーザー名またはメールアドレスを入力してください

notification-signing-in-proton = Proton にサインインしています…

notification-proton-session-stored = Proton セッションが保存されました。同期を開始しています…

notification-enter-proton-2fa-full = Proton の2要素認証コードを入力してください。

notification-proton-signin-failed = Proton サインインに失敗しました: {$message}

notification-start-proton-signin-first = 最初に Proton サインインを開始してください

notification-verifying-proton-2fa = Proton 2FA を確認しています…

notification-proton-2fa-accepted = Proton 2FA は受け入れられました。同期を開始しています…

notification-proton-2fa-failed = Proton 2FA が失敗しました: {$message}

notification-proton-signin-cancelled = Proton サインインがキャンセルされました

notification-device-sync-busy = デバイスの同期は現在ビジーです

notification-code-copied = コードをクリップボードにコピーしました

notification-sync-key-unlock-required = 同期用のアカウントキーを解除するには Proton パスワードを入力してください。

notification-proton-sync-failed = Proton 同期が失敗しました: {$message}

notification-app-lock-disabled = アプリロックが無効になっています。ストレージは Secret Service を使用するようになりました。

notification-storage-key-secured = ストレージ キーは Secret Service に移動されました。

notification-storage-key-secure-failed = ストレージ キーを保護できませんでした: {$error}

import-camera-google-only = カメラのインポートは Google Authenticator QR コードで利用できます。

import-camera-point-google = カメラを Google Authenticator QR コードに向けます。

export-enter-password-or-without = エクスポートパスワードを入力するか、パスワードなしのエクスポートを選択してください

export-password-confirmation-mismatch = エクスポートパスワードの確認が一致しません

export-dialog-closed = エクスポートダイアログチャネルが閉じられました

export-success = {$file} にエクスポートされたエントリ

export-write-failed = エクスポート ファイルの書き込みに失敗しました: {$error}

backup-use-folder = フォルダーを使用する

backup-dialog-closed = バックアップ ディレクトリ ダイアログ チャネルが閉じられました

backup-choose-folder-first = 最初にバックアップ ディレクトリを選択します

backup-enter-password = 自動バックアップを有効にする前にバックアップパスワードを入力してください

backup-password-mismatch = バックアップパスワードの確認が一致しません

backup-configured = 自動暗号化バックアップが構成されています

backup-disabled-notification = 自動暗号化バックアップが無効になっています

backup-written = 暗号化されたバックアップが {$file} に書き込まれます。 {$count} 個の古いバックアップを削除しました。

backup-not-configured-notification = 自動暗号化バックアップが設定されていません

notification-enter-proton-password = Proton パスワードを入力してください

notification-enter-proton-2fa = Proton の 2FA コードを入力してください

action-clear-search = 検索をクリア

action-edit = 編集

action-move-up = 上に移動

action-move-down = 下に移動

action-delete = 消去

import-action-label = 輸入

import-dialog-closed = インポートダイアログチャネルが閉じられました

import-password-required-feedback = 続行するにはファイルのパスワードを入力してください。

import-choose-file-again = インポート ファイルを再度選択します。

import-wrong-password-feedback = パスワードが間違っているためインポートに失敗しました。もう一度試してください。

import-unsupported-source-file = {$source} は、サポートされているインポート ファイルを提供しません。

import-file-picker-failed = ファイル ピッカーを開けませんでした: {$error}

import-extension-unsupported = {$file}: {$source} のインポートはサポートされていません。
import-extension-expected = {$file}: {$source} のインポートには {$extensions} が必要です。
import-provider-unsupported = {$file}: {$source} はサポートされていません。
import-read-file-failed = {$file}: ファイルを読み込めませんでした: {$error}
import-run-detail = {$files} 個のファイルから {$imported} 件をインポートしました。{$skipped} 件をスキップしました。
import-run-failed-files = 失敗したファイル: {$count}。
import-run-details = 詳細: {$details}
import-run-examples = 例: {$examples}
import-notification-success = {$codes}をインポートしました
import-notification-skipped = {$items}をスキップしました
import-notification-failed = {$files}が失敗しました
import-empty-selected-file-failed = 選択したファイルのコードをインポートできませんでした
import-empty-files-failed = {$files}のコードをインポートできませんでした
import-empty-nothing-skipped = インポートするものはありません。{$items}をスキップしました
import-empty-nothing = インポートするものはありません
import-code-count =
    { $count ->
       *[other] {$count} 件のコード
    }
import-item-count =
    { $count ->
       *[other] {$count} 件
    }
import-file-count =
    { $count ->
       *[other] {$count} 個のファイル
    }
import-failure-needs-password = {$source} にはパスワードが必要です。入力してからファイルをもう一度選択してください。
import-failure-protected-not-supported = {$file}: 保護された {$source} エクスポートはサポートされていません。保護なしでエクスポートしてからやり直してください。
import-failure-wrong-password = パスワードが違います。もう一度お試しください。
import-failure-generic = {$file}: {$error}
import-camera-scan-source = カメラスキャン
add-uri-wrong-tab = 認証アプリのリンクは QR / URI タブに貼り付けてください。
add-google-export-qr-use-import = これは Google Authenticator のエクスポート QR です。複数のコードを追加するにはインポートを使ってください。
add-uri-expected = otpauth:// または steam:// の認証 URI が必要です。
option-custom = カスタム
option-30-seconds = 30 秒
option-60-seconds = 60 秒
sync-summary-primary = Proton 同期が完了しました: リモート {$fetched} 件取得、ローカル更新 {$upserts} 件、ローカル削除 {$deletes} 件。
sync-summary-remote = リモート変更: 作成 {$creates} 件、更新 {$updates} 件、削除 {$deletes} 件。
sync-summary-reorders = リモート並べ替えリクエストを {$count} 件再実行しました。
sync-summary-order-queued = 未同期の項目についてローカル順序がまだキューに残っています。
proton-key-unlock-failed-password = Proton キーのロック解除に失敗しました。Proton メールボックスのパスワード / 2 つ目のパスワードを確認してやり直してください。
proton-password-not-accepted = Proton パスワードが受け付けられませんでした。もう一度お試しください。
proton-reauth-required = キー同期の前に Proton への再認証が必要です。繰り返す場合は再度サインインしてください。
proton-key-unlock-failed-generic = Proton キーのロック解除に失敗しました: {$error}
proton-error-unknown = 不明な Proton エラー
proton-account-fallback = Proton アカウント

camera-error-no-qr-in-image = 画像内に認証アプリの QR コードが見つかりませんでした。
camera-status-opening-device = カメラデバイスを開いています…
camera-status-portal-fallback = カメラポータルからフレームが返りませんでした。直接カメラアクセスを試しています…
camera-status-requesting-access = カメラへのアクセスを要求しています…
camera-status-connected = カメラに接続しました。QR コードを探しています…
camera-status-waiting-frames = カメラストリームが見つかりました。フレームを待っています…
camera-status-receiving-frames = カメラフレームを受信中: {$size}
camera-error-cancelled = カメラスキャンはキャンセルされました。
camera-error-no-portal-camera = デスクトップポータル経由で利用できるカメラがありません。
camera-error-timeout = QR コードが見つからないままカメラスキャンがタイムアウトしました。
camera-error-stream-ended = QR コードが見つかる前にカメラストリームが終了しました。
camera-error-no-portal-stream = カメラポータルがカメラストリームを公開しませんでした。
camera-error-no-device = カメラデバイスが見つかりません。Flatpak ではカメラポータルが利用可能か確認してください。
camera-error-linux-only = カメラインポートは現在 Linux でのみ利用できます。
camera-error-task-failed = カメラスキャンタスクに失敗しました: {$error}
camera-error-portal-stream-failed = カメラポータルストリームに失敗しました: {$error}
camera-error-open-portal-failed = カメラポータルを開けませんでした: {$error}
camera-error-query-portal-failed = カメラポータルを照会できませんでした: {$error}
camera-error-google-qr-not-found = カメラスキャンで Google Authenticator の QR コードが見つかりませんでした。{$details}
camera-error-scan-failed = カメラスキャンに失敗しました。{$details}
