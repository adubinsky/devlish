# Try a Devlish statement

The local REPL compiles a block of Devlish when you enter a blank line. Use it to check a calculation with sample values. Use the admitted runtime for application work.

```bash
./bin/devlish repl
```

Enter these lines, then press Enter on a blank line.

```devlish
Set hours to 8
Set rate to 25
Multiply hours by rate and save as wages
Show wages
```

The result is 200. Keep statements that depend on each other in one block. Use `clear` to discard the current block, `help` for commands and `quit` to leave the REPL.

## Check a procedure without running it

```bash
./bin/devlish validate main.dvl
./bin/devlish compile main.dvl --target bytecode
```

For an existing procedure, check the [upgrade guide](UPGRADING.md) before compiling its dependencies. See the [application guide](APPLICATION.md) for the separate model prompt.
