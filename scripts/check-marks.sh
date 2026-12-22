#!/bin/bash
# Refuses a publisher's or product's name or mark of a game anywhere in this
# repository (see No trademarks in AGENTS.md), and the name of a game system
# published apart, other than as a link to its repository (see
# scripts/check-fifth.py). The one exception to the marks is the attribution
# Pipsqueak's licence asks for, word for word. It prints each file and line
# it finds.
set -uo pipefail
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 1

# Games, publishers and sites. A warhammer is a weapon, so only the
# miniatures game's own names are here
MARKS="D&D|Dungeons ?& ?Dragons|Dungeon Master|Player'?s Handbook|Monster Manual|Wizards of the Coast|Hasbro|dndbeyond|Forgotten Realms|Faer[uû]n|Greyhawk|Pathfinder|Roll20|Foundry VTT|GURPS|Genesys|Call of Cthulhu|Blades in the Dark|Chaosium|Savage Worlds|Shadowrun|Apocalypse World|Powered by the Apocalypse|Mothership|Ironsworn|Fate Core|Owlbear Rodeo|Fantasy Grounds|Warhammer ?(40|Fantasy|Age)|W40K|\b40K\b|Games Workshop|Age of Sigmar|dnd5e|\b5e\b|\b5E\b|\b5th edition"
# Pipsqueak's source: named only where its licence asks, and in README.md,
# which gives its attribution and says what Pipsqueak implements
SOURCE="Mausritter|Losing Games|Games Omnivorous"
SOURCE_FILES=(README.md content/systems/pipsqueak/LICENCE.md content/systems/pipsqueak/NOTICE.md content/systems/pipsqueak/system.charmrpg)

status=0
exclude=(":!scripts/check-marks.sh")
if found=$(git grep -n -I -P "$MARKS" -- . "${exclude[@]}"); then
    echo "A trademark, where \"a fifth edition game\" or \"the SRD\" would do (see AGENTS.md):"
    echo "$found"
    status=1
fi
for f in "${SOURCE_FILES[@]}"; do exclude+=(":!$f"); done
if found=$(git grep -n -I -P "$SOURCE" -- . "${exclude[@]}"); then
    echo "The name of Pipsqueak's source outside its attribution (say \"the SRD\"):"
    echo "$found"
    status=1
fi
# Only the first lines of system.charmrpg and its description carry the
# attribution
if found=$(git grep -n -I -P "$SOURCE" -- content/systems/pipsqueak/system.charmrpg | grep -v -E '^content/systems/pipsqueak/system\.charmrpg:([1-9]|1[0-9]):'); then
    echo "The name of Pipsqueak's source in system.charmrpg outside the attribution at its head:"
    echo "$found"
    status=1
fi
python3 -I scripts/check-fifth.py || status=1
exit $status
