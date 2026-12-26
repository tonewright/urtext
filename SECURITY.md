# Security

Urtext reads files from sources it cannot trust. It is a security bug if a file makes it panic, hang, read or write
memory it should not, or use far more memory than the file could need.

Report it in private on GitHub: **Security**, then **Report a vulnerability**. Say which reader, what it did and how to
make such a file. Do not attach a game's file or a key. Fixes are made on the latest commit of `main`.
