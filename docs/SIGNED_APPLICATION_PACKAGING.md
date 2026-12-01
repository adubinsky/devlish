# Installing a signed Devlish application

DEVL-228 package and command proposal for review, November 30, 2026. The shipping verification primitives are documented in [Independent audit verification](INDEPENDENT_AUDIT_VERIFIER.md). The commands below describe the proposed installation interface.

## First deployment on the Mini

A release authority approves a manifest for a specific application, environment, architecture, source revision, sequence and time window. Operations provisions its public trust, release requirements and durable admission state separately on the target. The package publisher supplies the signed manifest and its artifacts. The person running a Jira task only needs the installed application command.

The initial Polaris candidate uses the existing release-manifest v1 format. Its workflow field is the application command name, `polaris`. Fixed artifact IDs select the entry program, runtime, compiler, policy, permissions, tool catalog and containment. The candidate includes the workflow and policy sources and local compilation evidence. Independently signed builder statements must be included whenever required by deployment policy. The installed runtime must match the signed runtime digest and supported target. The UI is a separate local client.

## Proposed command and storage contract

- The trusted native installer accepts `devlish-core install-application BUNDLE --deployment DEPLOYMENT`. The deployment is supplied by the operator and selects the protected installation root, trust, requirements and persistent admission state. An update explicitly selects the already installed application. Installation refuses a name collision by default.
- Use a versioned directory bundle for the first implementation. Read the signed manifest and detached signature under fixed filenames. Resolve artifacts by authenticated ASCII IDs in a flat artifact directory. Copy bounded regular files through a retained directory descriptor with no symlink traversal. Reject extra files, unsupported roles, excessive aggregate size, missing files, path separators and duplicates. Never accept a trust document, profile or admission floor from the candidate.
- Stage and verify the complete snapshot on the installation filesystem. Reuse the release verifier and the installed bootstrap's independent expectations. Before exposing an installation, durably persist its complete artifact tree and deployment metadata. Publish with atomic rename under an installation lock. Recovery must reconcile any admitted sequence with the staged release after a crash; restarting installation must never reset the floor.
- An installed command resolves its own approved name in the protected operator registry and uses the fixed verified runtime. The host creates its profile from approved role mappings and external trust. Launch must bind the application name to the signed workflow and admit through the existing session path. For Polaris the requested interface is `polaris serve`; application users cannot supply control, authority or executable paths.
- Store logs, workflow state and rollback floors outside replaceable release directories. The launch log must bind command name and signed release to session and outcome. Preserve approved response-only permissions for Polaris.

## Review and release gates

Exercise installation, interrupted installation and upgrade on the supported target. Test invalid signatures, expired or revoked releases, older sequences, wrong platform, command collisions, path and symlink substitution, policy override attempts and log write failure. Verify rejected runs emit no workflow effects. Independently verify the installed artifact digests, start the authenticated loopback service, check its health, and record a real workflow transition before reporting a successful deployment.
