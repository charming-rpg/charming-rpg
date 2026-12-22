# Who is who in a world

Part of [Running Charming](../../SERVER.md), which lists every section.

A user has one role in each world, and it can differ between worlds: the GM of one, a player in another. A GM runs the world, and does not also play in it. Nobody joins a world without its GM's say. The server gives each request's role; a client does not work it out. The protocol is in Worlds and members, and Seats, in docs/API.md.

* **World tokens on a server with sign-in** are off unless the server is started with `--oidc-world-tokens` (see Tokens on the server in docs/server/api-server.md). On, they open a world without an account, as `charming-rpg remote` needs them (see `charming-rpg remote` signing in in BACKLOG.md). A GM or keeper holds them, and only they can give one out, so they are not a way in for strangers, but someone given one can play as a guest without being a member
* **Several GMs** work, as equals
* Not built: changing a member's role, asking to join, invitations by email or links, and spectators (see Roles in a world: changing them, asking to join, and watching in BACKLOG.md)

## Where a role comes from

* Signing in gives no role in any world. Each world has its own members (see Members)
* A role comes from creating a world, or from an invitation (see Invitations). A role in a world only goes up this way; nobody loses one by it
* The summary gives `role`, so a client need not guess, and `keeper`

## Members

* A signed-in user who creates a world is recorded as its **creator**, and is its GM, or a player if it has an automatic GM, unless they choose (see A world with an automatic GM). The tokens are still made and shown once
* **Joining** is by invitation (see Invitations)
* A member opens the world with their session, as they would with their token. Anyone else signed in is refused with `403`, and told to join
* The server keeps members in PostgreSQL, with its users (see Users and their libraries in docs/server/users.md), never in the world file, as they are not game state. It removes them with the world, with its invitations and the design it tested, in one transaction, so a failure leaves none of them for a new world of the same id; and replacing the tokens turns out the members and takes back the invitations in one transaction, so nobody keeps an invitation the GM meant to end
* **A world's keepers look after its people** (see A world with an automatic GM for who a keeper is). They can list its members and take a player out, with no operator. A member can leave. The creator stays, as they are who a world's GM can always be found by; to end it, they remove the world
* **Removing the world, replacing its tokens and removing another GM are for its creator and the server's operators alone** (the user, 2026-12-06), as each is hard to undo or can lock the others out: any other GM is `403`, "Only the GM who made this world, or the server's operator, can remove it" (or "replace its tokens", "remove another GM"), and the page does not offer them. A GM may still leave, and still turn out a player. The creator is known by `creator` in the users' store, which stays with them as the tokens are replaced and cannot be removed; a world with no creator in the store, such as one whose creator an operator has removed, is looked after by the operators alone, which is the conservative choice (another GM cannot take it over by this). On a server with sign-in, a GM's world token is no creator either, so it is `403` for these three. Without sign-in no one is told apart, and any GM, or the server's token, may
* **What someone taken out brought goes home with them**: a library character of theirs in a seat goes back to their library with what it gained, as if they had taken it back, before they are taken out, and so does everyone's but the creator's when the tokens are replaced. While a Prompt waits it cannot, so they are not taken out until it is answered (see Leaving a world in docs/engine/statuses.md)
* Someone taken out needs a new invitation to come back. Where the server takes world tokens, one they hold still opens the world, so the page offers to replace the tokens as it takes them out, with `?keep_members=true`, which leaves everyone else inside, if they may (see Members); where it takes none, there is nothing to say
* **Replacing a world's tokens without that turns out everyone but the creator**, so a token which leaked cannot leave someone inside. Event streams of those turned out end at the next notice
* **A world's roles and seats are kept**: who is a member and with what role, who created it, and who holds each seat are read from PostgreSQL once, and kept in the server's memory, so a session's request, and an event stream at each notice, need not read them again. The server lets go of every world's as it changes any member: someone joining, leaving or taken out, a seat claimed or freed, a library character taken back, the tokens replaced, a user removed, or a world made or removed. So a stream ends at the next notice for someone taken out, as it did when it read them each time. In a debug build, which the tests are, each kept is read again and compared, so a change which did not let go of them fails a test. In a world whose members were read since one last changed, sessions keep working while the database is down; elsewhere they get `503`. World tokens need no database, and keep working, except in a world with several seats on a server with sign-in, where the database says which seats are free. Reading them took some 60 to 75 µs a time on PostgreSQL on the same host, measured on 2026-12-06, up to three times a request (a role, the creator and the seats); kept, a lookup in memory
* **A kept role assumes one server**: a change another server makes to the same PostgreSQL, or one made by hand in the database, is not seen until this server changes a member or restarts. Several servers sharing one store, which the MVP does not have, would need to tell each other, as the lock held while members change is in the process too (see What a review of the stores found in BACKLOG.md)
* An action is recorded on the Timeline by its character, never by the person (see Who acted in docs/engine/timeline.md)

## Who is online

* **A member is online** while a signed-in stream of theirs is open on the world (`GET .../events`), which a page holds once for all its tabs through the shared worker. It is kept **in the server's memory only**: a restart forgets it, and each page's stream tells it again as it reconnects. It is not in the users' store or the world file, as it is no part of the game and is read by nothing which works out a result; the clock it reads is the real one, for "last here 5 minutes ago" alone
* **Only the GMs are told, and may read it**: `online` and `last_here` in the members' list, and in the seats' list for the GM, and a `presence` notice on the world's stream for GMs, which a player never receives. A player sees who holds a seat as before, and no more
* **One notice for a change, not for a blink**: the first stream opening tells the GMs, and the last closing does so after three seconds if it has not opened again, so a page reconnecting says nothing. A second tab says nothing. A GM coming or going is read in the lists and is not told to the GMs, as it is no news to them
* A world token has no user, so it opens no presence. A user with the most streams open (see Streams) is refused as before
* Who came to each session is attendance, kept in the world file as each session starts, from who is online then, and changed by the GM (see Attendance in docs/engine/seats.md)

