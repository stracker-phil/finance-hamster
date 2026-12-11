# 0061. One folder per profile, switched in place

## Status

Accepted (2026-11-16). Hamster's own.
Changed 2026-11-16: the running app switches; 0060 restarted Hamster for each switch.

## Context

Hamster kept one person's data. The owner wants to keep more than one person's documents, statements and tax
years apart (a profile each, with its own name) and switch between them. All data already sat under one
folder, opened once at launch.

## Decision

- Each profile is a folder `profiles/<id>/` in the config dir with everything that was the person's: the
  database, the journal, the PDFs, the tax rule versions, the reminders told and its half of the settings.
  `profiles.json` lists the profiles (id, display name) and the active one, so the switcher shows names without
  opening a database; details about the person (a tax number) belong inside the profile.
- The app keeps what belongs to the app: the lock, the socket, the shortcuts and the app-wide settings
  (language, appearance, accent), so a switch doesn't change the look or the language.
- The first launch with profiles moved the existing data into the first profile ("My Profile", renameable).
  Only the active profile's reminders are told. In the debug build only the first profile gets the demo data.
- **The running app switches.** `AppState` holds the open profile's database behind one swappable handle; `Db`
  knows its profile folder, and a command takes the handle once and uses its database and folder together, so
  a command that started before a switch finishes in the profile it started in.
- A switch opens the new database first (migrations, journal catch-up, built-in rules, the current tax year),
  then writes `active` to `profiles.json`, and only then swaps the database, the profile half of the settings
  and the launch notices. A failure before the swap leaves the open profile as it was.
- Statements and PDFs read for the Import or Add sheet are let go; their files stay where they were dropped.
  The native PDF preview closes, the file check runs again for the new profile.
- The page gets `profile_switched`: menus and sheets close, the route goes back to Today with no history, the
  remembered tab, year and filter reset and every query is dropped and fetched again.
- `hamster profile switch` and `add --switch` ask the running app to switch in place.

- Rejected: a restart per switch (0060, 2026-11-16: write the active id, start a new Hamster with `open -n`,
  quit): the window closed and reopened, macOS brought the new process to the front, and its log no longer went
  where the first launch sent it.

## Consequences

- Switching takes as long as opening a database, without the window going away.
- Profiles separate data, they don't lock it: anyone who can open the app can open every profile.
- Background work reads the open profile each time it runs; a file check that finishes after a switch is
  dropped instead of reporting about the other profile. The old database closes when the last command holding
  it finishes.
- Reminders of other profiles wait until that profile is opened.
