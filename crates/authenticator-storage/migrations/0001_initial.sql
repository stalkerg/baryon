-- SPDX-License-Identifier: GPL-3.0-only

CREATE TABLE IF NOT EXISTS items (
  id TEXT PRIMARY KEY NOT NULL,
  issuer TEXT NOT NULL,
  name TEXT NOT NULL,
  order_index REAL NOT NULL,
  encrypted_data BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS remote_keys (
  id TEXT PRIMARY KEY NOT NULL,
  user_key_id TEXT NOT NULL,
  encrypted_data BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS storage_key_ref (
  id TEXT PRIMARY KEY NOT NULL,
  source INTEGER NOT NULL,
  adapter_key_id TEXT,
  salt BLOB NOT NULL,
  unsafe_key BLOB,
  offline_verifier BLOB,
  created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE IF NOT EXISTS settings (
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_state (
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_items_order ON items(order_index);
CREATE INDEX IF NOT EXISTS idx_items_issuer_name ON items(issuer, name);
