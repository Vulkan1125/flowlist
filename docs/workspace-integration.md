# Flowlist Workspace integration contract

_Integration contract for the opt-in shared team task mode and external business-system connectors._

## Boundaries

- **Flowlist owns tasks, projects, reminders and task activity.** Personal Flowlist stays local-first and unchanged.
- **External systems own users, roles, permissions, business records, approvals and audit.**
- **No direct database coupling.** External clients talk to the Flowlist Workspace over HTTP; the personal mobile-sync server and personal library are never exposed to integration tokens.
- **Opt-in isolation:** Workspace is a separate mode/server command with its own scoped tokens and allowed projects. Ordinary users who do not configure Workspace see no new UI, reminders, filters or required fields, and their task JSON omits the collaboration fields entirely.
- **Completing a Flowlist task never performs an external business action such as approving a bill.** Approval stays in the external system through its own controls.

## Core data model (implemented in `flowlist-core`)

Collaboration metadata is optional on a task and omitted from serialized JSON when absent:

```json
{
  "assignee": { "provider": "acme", "id": "42", "name": "Reviewer" },
  "created_by": { "provider": "acme", "id": "7", "name": "Submitter" },
  "updated_by": { "provider": "acme", "id": "42", "name": "Reviewer" },
  "external_ref": {
    "provider": "acme",
    "workspace_id": "external-hub-1",
    "company_id": 1,
    "entity_type": "approval",
    "entity_id": "123",
    "url": "https://example.test/review/123",
    "summary": "Review purchase bill"
  }
}
```

- **Actor:** stable `provider + id`, with a display name snapshot. External directory user ids are canonical; email is never the join key and passwords are never shared.
- **Assignee:** one assignee or `null` (unassigned). Multiple assignees/watchers are deferred.
- **External reference:** unique on `(provider, workspace_id, company_id, entity_type, entity_id)` across the library. Creating or updating a task with a duplicate reference is rejected. `entity_id` accepts a JSON string or number and is stored as a string.
- **Claim:** `ClaimTask { id, actor }` is atomic — an unassigned open task is assigned to the actor; a task assigned to another actor is rejected. Re-claiming by the same actor is idempotent.
- **Sensitive data:** keep bill amounts and other financial details out of the Flowlist task by default; the external system enforces permissions when opening the linked record. `summary` must be safe for any workspace member who can see the task.
- **Task duplication/repeats:** duplicating a task clears collaboration metadata; a spawned repeat retains assignee/creator but never copies `external_ref`.

## Identity and authorization

- **The external identity provider is the authority.** Users sign in upstream; the client maps the stable user id to a Flowlist `Actor { provider: "acme", id, name }`.
- **v1 server-to-server auth:** scoped Workspace service token in `Authorization: Bearer …`; the authenticated hub passes the acting user using `X-Flowlist-Actor` (actor id), optional `X-Flowlist-Actor-Name` (percent-encoded display name) and optional `X-Flowlist-Actor-Provider` (default `external`). Mutations may also pass `actor` in the JSON body. These are trusted only together with a valid service token and only on the Workspace API.
- **Managed workspace config (`workspace.json`):** created only by explicit `flowlist workspace init` commands beside a dedicated workspace library. It stores mapped members (`provider + actor id`, role `owner|admin|member`, status), hashed service tokens (only a SHA-256 hash and display hint are stored; the secret is shown once), and webhook endpoints/secrets. The file is private (`0600` on Unix) and workspace commands create it only on request; normal personal libraries never gain it.
- **Members:** in managed mode every acting/assigned/created-by actor must be an active workspace member. Add/remove mappings with `flowlist workspace member add|remove|list`; removed actors are rejected with `403 actor_not_member`.
- **Local actor (`me`):** `flowlist workspace me <ACTOR>` selects this device's active member for “Assigned to me”, CLI/MCP actor attribution and claim actions; `workspace me --clear` clears it. The global `--actor` flag / `FLOWLIST_ACTOR` and MCP `actor` argument override it per command/tool call. Personal libraries with no config and no `--actor` remain unchanged.
- **Scoped tokens:** `tasks.read`, `tasks.create`, `tasks.update`, `comments.create`, `webhooks.manage`. Each token has its own project allow-list; a missing scope returns `403 insufficient_scope`. Token create/list/revoke never prints a stored secret, and revocation takes effect on the next request because the config is re-read per request. The earlier single-token `--token --project` mode remains for quick local setups and grants all task/comment scopes for its explicit project allow-list.
- **No personal data routes:** snapshots, undo/redo, personal projects, Inbox tasks, vault contents and file endpoints are never exposed.
- **External permission check:** the client checks its own role rules before creating, returning, claiming or showing linked tasks. Flowlist stores the actor and records who updated/claimed/completed it.
- **Signed identity handoff (implemented):** the identity authority signs a short-lived token with the workspace's private handoff key (`flowlist workspace handoff-key [--rotate]`, stored as `handoff_secret` in `workspace.json` and never shown by `workspace show`). Format: `flwh_<base64url-nopad(payload-json)>.<lowercase-hex-hmac-sha256>`, where the HMAC is over the encoded payload bytes. Payload claims: `workspace_id`, `provider`, `actor_id`, optional `actor_name`, `issued_at` and `expires_at` (Unix seconds). `flowlist workspace handoff-token <ACTOR> --ttl 15m` is a local admin helper that issues the same format. `flowlist workspace link <TOKEN|URL>` verifies the signature, workspace id, expiry and active membership, then installs the member as `me` until `expires_at`; manual `workspace me` has no expiry. Handoff keys can be rotated, invalidating older tokens; OIDC remains a later replacement.
- **Handoff deep links:** `flowlist://link?token=<TOKEN>` (or the token output by `handoff-token`) is accepted by the desktop app, which verifies and saves the linked actor immediately.

