@AGENTS.md

## Cleaning up

- At the end of each phase, delete the clones, databases and temporary files created for it. First confirm that a clone has no commit or change that exists only there.
- Report the size of the build files (`target`), and run `cargo clean` when they are over 10 GB.
- Never leave test servers or processes running. Stop only the ones you started.
