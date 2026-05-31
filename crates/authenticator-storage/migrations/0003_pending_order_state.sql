-- SPDX-License-Identifier: GPL-3.0-only

CREATE TABLE IF NOT EXISTS pending_order_state (
  id TEXT PRIMARY KEY NOT NULL,
  ordered_item_ids TEXT NOT NULL,
  updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
