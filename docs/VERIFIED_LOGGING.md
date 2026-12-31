# Logging for admitted skill runs

A verified session can return success only after the following checks.

1. PolicyLog creates an exclusive file and syncs the start record. On Unix it also syncs the parent directory. The start binds the session, release, skill binding when present, program, runtime and input.
2. PolicyHost increments the attempt count before policy evaluation. Each dispatch requires a persisted allow decision. On Unix the recorder checks the file identity, permissions, link count and length, syncs each record and reads the bytes back. Any failure leaves the writer poisoned.
3. A failed outcome write blocks further effects. The VM cannot catch a recorder error. GovernedRun rejects a poisoned host before reporting completion.
4. VerifiedSession compares the independent attempt and decision counts. It reopens the log and checks the complete chain, session context, terminal hash, success and pause state before setting SessionRecord. An incomplete or inconsistent run cannot publish a successful result.

A failed run ends without stopping the service. If an outcome write fails after an external effect, the effect may have occurred. Reconcile the session before retrying. The checks assume a trusted runtime, kernel and storage that honors sync. They do not guarantee retention after completion or protect against a privileged attacker.

Run the governed_run and verified_run integration tests and the policy_log unit tests with Cargo in crates/devlish_core. Tests inject errors at successive record boundaries, remove records from an admitted checklist log, alter its identity and replace the log file. These are executable checks of the invariant, not a formal verification of the compiler or operating system.