## Who plays which seat

The protocol is in Seats in docs/API.md.

* **A world with one seat** is shared: every member and token plays that character. A library character can still go in it, so someone can play their own character alone (see Library characters in seats in docs/engine/characters.md)
* **In a world with several**, a signed-in member claims a free seat, and gives it up when they like. One person has one seat, and each seat has one person. It is recorded with their membership, in PostgreSQL (`character` in `members`, unique within a world, so two claims cannot both succeed), so it ends when they stop being a member
* **A GM holds no seat**: they run the world, and cannot also play in it (see A GM holds no seat). The GM can act for any seat, by naming it, and can free any seat, and acts for the first if they name none
* **A player's world token has no account to record a claim against**, so it plays any seat nobody has claimed: the one named by the `Charming-Character` header, or the first free one. A claimed seat is closed to it. The page asks its holder who to play, as cards, in a world of several seats, and sends their choice with every request after (kept in that window), so a newcomer is not put in the first free character; the page's event stream is told the choice too (the same headers), so its notices are that seat's
* **Two holders of one token never play one seat unawares.** A client tells itself from another holder of the token with `Charming-Holder`, an id it makes up (the page keeps one for each window, `charming-rpg remote` makes one for each run; none sent is one shared holder). A seat a holder plays, with a request or an open stream, is theirs and is shown **taken** to another holder in the seats' list, who is not offered it; naming it is `409`, "seat `ugga` is played by someone else with a world token, last here 3 minutes ago; choose another, or ask the GM to free it in People", and naming none plays the first seat no other holder has. It is theirs for ten minutes after their last request, and while a stream is open. **The GM frees it**, in People, with Free (`DELETE .../seats/{seat}`, which for a seat a token played empties it), and the other may then take it. A world with one seat is shared by every holder, as before. Like who is online it is kept in the server's memory only, so a restart forgets it
* The GM's People says a seat a token played, "played with a world token, last here 5 minutes ago", from the seats' `token_last`, kept in the server's memory only, as who is online is. A client which names no seat plays the first free one and is listed there too, but the page: its requests before its holder has chosen name none and are not noted, as it only reads then
* A player with no seat can see a world's summary and seats, and nothing which needs a character, until they claim one
* **A seat the GM sets aside** stays its player's, who watches until it is brought back (see A seat set aside in docs/engine/seats.md); a seat the GM adds in play is free, for a member to claim as any is
* Not built: choosing a seat in the TTY, or in `charming-rpg remote`, which plays the first free seat no other holder plays. The page with a world token chooses (see above)

## A GM holds no seat

* A GM cannot claim a seat, and someone made GM gives up any they held, as they join, in the same transaction: a library character in it goes back to its library first, with what it gained, as freeing the seat takes it, and while it cannot, as a Prompt waits, the invitation is not used, and they are told why. So everything a GM does is recorded as `GM`, and they see everything, with nothing to spoil
* The GM can still act for any character (see Who plays which seat)

## A world with an automatic GM

With `gm = auto` nobody is the GM, so the person who creates it is a **player**, who can claim a character, and has its secrets kept from them. Otherwise it would be impossible to play a game you started. With `gm = manual`, its creator is its GM. **The creator can choose** either role as they create it, `role` in the request: a GM of a world with an automatic GM runs it, and the rules still answer for time until the GM switches to manual (see The GM's hands free in docs/engine/gm.md). A world with a human GM cannot be made with its creator as a player, as only a GM can invite another, and it would have none. **A creator who is a player is told no secrets** as a keeper: a chapter's report leaves out what it would say of the world's entities, and a restart gives their own summary. The content listing says which kind of GM each scenario has, so the page can say so at New world. Nor are they given the GM's token, when the world is created or its tokens replaced, as it opens every secret: they get the players' alone, and the operator can give a GM's.

**Keepers** look after a world: its GM, or its creator, whichever role they have. A keeper can invite players, list and take out members, replace tokens, restart and remove the world. Only a GM can invite a GM, and see the Timeline and what else is secret.

## Invitations

* A keeper makes an invitation, and gives its code to one person. Making it is the approval
* **A code works once, and lasts a week.** Only its hash is kept (in `invites`, in PostgreSQL), it is shown once, and it works only for its world
* An invitation can be taken back, and replacing the tokens without `?keep_members=true` takes back all of them
* A world's tokens cannot be used to join
* The page also gives the code as a link, `#join/` and the code after the page's address. The server sees nothing of it, as a fragment is not sent: the page reads it, and joins with the code as the form does, so the code's rules are the same
* **The world is named before it is joined**: one signed in who holds a code asks which world it is to, by its name, and the role it gives (`POST /api/v1/join/check`), which uses nothing up, so the page asks "You have an invitation to Friday at the Cellar, as a player. Join it?". A code which would not join tells nothing, as joining with it would refuse it, so only the holder of a good code learns the name
* **An invitation may name the seat it is for** (a player's only, in a world of several seats): `seat`, kept with it (`invites.seat`), which must be a seat the world has and no player holds. Whoever joins with it is told which character it is for before they join (`join/check` gives `seat_name`), and takes the seat as they join, if it is still free; if someone has taken it meanwhile they are let in all the same and choose as any newcomer does, and the answer leaves `seat` out. A GM's invitation never names one, as a GM holds no seat. The GM's People shows each invitation with its seat and each free seat with whether it is invited
* The page makes them in People (see People in docs/page/playing.md)
