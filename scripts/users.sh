# shellcheck shell=bash
# What scripts/setup.sh keeps about each user in deploy/dex/users.txt, in files
# of its own, one user to a line. Sourced, and tested by
# crates/charming-rpg-cli/tests/setup.rs.

# The password kept for exactly this email, if there is one. `file` has lines
# of `email: password`.
password_of() {
    local email=$1 file=$2
    awk -v who="$email: " 'index($0, who) == 1 { print substr($0, length(who) + 1); exit }' "$file"
}

# The id of a user, which Charming knows them by, so a new one would lose them
# their worlds and characters. It belongs to the username, and is made from the
# email only the first time, so a changed email is the same user. `file` has
# lines of `username id`.
user_id_of() {
    local username=$1 email=$2 file=$3 id
    id=$(awk -v who="$username" '$1 == who { print $2; exit }' "$file")
    if [ -z "$id" ]; then
        id=$(printf '%s' "$email" | sha256sum | cut -c1-32 |
            sed -E 's/(.{8})(.{4})(.{4})(.{4})(.{12})/\1-\2-\3-\4-\5/')
        echo "$username $id" >> "$file"
    fi
    echo "$id"
}

# A value from an env file, or nothing.
env_of() {
    local name=$1 file=$2
    sed -n "s/^$name=//p" "$file" | tail -n 1
}

# Whether a provider is turned on: its <PREFIX>_CLIENT_ID is in the env file.
provider_on() {
    local prefix=$1 file=$2
    [ -n "$(env_of "${prefix}_CLIENT_ID" "$file")" ]
}

# Why Dex's own passwords (`enablePasswordDB`, `staticPasswords`, users.txt)
# are on, or nothing if they are off. They are on when .env asks for them
# (`CHARMING_LOCAL_SIGN_IN=yes`), when the page is told to offer them
# (`local` in CHARMING_OIDC_SIGN_IN_WITH), and where .env turns on neither
# Google nor Discord, so a server set up with passwords is never locked out by
# running setup again.
passwords_why() {
    local file=$1
    if [ "$(env_of CHARMING_LOCAL_SIGN_IN "$file")" = yes ]; then
        echo asked
    elif env_of CHARMING_OIDC_SIGN_IN_WITH "$file" | grep -Eq "(^|,)[[:space:]]*local[[:space:]]*="; then
        echo listed
    elif ! provider_on GOOGLE "$file" && ! provider_on DISCORD "$file"; then
        echo no-provider
    fi
}

# The ways to sign in the page offers when .env does not say
# (CHARMING_OIDC_SIGN_IN_WITH): each provider turned on, and Dex's passwords
# if they are on. Nothing if there is only the passwords, which the page offers
# as one button, "Sign in".
default_ways() {
    local file=$1 ways=""
    provider_on GOOGLE "$file" && ways="google=Google"
    provider_on DISCORD "$file" && ways="${ways:+$ways,}discord=Discord"
    [ -n "$ways" ] || return 0
    [ -z "$(passwords_why "$file")" ] || ways="$ways,local=Email"
    echo "$ways"
}

# Prints a Dex connector, or nothing if the env file has no <PREFIX>_CLIENT_ID,
# e.g. GOOGLE_CLIENT_ID. `id` is the connector's id in Dex, `name` what the
# complaints call it. Google and Discord have accounts for anyone, and anyone
# may sign in unless CHARMING_OIDC_ALLOWED lists who may; <PREFIX>_ANYONE=no
# refuses to turn on without that list. It fails where nobody would see the
# button.
connector_of() {
    local id=$1 prefix=$2 name=$3 file=$4 template=$5
    [ -n "$(env_of "${prefix}_CLIENT_ID" "$file")" ] || return 0
    if [ -z "$(env_of "${prefix}_CLIENT_SECRET" "$file")" ]; then
        echo "${prefix}_CLIENT_ID is set but ${prefix}_CLIENT_SECRET is not. Add it to .env." >&2
        return 1
    fi
    if [ -z "$(env_of CHARMING_OIDC_ALLOWED "$file" | tr -d ' ,')" ] &&
        [ "$(env_of "${prefix}_ANYONE" "$file")" = no ]; then
        echo "${prefix}_ANYONE=no, and CHARMING_OIDC_ALLOWED lists nobody, so nobody could sign in with $name." >&2
        echo "Add who may to .env, e.g. CHARMING_OIDC_ALLOWED=ann@example.org," >&2
        echo "or take ${prefix}_ANYONE=no out to let in everyone with a $name account." >&2
        return 1
    fi
    if ! env_of CHARMING_OIDC_SIGN_IN_WITH "$file" | grep -Eq "(^|,)[[:space:]]*${id}[[:space:]]*="; then
        echo "The page would not offer $name, so CHARMING_OIDC_SIGN_IN_WITH must name it." >&2
        echo "Add it to .env, e.g. CHARMING_OIDC_SIGN_IN_WITH=$id=$name,local=Email" >&2
        return 1
    fi
    cat "$template"
}

