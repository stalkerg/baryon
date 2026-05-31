# План строительства Proton Authenticator на GPUI

## Цель

Сделать нативный Linux-клиент Proton Authenticator на Rust + GPUI без WebView/WebKitGTK и без React/IndexedDB-слоя. Существующий Rust core из `proton-pass-common/proton-authenticator` должен стать основой бизнес-логики: TOTP/Steam, импорт/экспорт, QR, шифрование записей, ordering и sync conflict logic.

## Почему GPUI

- Один основной язык: Rust.
- Можно напрямую использовать существующий `proton-authenticator` crate без WASM и JS bridge.
- Нет зависимости от WebKitGTK, из-за которой текущая Tauri/Linux версия уже содержит workaround для OpenPGP.js/Argon2 SIMD.
- Подходит для быстрого, кастомного UI с карточками кодов, виртуальными списками и плавным рендером таймеров.

Ограничение: GPUI всё ещё молодой/pre-1.0 стек, поэтому проект лучше строить слоями так, чтобы UI можно было заменить без переписывания core/storage/sync.

## Предлагаемая структура проекта

```text
proton-authenticator-gpui/
  Cargo.toml
  src/
    main.rs                    # GPUI bootstrap
  crates/
    authenticator-domain/       # модели приложения, use-cases, ошибки
    authenticator-storage/      # SQLite + migrations + encrypted repository
    authenticator-security/     # keyring, password lock, HKDF/AES-GCM wrappers
    authenticator-sync/         # Proton Sync API client and merge orchestration
    authenticator-ui/           # GPUI views/components/theme
    authenticator-import/       # orchestration over existing Rust importers
  docs/
    PLAN_GPUI.md
```

## Что переиспользовать из текущего репозитория

### 1. Обязательно переиспользовать

- `proton-pass-common/proton-authenticator`
  - `AuthenticatorClient`
  - `AuthenticatorEntry`
  - TOTP/Steam generation
  - import/export
  - encrypted export
  - QR parser
  - issuer mapper
  - `calculate_operations_to_perform`
  - `reorder_items`
- `proton-pass-common/proton-authenticator-mobile`
  - как пример чистого API поверх core через UniFFI;
  - полезно как reference для ошибок и моделей.
- Текущие TS-модели из Tauri-приложения
  - `Item`
  - `RemoteKey`
  - `StorageKeyRef`
  - `ItemSyncMetadata`

### 2. Переиспользовать как спецификацию, но переписать на Rust

- `WebClients/applications/authenticator/src/lib/db/*`
  - схема данных;
  - миграционная логика v1-v4;
  - encrypted entity pattern.
- `src/lib/storage-key/*`
  - источники ключа: keyring/password/fallback;
  - salt + HKDF;
  - key rotation behavior.
- `src/lib/entries/sync.ts`
  - sync flow;
  - remote key fetch/store;
  - create/update/delete/reorder API calls.
- `src/store/entries.ts` и `src/store/backup.ts`
  - поведение add/edit/delete/reorder/import/export/backup.

### 3. Не тащить напрямую

- React UI.
- Redux store.
- Dexie/IndexedDB.
- Tauri commands/plugins.
- WebCrypto/OpenPGP.js worker code.
- JS QR fallback.

## Архитектура слоёв

```text
GPUI UI
  ↓ commands/events
Application services
  ↓
Domain model/use-cases
  ↓
Repositories: SQLite, keyring, filesystem, network
  ↓
Existing proton-authenticator Rust core
```

Главное правило: GPUI слой не должен знать о SQLite, Secret Service, Proton API и криптографических деталях. Он вызывает use-case методы и подписывается на state updates.

## Локальное хранилище

Заменить IndexedDB/Dexie на SQLite.

Минимальная схема:

```sql
items(
  id TEXT PRIMARY KEY,
  issuer TEXT NOT NULL,
  name TEXT NOT NULL,
  order_index REAL NOT NULL,
  encrypted_data BLOB NOT NULL
);

remote_keys(
  id TEXT PRIMARY KEY,
  user_key_id TEXT NOT NULL,
  encrypted_data BLOB NOT NULL
);

storage_key_ref(
  id TEXT PRIMARY KEY,
  source INTEGER NOT NULL,
  adapter_key_id TEXT,
  salt BLOB NOT NULL,
  unsafe_key BLOB
);

settings(
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

backup_state(
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
```

Шифровать чувствительные поля по аналогии с текущим encrypted entity middleware:

- открытыми оставить `id`, `issuer`, `name`, `order_index` для поиска/сортировки;
- секрет, uri, note, period, sync metadata хранить в `encrypted_data`;
- AES-GCM с domain separation tags:
  - `authenticator;item`
  - `authenticator;remote-key`
  - `authenticator;backup-password`
  - `authenticator;offline-verifier`

## Storage key и Linux keyring

Начать с Rust crate `keyring`:

- Linux: Secret Service backend;
- service name:
  - dev: `com.proton.authenticator.gpui.dev`
  - prod: `com.proton.authenticator.gpui`
- key id format: `adapter::keyring::<uuid>`.

Поддержать три режима:

1. `KEYRING` — нормальный режим.
2. `PASSWORD` — ключ выводится из app password.
3. `FALLBACK` — ключ хранится локально как unsafe fallback, только с явным предупреждением.

Нужно повторить поведение текущего `StorageKeyService`:

