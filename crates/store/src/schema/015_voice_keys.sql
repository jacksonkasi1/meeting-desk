-- The person's own keys for services that turn speech into words. Here and not
-- in the Keychain: macOS asks for the password again for every item there
-- after an update of the app. Nothing else reads this table.
CREATE TABLE voice_keys (
    service TEXT PRIMARY KEY,
    key TEXT NOT NULL
) STRICT;
