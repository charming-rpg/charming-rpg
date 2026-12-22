#!/bin/sh
# Runs once, when PostgreSQL first starts on an empty volume. Charming gets its
# own role and database, so it can reach nothing of Dex's.
set -eu
psql -v ON_ERROR_STOP=1 -v password="$CHARMING_DB_PASSWORD" \
    -U "$POSTGRES_USER" -d "$POSTGRES_DB" <<'SQL'
CREATE ROLE charming LOGIN PASSWORD :'password';
CREATE DATABASE charming OWNER charming;
SQL
