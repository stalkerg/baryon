-- SPDX-License-Identifier: GPL-3.0-only

CREATE INDEX IF NOT EXISTS idx_remote_keys_user_key_id ON remote_keys(user_key_id);
