answers: why does GitHub authentication work natively but fail under project_env; how may an authorized Git operation reuse the native GitHub login without shared writes; what is the bounded authentication exception to project-local CLI stores

# Native GitHub authentication is a read-only input

- Date: 2026-11-08
- Type: fact and operational constraint
- Status: accepted
- Owner: `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3.3.2` / REASONBRAID-REPAIR-1277

## Context

The project environment correctly places writable XDG configuration, caches,
state and temporary files under the repository. That isolation can hide a
pre-existing native GitHub CLI login. The configured GitHub-specific credential
backend on this host is gh. A generic OS credential-helper selection did not
supply it to the isolated push.

The publication leaf retains the actual failed transport, native credential/
login presence observations, project-default versus restored-profile comparison,
successful normal push and exact remote HEAD. No credential values were printed
or written into those records. This is an authentication-context repair, with no
change to the project environment's default storage policy.

## Decision

For an already-authorized GitHub operation in this repository, the existing
native account profile is a necessary **read-only authentication input**. Resolve
its location from the native environment before entering project_env, following
the installed `gh help environment` precedence. On this macOS host that is
GH_CONFIG_DIR, then native XDG_CONFIG_HOME/gh, then the native user's .config/gh.
Bind GH_CONFIG_DIR only for the specific command. Do not persist an absolute
profile path in project configuration or make a build/runtime depend on it.

Keep every writable CLI cache/state/temp and Cargo/Git output on the repository
volume through project_env. Authentication calls use existing login state;
never print, copy into project files, reconfigure or refresh the shared account.
Use Git's get-only credential-helper forwarding for transport: store/erase are
not forwarded. The per-command override changes no persistent Git configuration.
Disable Git/cURL/gh debug tracing; subsequent monitoring also disables the CLI
update notifier. Use read-only API calls for observation. Mutating GitHub
operations still need their own task authorization.

## Consequences

The director need not provide a token or diagnostic material when an authorized
native login already works. The explicit exception is narrow: shared account
configuration is input, project-owned writable stores remain local. A missing,
invalid or insufficient native login remains a real access blocker; this record
grants no new account scope and authorizes no operation in another repository.

For future tools, discover the current host's profile precedence from installed
first-party CLI help. Do not copy this host's paths or assume another platform's
account layout. The publication task owns the executable recipe and native
outcomes; this record keeps the cross-cutting storage/authentication boundary.
