# Charming MVP 62 - Safety said to a newcomer

**Status: in progress.** Asked for by the user, 2026-12-08: "Do the safety section, draft the text based on common examples as a starting point, assume a legal review will be done offline". This takes in items 18 and 19 of Shipping the MVP in BACKLOG.md: A first sign-in page, An age warning, and Agreements recorded and signed, which was on hold until legal advice. See Implementation Status.

A group's own server is played by people who need not all know each other, a newcomer among them. The safety tools are built (see Safety tools in docs/server/api-server.md), but a newcomer finds them only once they are in a world. Now the first time someone signs in, before their first screen, a page says what Charming does for their safety and privacy, who sees what, and where the group talks. The operator adds words of their own, such as a code of conduct and who to contact, and may set a least age for their server. A scenario may say the least age it suits, and a world's GM sets the world's. And a table may write down what it agreed, a table agreement or a consent checklist, which each player and the GM sign.

# The words are a draft

**Every text this MVP adds is a starting point, for a legal review done offline, before a server is opened to people its operator does not know.** Each was drafted from what common services say: a privacy summary in plain words, as small community services give one, the TTRPG Safety Toolkit's tools, and a code of conduct in the shape of the Contributor Covenant's and of game communities'. Each statement is a promise the server keeps, so each was checked against what the code does now, and is kept in step with SERVER.md as either changes. The texts are files of their own, so a reviewer reads and changes them without reading code:

* `crates/charming-rpg-server/welcome/`: the first sign-in page's sections, `intro.md`, `table.md`, `gm.md`, `players.md`, `operator.md`, `kept.md`, `talk_discord.md` or `talk.md`, and `warranty.md`; and `code_of_conduct.md`, an example an operator starts their own words from
* `crates/charming-rpg-server/agreements/`: `table.md`, an example table agreement a GM starts from; `disclaimer.md`, said wherever agreements are offered; and `signing.md`, said as one signs

A change to any of them shows the page again to everyone at their next sign-in (see Reading it recorded), so a reviewed text reaches everyone who read the draft.

# Goals

* **A newcomer is told before they play**, not after: the safety tools, what their GM, other players and the operator see, what is kept about them, and where the group talks
* **The operator says more**: their own words, any of Charming's replaced, and a least age, each marked as theirs
* **Reading is recorded**, by version, so a change is read again, and the operator sees who has read the current text
* **Who a world suits is said**: the server's least age, Discord's, the scenario's and the world's, the highest the one that counts, asked and recorded, never verified
* **A table's agreements are kept word for word**, signed by each player and countersigned by the GM, with keys the server never holds, and a disclaimer that they are a convenience, not a legal record

# Features

## The first sign-in page

**Safety and privacy** is a page of its own, at `#welcome`, in the first screen's look. A signed-in user who has not read its current text is shown it before anything else, wherever they were going, and goes on there once they have read it, as a link kept through signing in does (see The first screen in docs/page/playing.md). It is kept to read again from **Safety and privacy** beside Sign out, and from the first guide, `help/start`.

Its sections, in order, each Charming's text unless the operator replaced it:

1. **Before you play** (`intro`)
2. **Safety at the table** (`table`): lines and veils, the X-card and Pause, content notes, and that the table, not Charming, decides when a scene crosses a line
3. **What your GM sees** (`gm`): everything in their world, your email, and not who added a line anonymously or tapped the X-card
4. **What other players see** (`players`): your character, not your name or email
5. **What the server's operator sees** (`operator`): everything kept on the server, as anyone running one can, said plainly; what Charming's pages give them; and the two things kept nowhere
6. **What is kept about you** (`kept`): the account, what you make, the cookies, the server's own records, and how to have it removed: **Remove my account…** on the first screen, a request to the operator (see Asking the operator to remove an account in docs/server/signing-in.md), and the operator's contact, which the operator gives on Operator functions and the page shows where it says to ask them
7. **Where your group talks** (`talk`): Discord, where the server can post to it, with Discord's terms and least age; anywhere the group chooses, where it cannot
8. **Who this server is for** (`age`), where the operator set a least age: "This server is for people aged 16 and older.", with a box to tick, "I am 16 or older", which must be ticked to go on
9. **From the people who run this server** (`own`), where the operator wrote any
10. **About this page** (`warranty`): what the software promises, and that the operator is responsible for running the server and for their own words

