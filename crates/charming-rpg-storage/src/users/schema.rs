//! The steps from an empty database to the current layout, for PostgreSQL.

/// The steps from an empty database to the current layout. Only ever added
/// to: each runs once, in order, and the number done is in `schema_version`.
pub(super) const MIGRATIONS: [&str; 30] = [
    "
CREATE TABLE users (
    id TEXT PRIMARY KEY,
    email TEXT,
    name TEXT,
    first_seen BIGINT NOT NULL,
    last_seen BIGINT NOT NULL
);
CREATE TABLE characters (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    system TEXT NOT NULL,
    system_version TEXT NOT NULL,
    name TEXT NOT NULL,
    attributes JSONB NOT NULL,
    created BIGINT NOT NULL,
    updated BIGINT NOT NULL
);
CREATE INDEX characters_of_owner ON characters (owner, system, name);
",
    "
CREATE TABLE members (
    world TEXT NOT NULL,
    member TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('player', 'gm')),
    creator BOOLEAN NOT NULL,
    PRIMARY KEY (world, member)
);
CREATE INDEX worlds_of_member ON members (member, world);
",
    "
ALTER TABLE members ADD COLUMN character TEXT;
ALTER TABLE members ADD CONSTRAINT one_player_to_a_seat UNIQUE (world, character);
",
    "
CREATE TABLE invites (
    id TEXT PRIMARY KEY,
    world TEXT NOT NULL,
    code_hash TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL CHECK (role IN ('player', 'gm')),
    expires BIGINT NOT NULL
);
CREATE INDEX invites_of_world ON invites (world);
",
    "
CREATE TABLE placements (
    character TEXT PRIMARY KEY REFERENCES characters (id) ON DELETE CASCADE,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    world TEXT NOT NULL,
    seat TEXT NOT NULL,
    seated BOOLEAN NOT NULL,
    chapter BIGINT NOT NULL
);
CREATE INDEX placements_of_world ON placements (world, seat);
CREATE INDEX placements_of_owner ON placements (owner);
CREATE UNIQUE INDEX one_character_to_a_seat ON placements (world, seat) WHERE seated;
",
    "
ALTER TABLE characters ADD COLUMN checked TEXT;
ALTER TABLE characters ADD COLUMN items JSONB NOT NULL DEFAULT '[]';
ALTER TABLE characters ADD COLUMN entity_type TEXT;
ALTER TABLE characters ADD COLUMN made_from JSONB;
CREATE TABLE drafts (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    system TEXT NOT NULL,
    revision BIGINT NOT NULL,
    body JSONB NOT NULL,
    created BIGINT NOT NULL,
    updated BIGINT NOT NULL
);
CREATE INDEX drafts_of_owner ON drafts (owner, system, id);
",
    "
ALTER TABLE characters ADD COLUMN edits JSONB NOT NULL DEFAULT '[]';
ALTER TABLE characters ADD COLUMN edits_played BIGINT NOT NULL DEFAULT 0;
ALTER TABLE characters ADD COLUMN sent_back JSONB;
",
    "