## Phase 1a REST API (implemented on the separate Workspace server, default port 3031)

Run the opt-in server against a dedicated shared library directory (never the
personal mobile-sync server). Managed mode keeps members, hashed tokens and
webhooks in `workspace.json` and re-reads it for every request:

```sh
flowlist --data-dir /path/to/workspace-library workspace init --name "Accounts Team"
flowlist --data-dir /path/to/workspace-library workspace member add 42 --name Reviewer --role admin
flowlist --data-dir /path/to/workspace-library workspace token create \
  --name "Directory Hub" --project "Folder / Shared project" \
  --scope tasks.read --scope tasks.create --scope tasks.update \
  --scope comments.create --scope webhooks.manage
flowlist --data-dir /path/to/workspace-library workspace webhook add \
  https://hub.example/api/flowlist/webhook --event task.created --event task.completed
flowlist --data-dir /path/to/workspace-library workspace serve --port 3031
```

`flowlist workspace show|member|token|webhook|deliveries` inspect or manage the
config and delivery diagnostics; `--json` returns machine-readable output.
Quick single-token mode still works without a config file:

```sh
flowlist --data-dir /path/to/workspace-library workspace serve \
  --port 3031 --token "$FLOWLIST_WORKSPACE_TOKEN" \
  --project "Folder / Shared project"
```

In both modes the token is limited to its project allow-list; personal
projects and Inbox tasks are not visible or writable, and the existing
`flowlist serve` personal sync endpoints are not part of this server.

All endpoints return JSON and require the scoped service token unless noted. Errors use:

