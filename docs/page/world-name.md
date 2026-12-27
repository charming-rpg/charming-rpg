# A world's name

Part of [The page](../../PAGE.md), which lists every section.

A world has a name its GM chose (see A world's name in SERVER.md), and the page shows it wherever it showed the id: the header, `Charming · Friday at the Field`, the title a phone's header holds, Your worlds and the buttons in them ("Friday at the Field (GM)", "Remove Friday at the Field"), a character's card saying where it is, the question before a world is removed, the invitation's Join in a notice, and a player's page told its world is gone: "The world Friday at the Field is not here any more", from the name the page already had (`shutOut` in `world.js`). The id stays what addresses, downloads (`friday.charm`) and the operator's page use. A world with no name, one of an older server still to be opened by its upgrade, shows its id. `worldName()` in `app.js` is the one place which says which.

A player's header keeps room for whose turn it is, so a long name is cut short there, ending in "…", and is said whole when pointed at (`web-tests/tests/player-where.spec.js`).