CREATE TABLE designs (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    system TEXT NOT NULL,
    revision BIGINT NOT NULL,
    files JSONB NOT NULL,
    created BIGINT NOT NULL,
    updated BIGINT NOT NULL
);
CREATE INDEX designs_of_owner ON designs (owner, name, id);
CREATE TABLE design_versions (
    design TEXT NOT NULL REFERENCES designs (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    saved BIGINT NOT NULL,
    changed JSONB NOT NULL,
    files JSONB NOT NULL,
    PRIMARY KEY (design, revision)
);
",
    "
CREATE TABLE pools (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    system TEXT NOT NULL,
    name TEXT NOT NULL,
    dice TEXT NOT NULL,
    created BIGINT NOT NULL
);
CREATE INDEX pools_of_owner ON pools (owner, system, name);
",
    "
CREATE TABLE design_worlds (
    world TEXT PRIMARY KEY,
    design TEXT NOT NULL REFERENCES designs (id) ON DELETE CASCADE,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    made BIGINT NOT NULL
);
CREATE INDEX design_worlds_of_owner ON design_worlds (owner, design, made);
",
    "
ALTER TABLE designs ADD COLUMN party JSONB;
",
    "
ALTER TABLE design_versions ADD COLUMN name TEXT;
ALTER TABLE design_versions ADD COLUMN lines JSONB NOT NULL DEFAULT '{}';
",
    // What the server's operators say of users, and what they did (see The
    // server's users in docs/server/signing-in.md). An act names its operator and subject
    // by id, without a reference, so it outlasts a user who is removed
    "
ALTER TABLE users ADD COLUMN gm BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE users ADD COLUMN blocked BOOLEAN NOT NULL DEFAULT FALSE;
CREATE TABLE operator_acts (
    id BIGSERIAL PRIMARY KEY,
    at BIGINT NOT NULL,
    operator TEXT,
    operator_name TEXT,
    act TEXT NOT NULL,
    subject TEXT NOT NULL,
    said TEXT NOT NULL
);
",
    // Each user's pictures and sounds (see A library of your own in
    // Assets in a world in docs/server/api-server.md), whose files are in the file store, by `hash`
    "
CREATE TABLE assets (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    hash TEXT NOT NULL,
    kind TEXT NOT NULL,
    media TEXT NOT NULL,
    width BIGINT,
    height BIGINT,
    length_ms BIGINT,
    size BIGINT NOT NULL,
    label TEXT NOT NULL,
    description TEXT NOT NULL,
    licence TEXT NOT NULL,
    credit TEXT NOT NULL,
    link TEXT,
    fetched BIGINT,
    problem TEXT,
    created BIGINT NOT NULL
);
CREATE INDEX assets_of_owner ON assets (owner, created, id);
",
    // When a user's sessions were last ended, by signing out or being
    // blocked: a session signed in before it is refused (see Sessions in
    // docs/server/signing-in.md)
    "
ALTER TABLE users ADD COLUMN sessions_from BIGINT;
",
    // Content files are `.charmrpg`, where they were `.hcl` (see Files in
    // DSL.md), so each design's files, and each version's, are renamed, as
    // the loader finds no other
    "
CREATE FUNCTION charmrpg_path(path TEXT) RETURNS TEXT AS $$
    SELECT CASE WHEN path ILIKE '%.hcl' THEN left(path, length(path) - 4) || '.charmrpg'
                ELSE path END
$$ LANGUAGE SQL IMMUTABLE;
CREATE FUNCTION charmrpg_keys(files JSONB) RETURNS JSONB AS $$
    SELECT COALESCE(jsonb_object_agg(charmrpg_path(key), value), '{}'::jsonb)
    FROM jsonb_each(files)
$$ LANGUAGE SQL IMMUTABLE;
UPDATE designs SET files = charmrpg_keys(files);
UPDATE design_versions SET
    files = charmrpg_keys(files),
    lines = charmrpg_keys(lines),
    changed = (SELECT COALESCE(jsonb_agg(charmrpg_path(path)), '[]'::jsonb)
               FROM jsonb_array_elements_text(changed) AS path);
DROP FUNCTION charmrpg_keys(JSONB);
DROP FUNCTION charmrpg_path(TEXT);
",
    // A library character its owner shows to the GMs of their worlds (see
    // Who can reach a character in docs/server/users.md)
    "
ALTER TABLE characters ADD COLUMN IF NOT EXISTS shown_to_gms BOOLEAN NOT NULL DEFAULT FALSE;
",
    // Whether a test world was made to play or to draw the maps in (see Test worlds in docs/server/api-server.md)
    "
ALTER TABLE design_worlds ADD COLUMN IF NOT EXISTS kind TEXT NOT NULL DEFAULT 'play';
",
    // A design published as a scenario New world offers, by the scenario's
    // id, with the files as they were published (see Published scenarios in docs/server/api-server.md)
    "
ALTER TABLE designs ADD COLUMN IF NOT EXISTS published BIGINT;
ALTER TABLE designs ADD COLUMN IF NOT EXISTS published_as TEXT;
ALTER TABLE designs ADD COLUMN IF NOT EXISTS published_files JSONB;
CREATE UNIQUE INDEX IF NOT EXISTS designs_published_as ON designs (published_as);
",
    // What a design's archives carry, so a later one is known as a later
    // version of it (see Archives in docs/server/api-server.md)
    "
ALTER TABLE designs ADD COLUMN IF NOT EXISTS lineage TEXT;
CREATE INDEX IF NOT EXISTS designs_of_lineage ON designs (owner, lineage);
",
    // What a library character's archives carry, as a design's do
    "
ALTER TABLE characters ADD COLUMN IF NOT EXISTS lineage TEXT;
",
    // The lists sort `COLLATE "C"`, comparing bytes (see Ordering in
    // DSL.md), so the indexes which serve them do too, and can give the
    // order: the column which is compared for equality is left as it is
    "
DROP INDEX characters_of_owner;
CREATE INDEX characters_of_owner ON characters
    (owner, system COLLATE \"C\", name COLLATE \"C\", id COLLATE \"C\");
DROP INDEX drafts_of_owner;
CREATE INDEX drafts_of_owner ON drafts (owner, system COLLATE \"C\", id COLLATE \"C\");
DROP INDEX worlds_of_member;
CREATE INDEX worlds_of_member ON members (member, world COLLATE \"C\");
DROP INDEX placements_of_world;
CREATE INDEX placements_of_world ON placements
    (world, seat COLLATE \"C\", character COLLATE \"C\");
DROP INDEX placements_of_owner;
CREATE INDEX placements_of_owner ON placements
    (owner, world COLLATE \"C\", seat COLLATE \"C\", character COLLATE \"C\");
DROP INDEX designs_of_owner;
CREATE INDEX designs_of_owner ON designs (owner, name COLLATE \"C\", id COLLATE \"C\");
DROP INDEX pools_of_owner;
CREATE INDEX pools_of_owner ON pools
    (owner, system COLLATE \"C\", name COLLATE \"C\", id COLLATE \"C\");
DROP INDEX assets_of_owner;
CREATE INDEX assets_of_owner ON assets (owner, created DESC, id COLLATE \"C\");
",
    // The first sign-in page: what the operators say on it, and each user's
    // latest read of it (see The first sign-in page in MVP62.md)
    "
CREATE TABLE IF NOT EXISTS welcome (
    id INT PRIMARY KEY CHECK (id = 1),
    words JSONB NOT NULL,
    min_age INT
);
ALTER TABLE users ADD COLUMN IF NOT EXISTS welcome_read JSONB;
",
    // A table's agreements, word for word, each member's signature of one
    // and the GM's countersignature, and the keys they sign with, the
    // public half alone (see Agreements recorded and signed in MVP62.md).
    // A key removed is kept, marked, so what it signed can still be
    // checked; a user removed takes their keys and signatures, and each
    // agreement counts the signers it lost
    "
CREATE TABLE IF NOT EXISTS user_keys (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    public_key JSONB NOT NULL,
    added BIGINT NOT NULL,
    removed BIGINT
);
CREATE INDEX IF NOT EXISTS keys_of_owner ON user_keys (owner, added, id COLLATE \"C\");
CREATE TABLE IF NOT EXISTS agreements (
    id TEXT PRIMARY KEY,
    world TEXT NOT NULL,
    title TEXT NOT NULL,
    text TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    added_by TEXT,
    added BIGINT NOT NULL,
    retired BIGINT,
    removed_signers BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS agreements_of_world ON agreements (world, added, id COLLATE \"C\");
CREATE TABLE IF NOT EXISTS signatures (
    id TEXT PRIMARY KEY,
    agreement TEXT NOT NULL REFERENCES agreements (id) ON DELETE CASCADE,
    signer TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    statement TEXT NOT NULL,
    signature TEXT NOT NULL,
    signed BIGINT NOT NULL,
    countersigns TEXT REFERENCES signatures (id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS signatures_of_agreement ON signatures (agreement, signed, id COLLATE \"C\");
CREATE UNIQUE INDEX IF NOT EXISTS one_signature_each ON signatures (agreement, signer)
    WHERE countersigns IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS one_countersignature_each ON signatures (countersigns)
    WHERE countersigns IS NOT NULL;
",
    // What a signer signed is looked up by the signer, as a user is removed
    // (the unique index above begins with the agreement)
    "
CREATE INDEX IF NOT EXISTS signatures_of_signer ON signatures (signer);
",
    // Whether a user has ever been a member of a world, kept if they leave
    // it, for the quotas of one who has not (see Limits for those signed in
    // in docs/server/api-server.md). Those who are members now are backfilled
    "
ALTER TABLE users ADD COLUMN IF NOT EXISTS joined_world BOOLEAN NOT NULL DEFAULT FALSE;
UPDATE users SET joined_world = TRUE WHERE id IN (SELECT member FROM members);
",
    // The seat an invitation names, which whoever joins with it takes if it
    // is free (see Invitations in docs/server/roles.md)
    "
ALTER TABLE invites ADD COLUMN IF NOT EXISTS seat TEXT;
",
    // A library character's portrait, by its picture's id in its owner's
    // library (see A character's portrait in docs/engine/characters.md)
    "
ALTER TABLE characters ADD COLUMN IF NOT EXISTS portrait TEXT;
",
    // A user's request for the operators to remove their account, and
    // an operator turning it down, each the time it was done; and how to
    // reach the operators (see Asking the operator to remove an account in
    // docs/server/signing-in.md)
    "
ALTER TABLE users ADD COLUMN IF NOT EXISTS removal_asked BIGINT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS removal_turned_down BIGINT;
ALTER TABLE welcome ADD COLUMN IF NOT EXISTS contact TEXT;
",
    // The provider's newest refresh token for a user, which every device of
    // theirs is renewed by, and until when one of them has its turn at it
    // (see Sessions in docs/server/signing-in.md)
    "
ALTER TABLE users ADD COLUMN IF NOT EXISTS provider_token TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS renewing_until BIGINT;
",
];