```json
{ "error": { "code": "invalid_request", "message": "…", "retryable": false } }
```

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/api/v1/info` | Server version, workspace name; no personal data |
| `POST` | `/api/v1/tasks` | Create a task; idempotent when `external_ref` matches an existing task (returns existing task with 200 and `created: false`; new task returns 201 with `created: true` and `{ "task": … }`) |
| `GET` | `/api/v1/tasks` | Filter by `assignee=me` (needs actor header), `assignee=unassigned`/`none`, `assignee=<actor-id>` (optional `provider`), or external-reference fields (`provider`, `workspace_id`, `company_id`, `entity_type`, `entity_id`); returns `{ "tasks": […], "count": n }` |
| `GET` | `/api/v1/tasks/:id` | Read one task JSON (same shape as CLI JSON plus collaboration fields) |
| `PATCH` | `/api/v1/tasks/:id` | Update title, notes, assignee, priority, dates, or `completed`; sets `updated_by` |
| `POST` | `/api/v1/tasks/:id/claim` | Atomically assign an unassigned task to the authenticated actor |
| `POST` | `/api/v1/tasks/:id/comments` | Append an actor-attributed comment/activity entry (v1 stores a timestamped annotation prefixed with the actor display name) |
| `POST` | `/api/v1/webhooks/ping` | Queue a signed `webhook.ping` to every active endpoint subscribed to it (requires `webhooks.manage` and managed config) |

- **`POST /api/v1/tasks` minimum body:** `title` and `project` (id/short id/name/path in the token's allowlist); optional `notes`, `assignee`, `created_by`, `actor`, `external_ref`, `priority`, `due`, `defer`, `planned`, `estimate_min`, `flagged`.
- **Single-task responses:** create/retry/read/update/claim/comments return `{ "task": …, "links": { "flowlist": "flowlist://task/<id>", "workspace": "/tasks/<id>", "external": "…" } }` (`external` is present when `external_ref.url` is set); list returns `{ "tasks": […], "count": n }`.
- **Errors:** `401 unauthorized` for a missing/revoked/wrong token; `403 insufficient_scope`, `actor_not_member` or `project_not_allowed`; `404 not_found`; `409 conflict` for invalid updates or a trashed linked task; `400` for malformed JSON/requests/dates. Workspace lookup errors are retryable only for 5xx/429.
- **Assignment:** `assignee: null` means unassigned. `PATCH` with `assignee: null` clears it. `PATCH` cannot move a task to another project and accepts `completed` to close it.
- **Events:** `task.created`, `task.updated`, `task.completed`, `task.reassigned`, `task.claimed`, `comment.created`, `webhook.ping`.

## Webhooks (implemented in managed config mode)

- Outgoing POST with JSON envelope `{ "id": "delivery-id", "event": "task.completed", "created_at": "…", "workspace": { "id": "…", "name": "…" }, "data": { "task": …, "links": … } }`; comments also include `data.comment` when applicable.
- Headers: `X-Flowlist-Event`, `X-Flowlist-Delivery`, `X-Flowlist-Attempt`, and `X-Flowlist-Signature: sha256=<hex>` over the raw body using the endpoint's HMAC-SHA256 secret.
- Each endpoint subscribes to selected events (default all) and optionally to selected shared projects (empty means all). `flowlist workspace webhook add` prints the signing secret once; the config stores it in the private file and list/show output never reveals it.
- Retries use exponential backoff (1s, 2s, 4s, 8s, 16s, 32s; up to 6 attempts) for transport errors, `429` and `5xx`; other `4xx` responses fail immediately. Consumers dedupe by `X-Flowlist-Delivery` / envelope `id`.
- Delivery state and payloads are retained in `workspace-deliveries.json` (bounded log) and exposed without payloads through `flowlist workspace deliveries [--failed] [--limit N]`. Pending deliveries resume after a server restart using current endpoint secrets; removed endpoints fail their pending deliveries.

## Flowlist CLI, MCP and desktop clients

- **CLI:** `add`/`edit` accept `--assignee` and `--external-ref` (plus URL/summary); `edit` clears with `none`. `claim ID... [--filter EXPR]` runs atomic `ClaimTask`; `list --assignee me|unassigned|<actor>` filters task groups. `show` prints workspace fields when set. The local actor supplies `created_by`/`updated_by` automatically without adding fields to personal tasks.
- **MCP:** `capture`/`add_task` and `update_task` accept `assignee`, `external_ref`, `created_by` (add) and `actor`; `list_tasks` accepts `assignee` and `actor`; `claim_task` claims as the current actor. Actor fields accept an actor object, `provider:id`, an active member id, or `me`; managed configs enforce active membership.
- **Desktop:** when `workspace.json` exists with an active local actor (`workspace me` or a valid signed `workspace link`), the sidebar shows a compact **Workspace** section with **Assigned to me** and **Unassigned** views. They list open tasks in shared projects (token/webhook project allow-lists) matching the actor or with no assignee. The task inspector shows the assignee, created/updated-by attribution, a **Claim** action for unassigned tasks and an **Open link** button when `external_ref.url` is present. The section is absent for ordinary personal libraries and no new controls appear without Workspace metadata. Expired handoff links stop resolving until re-linked or linked manually.
- **Android:** collaboration metadata DTOs (`assignee`, `created_by`, `updated_by`, `external_ref`) pass through local/network snapshots so editing a task on Android preserves Workspace fields; full Android workspace filters/UI follow with the team-sync work.

## Deep links

- `flowlist://task/<id>` opens the task in Flowlist desktop/Android. The macOS app bundle registers the `flowlist` URL scheme (packaging script), the GUI handles incoming task URLs, and Android's manifest accepts `flowlist://task/<id>` and opens the task detail when the library is loaded. `workspace` responses include the link beside the task.
- Workspace web links use `/tasks/<id>`; external systems link directly to their own review screens.
- Links carry identity only; they never encode amounts or permission-gated data.

## Acceptance checks for the first slice

1. Submit a bill in an external system → exactly one Flowlist task with `external_ref` appears, assigned or unassigned.
2. Retrying the same request returns the same task; no duplicates.
3. An eligible checker can see/claim an unassigned approval task; an ineligible user cannot.
4. `assignee=me` returns only the authenticated actor's tasks.
5. Approve/reject in the external system closes the linked Flowlist task with a comment; ticking the task in Flowlist changes nothing in external accounting.
6. A completely personal Flowlist library has no collaboration fields in `data.json`, no new UI, and no dependency on the Workspace server.