# Dex's connectors from the env file, under `connectors:`, or nothing if it
# turns none on. `dir` holds google.yaml and discord.yaml.
connectors_of() {
    local file=$1 dir=$2 google discord
    # Bash leaves out `set -e` in $(...), so a refusal is passed on by hand.
    google=$(connector_of google GOOGLE Google "$file" "$dir/google.yaml") || return 1
    discord=$(connector_of discord DISCORD Discord "$file" "$dir/discord.yaml") || return 1
    [ -n "$google$discord" ] || return 0
    echo "connectors:"
    [ -z "$google" ] || printf '%s\n' "$google"
    [ -z "$discord" ] || printf '%s\n' "$discord"
}

# What setup did, in plain words, from the env file and what it decided. The
# last two arguments: the passwords' reason (see passwords_why), and how many
# users have a password in the credentials file.
sign_in_report() {
    local file=$1 why=$2 kept=$3 name prefix any=""
    local allowed admins gms
    allowed=$(env_of CHARMING_OIDC_ALLOWED "$file" | tr -d ' ')
    admins=$(env_of CHARMING_OIDC_ADMINS "$file")
    gms=$(env_of CHARMING_OIDC_GMS "$file")
    echo "Signing in:"
    for name in Google:GOOGLE Discord:DISCORD; do
        prefix=${name#*:}
        provider_on "$prefix" "$file" || continue
        any=yes
        if [ -n "${allowed//,/}" ]; then
            echo "  ${name%:*}: on, for $allowed only (CHARMING_OIDC_ALLOWED)."
        else
            echo "  ${name%:*}: on, for anyone with a ${name%:*} account. A world is joined only by its GM's invitation."
        fi
    done
    if [ -z "$any" ]; then
        echo "  Neither Google nor Discord is on: GOOGLE_CLIENT_ID or DISCORD_CLIENT_ID is not in .env."
        echo "  The way a server is meant to be set up is Google or Discord alone, with no passwords kept here"
        echo "  (see Signing in with Google and Signing in with Discord in docs/server/stack.md). Until then Dex's own"
        echo "  passwords stay, as they were, so nobody is locked out."
    fi
    case $why in
    asked) echo "  Dex's passwords: on, as CHARMING_LOCAL_SIGN_IN=yes asks. The users are in deploy/dex/users.txt." ;;
    listed) echo "  Dex's passwords: on, as CHARMING_OIDC_SIGN_IN_WITH names local. The users are in deploy/dex/users.txt." ;;
    no-provider) echo "  Dex's passwords: on, the users in deploy/dex/users.txt." ;;
    *)
        echo "  Dex's passwords: off. CHARMING_LOCAL_SIGN_IN=yes in .env turns them on, with the users in deploy/dex/users.txt."
        if [ "$kept" -gt 0 ]; then
            echo "  $kept users have a password in deploy/dex/credentials.generated, and cannot sign in with it now."
        fi
        ;;
    esac
    if [ -n "$any" ]; then
        case ",$admins," in
        *,admin@example.org,* | ,,)
            echo "  Operators: CHARMING_OIDC_ADMINS is ${admins:-admin@example.org}, an address nobody has."
            echo "  Put your own Google or Discord email in CHARMING_OIDC_ADMINS in .env, to be the operator."
            ;;
        *) echo "  Operators: $admins (CHARMING_OIDC_ADMINS)." ;;
        esac
        case ",$gms," in
        *,gm@example.org,* | ,,)
            echo "  GMs: only an operator or a GM makes worlds; CHARMING_OIDC_GMS is ${gms:-gm@example.org}."
            echo "  Name GMs' emails in CHARMING_OIDC_GMS, or make them on Operator functions once signed in."
            ;;
        *) echo "  GMs: $gms (CHARMING_OIDC_GMS), and the operators." ;;
        esac
    fi
}