**I have read this** at its end records the read and goes on. A user who does not want to go on signs out from the same page. Nothing else on the server waits for the read: it is the page which shows it first, so another client, `charming-rpg remote` or a script, is not stopped by it.

## The operator's part

On **Operator functions**, **Safety and privacy page**:

* **Each section** with Charming's words, and **Use my own words**, which opens a box with Charming's text to start from; with words of their own, **Back to Charming's**. The `age` section is not text but the least age (below)
* **Your own words**, for the `own` section: a code of conduct, the group's rules, who to contact to report abuse. **Start from Charming's example** fills it with `code_of_conduct.md`, to change
* **The server's least age**: none, or a number from 1 to 99, e.g. 13, 16 or 18
* What an operator writes is plain text, drawn as Markdown, at most 20,000 characters a section, held as every text a user sends is (see Text users send in docs/server/api-server.md)
* **The page marks the operator's words**: a section they wrote says "From this server's operator" under its heading, so a reader knows Charming's promises from the server's
* Every change is among what operators did, e.g. "Changed the safety page: What your GM sees"
* A line above the sections reminds the operator: "Charming's words are a starting point, not legal advice. Have them reviewed for your server, and keep your own true."

## Reading it recorded

* **A version is the SHA-256 of the text as shown**: every section's heading and words, and the least age, in order. The page's version changes when the operator changes anything, or a new Charming changes its words
* **A request to remove an account is kept in the users' store**, its time, and an operator's answer to it, until they are removed, which clears it. `welcome.contact` keeps how to reach the operator, shown in the page's text, so a change to it changes the page's version
* **The users' store keeps, for each user, their latest read**: when, the version, the version of each section, and the least age they said they were, if one was asked. Only the latest, so it is as little as can be kept, and it is removed with the user
* **When the version changes**, each user is shown the page again at their next sign-in, or as their page next reads who is signed in, with the sections which changed since their read marked "Changed since you last read this"
* **The operator sees who has read the current version**: a column of the users' list, **Read**, "Current", "An older version" or "Never", searchable and sorted as the others are

## Age

Asked and recorded, never verified: Charming keeps no birth date or document, which would be more personal data than a group's server should hold, children's above all. An operator who must verify ages does so through their identity provider, which Charming trusts (see Signing in in docs/server/signing-in.md).

* **The server's least age**, set by the operator: said on the first sign-in page, which asks each user to confirm it, and recorded with their read. Raising it changes the page's version, so everyone confirms again. With none set, the page says nothing of age
* **A scenario's least age**: `min_age = 16` in the `scenario` block, beside `content_notes` (see Content notes in docs/dsl/scenarios.md), a whole number from 1 to 99. Shown with the content notes wherever they are: New world, the workshop's list of designs, the next chapter's choice and the world's Safety. A number, not a rating's scale, as a scale would need naming and its owner's leave, and the content notes already say why in the scenario's own words
* **A world's least age, set by its GM** in Safety, as they set lines and veils: it starts as its scenario's, and the GM may raise it, or lower it, as they know how they run it, e.g. a gory scenario run with its gore veiled; never below the server's, which the setting says, and which the server refuses with "This server is for 16 and older, so its worlds are too.". It is kept with the world's lines and veils, in `<id>.safety.json`, so it goes through a restart and a chapter; a world restored from a backup, which leaves that file out, falls back to its scenario's, the safe side
* **Discord's**: where a world has a Discord channel linked, its Safety says "Discord is for 13 and older in most countries, and older in some." beside the world's, and the GM linking a channel is told the same
* **What counts** is said in one line in Safety and above the seats in People: "This world is for 16 and older.", the highest of the server's, the world's and, where linked, Discord's. Players are told when the GM changes it, by the `safety` notice, which reads Safety again
* **The next chapter** shows its scenario's least age beside the world's, for the GM to keep or change

## Agreements recorded and signed

A table writes down what it agreed: a table agreement, the session zero's answers, a consent checklist. Each is kept word for word, and each player signs it, and the GM countersigns each player's signature, so the GM can see who agreed to what, and when. Only the GM sees who has signed and who has not: a player sees the agreement, their own signature, and how many have signed, never another's name, as the first sign-in page promises players that others are not shown their name unless they look after the world (Decision 8).

