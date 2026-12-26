# Security

**Status:** built, 2026-12-26. How to tell of a file that makes Urtext do what it should not.

Urtext reads files nobody vouches for. A file that makes it read or write memory it should not, panic, hang, or take far
more memory than the file could fill is a security bug.

Tell it in private: on GitHub, **Security**, then **Report a vulnerability**. Say which reader, what it did, and how to
make such a file; attach no game's file and no key. The latest commit on `main` is what is fixed.
