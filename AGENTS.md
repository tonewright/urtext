Read [CLAUDE.md](CLAUDE.md): it is the guide for every agent.

## Numbers in code

**No magic numbers.** If a reader cannot tell what a number means from its line, give it a named constant. If it is used
once and a name would say no more than a few words, put a short comment beside it instead.

- **Needs one:** a limit, a threshold, a buffer's size, a tuned value, and a format's offset, size, mask, flag or version.
  The comment on a value that somebody chose says why that value.
- **Needs none:** 0 and 1, a half or a double, bits in a byte, a type's size beside that type, a number that a variable, a
  field or an error already names, and test data.
- A number that must be the same in two places is one constant.