* **A GM adds an agreement** in the world's Safety, **Agreements**: a title and its text, plain text drawn as Markdown, at most 20,000 characters. **Start from Charming's example** fills it with `agreements/table.md`. Once added, its words never change: a change is a new agreement, and the old one is **Retired**, kept with its signatures, and said so
* **Kept word for word, with its SHA-256**, in the users' store, with the world's id, who added it, and when. A published checklist is linked by its address, never copied, unless its licence allows it, as Safety's Tools tables use are
* **A member signs** an agreement from Safety: the page shows its text, the disclaimer and what signing means (`signing.md`), and **Sign** signs a statement of what they agree to with their key. A player who has not signed an agreement of their world sees "Your GM asks you to read and sign: Our table agreement", once, as they open it
* **The GM countersigns** each player's signature, from the same list, where each agreement says who has signed, who is waiting for the GM, and who has not signed. The GM's own signature on an agreement is theirs as a member; their countersignature is on each player's statement
* **What is signed** is a statement, as canonical JSON (keys in order, no spaces): `{"agreement":"<id>","by":"<user id>","sha256":"<the text's>","signed_at":<ms>,"world":"<id>"}`, and for a countersignature the same with `"countersigns":"<the player's signature's id>"`. The server checks each signature against the user's key as it is sent, and keeps the statement, the signature and the key's id, so anyone can check them again
* **Keys for GMs and players**: each user adds a key from **Your keys**, on the first screen: a key pair made in the browser (WebCrypto ECDSA P-256), whose private half is not exportable and stays in that browser's storage, and whose public half the server keeps. A user may have one in each browser, named by them, e.g. "Laptop", and may remove one, which leaves what it signed signed, but signs no more. A user has at most 20 keys at once, and may add at most 100 in all, those removed too, because a removed key stays to check what it signed, so adding and removing could not go on without end. A key the server held would say only "the server says so", so it holds none. Passkeys (WebAuthn), in the user's own authenticator, are later (see Left)
* **The disclaimer** (`disclaimer.md`) is said wherever agreements are offered: under Agreements' heading, and in each agreement's dialog
* **Removed with the world, or with the user**: an agreement and its signatures go with their world. A user removed takes their keys and their signatures, and each agreement they signed says "Signed by someone since removed" in place of their name, so an erasure is honoured and the table still sees there was one. A member who leaves keeps theirs on the agreements of a world they played in, until the world or they are removed
* **Kept apart from the safety tools**: lines and veils, and the X-card, are never in an agreement or a signature, so what is anonymous stays anonymous
* Not in a world's archive, nor carried into a next chapter's new world: a chapter is the same world, so its agreements stay

# Decisions

1. **Who words Charming's text.** (a) Drafted now, from common examples, and reviewed offline before a server opens to strangers. (b) Held until advice. **(a)**, the user's (2026-12-08): the words are files of their own, marked as a draft here, and a change reaches everyone
2. **What shows the page again.** (a) Any change. (b) Only a change to a promise, the operator saying which. **(a)**: one rule, which cannot be got wrong, and the sections changed are marked, so a contact changed costs a reader a glance
3. **The record of reads.** (a) Each user's latest read alone, removed with them. (b) Every read. **(a)**: as little personal data as does the job, and what the operator needs, who has read the current text
4. **A scenario's suitability.** (a) A least age, a number. (b) A rating on a named scale. **(a)**: a scale needs naming and its owner's leave; the content notes already say why
5. **Where a world's least age is kept.** (a) `<id>.safety.json`, with the lines and veils. (b) The users' store. **(a)**: a server with no sign-in has a world's age too, and it is the GM's safety setting; a backup's world falls back to its scenario's, the safe side
6. **Whose keys.** (a) A key made in each browser, not exportable. (b) Passkeys. (c) A key the server keeps. **(a)** now: no new dependency on the page, the server checks ECDSA P-256 with `p256`, already in the build; (b) later; (c) never, as it proves nothing
7. **A user removed.** (a) Their signatures go, and the agreement says someone removed had signed. (b) Kept, as a record. **(a)**: an erasure is honoured, and the disclaimer says the record is not a legal one
8. **Who sees who signed.** (a) Anyone in the world. (b) Only the GM; a player sees their own signature and a count. **(b)**, the user's (2026-12-08): the first sign-in page tells players others are not shown their name, and an agreement is between each player and the GM, who countersigns

# Principles at the Table

* **The GM never asks a player for a value**: a least age is asked by the page, once, and a signature is a button
* **Sees what matters at a glance**: the world's least age is one line in Safety and above the seats; who has signed and who waits is in one list
* **Every option to hand and can override anything**: the operator replaces any of Charming's words; the GM sets the world's least age, and retires an agreement
* **Every change is stored as it is made**: reads, words, ages, agreements and signatures are each stored as sent. None is game state, so none is on the Timeline

