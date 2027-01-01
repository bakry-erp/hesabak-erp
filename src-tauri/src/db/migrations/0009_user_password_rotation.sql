-- Require each seeded or admin-reset account to rotate its temporary password.
ALTER TABLE users
ADD COLUMN must_change_password INTEGER NOT NULL DEFAULT 0
CHECK (must_change_password IN (0, 1));
