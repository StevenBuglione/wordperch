# Sign-in wall covers

The sign-in and TV pairing screens draw a wall of covers. Images here are built into the app, so the wall
shows at once, with no request to the server.

This folder is git-ignored except for this file: covers are the publishers' artwork and name what is in
your library, so they stay out of the repository and out of builds made for anyone else. Fill it for
your own builds from your server's sign-in wall:

    python3 -I tools/dev/wall.py http://127.0.0.1:18790

Without images here, the app asks the server for its wall (`/api/v2/showcase`) and shows it once every
cover has loaded.