# Language limits

* `min_age` is an attribute of the `scenario` block, a whole number from 1 to 99, checked by `charming-rpg check`, in DSL.md, the loader and the shapes together
* The rest is the server's and the page's: no game reads a least age, a read or an agreement

# Left, after this MVP

* **Passkeys** to sign with, in the user's own authenticator (WebAuthn), and a key the user brings, as Signing archives in BACKLOG.md weighs for designers
* **Asking before joining**: an invitation saying the world's least age before the code is used, which needs a look at an invitation without using it
* **Pictures and sounds which break the rules**: the example code of conduct says what may be uploaded, pictures and sounds kept to the table's lines and veils, nothing sexual, hateful or meant to shock the table has not agreed to, no picture of a real person without their leave, and nothing illegal, and the example table agreement holds its lines and veils to pictures and sounds as to words (2026-12-10). What enforces it is the GM removing a world's picture and the operator blocking or removing a user; nothing yet lets a player report a picture or sound, nor an operator see and remove one user's upload without removing the user. What a server which keeps users' uploads owes, where it runs, is for the legal review
* What the legal review asks for

# Implementation Status

The texts are drafted, in `crates/charming-rpg-server/welcome/` and `crates/charming-rpg-server/agreements/`, for the legal review.

Built:

* **The first sign-in page**, Safety and privacy, at `#welcome`: shown before anything else to one signed in who has not read it as it is now, then on to where they were going; read again from Safety and privacy beside Sign out. Its sections are Charming's words from `welcome/`, and `talk` says Discord where the server is built with it (`crates/charming-rpg-server/src/welcome.rs`, `api/welcome.rs`, `web/welcome.js`). A window opened from a page already open is not held up by it. The page asks the server whether it has been read as the page starts, so a user who stays signed in reads a change at their next sign-in or reload
* **The operator's part**, on Operator functions: each section's words, their own, the least age, Charming's example code of conduct, and a reminder that the words are not legal advice; each change among what operators did
* **Reading it recorded**: each user's latest read in the users' store (`welcome_read`), the operators' words in `welcome`, and the Read column of the users' list
* **Age**: the server's least age, asked as the page is read; a scenario's `min_age`, in DSL.md, the loader and the shapes, listed with the content, the workshop's designs and a next chapter's scenarios, and shown with their content notes in New world, the workshop and Next chapter; a world's least age in Safety, set by its GM, never below the server's, kept in `<id>.safety.json`; Discord's, where the world is linked, in Safety and in the Discord setting; and the age which counts above the seats in People
* **Agreements recorded and signed**: a world's agreements, its members' signatures and the GM's countersignatures, and each user's keys, in the users' store (`agreements`, `signatures`, `user_keys`); each signature checked as it is sent, with the `p256` crate (`crates/charming-rpg-server/src/agreements.rs`, `api/agreements.rs`); Agreements in Safety (`web/agreements.js`), with the ask to sign as a player comes in; and Your keys on the first screen (`web/keys.js`), each key made by WebCrypto, its private half not exportable and kept in the browser's IndexedDB. A user removed takes their keys and signatures, counted on each agreement; a world removed, its agreements
* **Only the GM sees who signed** (Decision 8), done 2026-12-09: `GET .../agreements` tells a player, and a world token's holder, each agreement's words, a count of signatures (`signed_count` of `member_count`) and, for a signed-in player, `you` and their own signature, and no other signer's name, id or statement, nor `unsigned`; the GM, and the user who made the world, are told all of it. The page says "You signed it, waiting for the GM. 2 of 3 signed." to a player. Tested in `tests/signin.rs` (`only_the_gm_is_told_who_signed`) and `web-tests/tests/agreements.spec.js`
* Tested in `crates/charming-rpg-storage/tests/users.rs`, `crates/charming-rpg-server/tests/signin.rs` and `tests/safety.rs`, `crates/charming-rpg-server/src/agreements.rs`, `crates/charming-rpg-dsl/tests/load.rs`, and `web-tests/tests/welcome.spec.js`, `safety.spec.js` and `agreements.spec.js`

Not built yet:

* The least age said in an invitation before it is used (see Left)
* An agreement's signatures checked again on the page, by the one reading, rather than taken from the server: each comes with its statement, its signature and its key's public half, so a client can, but the page does not yet
* Passkeys (see Left)