- init from stored ref;
- generate if missing;
- retry/reset flow;
- key rotation with re-encryption;
- safe rollback on migration failure.

## App lock

MVP:

- `none`
- `password`

Password lock:

- Argon2id для offline key derivation;
- random verifier encrypted by derived key;
- max failed attempts с destructive reset, как в текущей версии.

Позже:

- Linux biometrics через `fprintd` D-Bus как optional feature.
- Не делать biometrics обязательным: на Linux поддержка железа и desktop integration нестабильны.

## UI на GPUI

### Основные экраны

1. Launch/loading.
2. Unlock.
3. Main list.
4. Add/edit item modal.
5. Settings.
6. Import/export modal.
7. Sync login/status modal.
8. Error/recovery screen.

### Main list

Функции:

- поиск по issuer/name;
- карточки кодов;
- текущий и следующий код;
- countdown ring;
- click-to-copy;
- context menu: edit/delete;
- drag/reorder или keyboard reorder;
- состояние sync для локальных/remote записей.

### Rendering model

Не запускать отдельный timer на каждую карточку. Сделать один `OtpTicker`:

- tick раз в 250-500 ms для текста;
- более частый repaint только для countdown ring, если нужно;
- коды пересчитывать только при смене TOTP period boundary.

## Импорт/экспорт/backup

Использовать существующий Rust core:

- Aegis txt/json;
- Bitwarden csv/json;
- Ente txt/encrypted;
- Google Authenticator QR/migration URI;
- LastPass json;
- Proton Authenticator export;
- Proton Pass zip;
- 2FAS.

MVP import/export:

- manual import from file;
- manual export to JSON;
- encrypted export with password.

Дальше:

- automatic encrypted backups;
- backup pruning: последние 5 daily backups;
- directory must be under user home unless explicitly changed later.

## Proton Sync

Это самый сложный слой, делать после local-only MVP.

Нужно портировать из web/Tauri:

1. Proton auth/session.
2. User keys decrypt.
3. Remote authenticator encryption keys:
   - `GET authenticator/v1/key`
   - `POST authenticator/v1/key`
4. Entries:
   - `GET authenticator/v1/entry`
   - `POST authenticator/v1/entry/bulk`
   - `PUT authenticator/v1/entry/bulk`
   - `DELETE authenticator/v1/entry/bulk`
   - `PUT authenticator/v1/entry/{id}/order`
5. Merge:
   - use `calculate_operations_to_perform` from Rust core;
   - preserve sync metadata;
   - tolerate partial failures.

Возможные источники для native Proton API:

- портировать минимальный subset из `@proton/shared` на Rust;
- изучить `proton-sdk-rs2` как reference, но не завязываться на него без аудита;
- на первом этапе оставить sync disabled.

## Миграция с текущей Tauri версии

Приоритетный путь:

1. Экспорт из старого Tauri приложения через Proton Authenticator JSON.
2. Импорт в GPUI приложение.

Позже можно сделать helper:

- Tauri версия генерирует migration export;
- GPUI приложение импортирует его при первом запуске.

Не рекомендуется в MVP читать IndexedDB напрямую: формат зависит от WebKit storage и Dexie internals.

## Packaging для Linux

Цели:

- AppImage для быстрого тестирования;
- `.deb`;
- `.rpm`;
- позже Flatpak.

Нужно учесть runtime dependencies:

- Secret Service provider: GNOME Keyring, KWallet-compatible Secret Service, KeePassXC Secret Service и т.п.;
- D-Bus session;
- GPU/graphics requirements GPUI;
- font rendering and clipboard integration.

## Roadmap

### Phase 0 — Skeleton

- Cargo workspace.
- GPUI window.
- Basic theme.
- Logging.
- Build scripts.

### Phase 1 — Local-only MVP

- SQLite storage.
- Keyring storage key.
- Add/edit/delete/list OTP.
- Generate current/next codes via existing Rust core.
- Click to copy.
- Search.
- Manual import/export.

### Phase 2 — Security parity

- Password app lock.
- Key rotation.
- Encrypted automatic backup.
- Recovery/reset screen.
- Fallback key warning.

### Phase 3 — UX parity

- Reorder.
- Issuer icons/cache.
- Settings.
- Keyboard shortcuts.
- Accessibility pass.
- Better empty/error states.

### Phase 4 — Proton Sync

- Native auth/session.
- Remote keys.
- Entries sync.
- Conflict resolution.
- Offline queue.

### Phase 5 — Linux integration

- Optional fprintd biometrics.
- Tray/desktop actions if useful.
- Packaging/signing/update metadata.
- Crash/error reporting decision.

## MVP acceptance criteria

- App starts without WebView/WebKitGTK.
- User can add TOTP and Steam entries.
- Codes match current Proton Authenticator Rust core output.
- Local data is encrypted at rest.
- Storage key is in Linux Secret Service when available.
- Import/export interoperates with current Proton Authenticator.
- No secret is logged.
- Repository has tests for storage crypto, import/export, TOTP generation, and key rotation.

## Open questions

- Какой минимальный Proton auth subset нужен для sync без web stack?
- Использовать ли `proton-sdk-rs2` как временный reference или писать audited minimal client?
- Нужны ли tray/menu integrations в MVP?
- Какой формат темы: Proton-like custom palette или system adaptive?
- Нужно ли сохранять совместимость с текущими IndexedDB migrations или достаточно export/import?
