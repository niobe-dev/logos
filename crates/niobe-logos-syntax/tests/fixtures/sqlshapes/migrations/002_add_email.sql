-- SPDX-License-Identifier: Apache-2.0
-- Copyright (c) Viacheslav Shynkarenko

ALTER TABLE users ADD COLUMN email text;
CREATE UNIQUE INDEX IF NOT EXISTS users_by_email ON users (email);
