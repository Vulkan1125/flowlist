# Flowlist Workspace integration contract

_Phase 0 contract for the shared team task mode and the InsightBooks connector._

## Boundaries

- **Flowlist owns tasks, projects, reminders and task activity.** Personal Flowlist stays local-first and unchanged.
- **InsightBooks owns users, roles, permissions, accounting, approvals and audit.**
- **No direct database coupling.** InsightBooks talks to the Flowlist Workspace over HTTP; the personal mobile-sync server and personal library are never exposed to integration tokens.
- **Opt-in isolation:** Workspace is a separate mode/server command with its own scoped tokens and allowed projects. Ordinary users who do not configure Workspace see no new UI, reminders, filters or required fields, and their task JSON omits the collaboration fields entirely.
- **Completing a Flowlist task never approves a bill.** Approval happens only in InsightBooks through its maker–checker flow.

## Core data model (implemented in `flowlist-core`)

Collaboration metadata is optional on a task and omitted from serialized JSON when absent:

```json
{
  "assignee": { "provider": "insightbooks", "id": "42", "name": "Reviewer" },
  "created_by": { "provider": "insightbooks", "id": "7", "name": "Submitter" },
  "updated_by": { "provider": "insightbooks", "id": "42", "name": "Reviewer" },
  "external_ref": {
    "provider": "insightbooks",
    "workspace_id": "ib-hub-1",
    "company_id": 1,
    "entity_type": "approval",
    "entity_id": "123",
    "url": "http://hub/my-entries/vouchers?review=123",
    "summary": "Review purchase bill"
  }
}
```

- **Actor:** stable `provider + id`, with a display name snapshot. InsightBooks user ids are canonical; email is never the join key and passwords are never shared.
- **Assignee:** one assignee or `null` (unassigned). Multiple assignees/watchers are deferred.
- **External reference:** unique on `(provider, workspace_id, company_id, entity_type, entity_id)` across the library. Creating or updating a task with a duplicate reference is rejected. `entity_id` accepts a JSON string or number and is stored as a string.
- **Claim:** `ClaimTask { id, actor }` is atomic — an unassigned open task is assigned to the actor; a task assigned to another actor is rejected. Re-claiming by the same actor is idempotent.
- **Sensitive data:** keep bill amounts and other financial details out of the Flowlist task by default; InsightBooks enforces permissions when opening the linked record. `summary` must be safe for any workspace member who can see the task.
- **Task duplication/repeats:** duplicating a task clears collaboration metadata; a spawned repeat retains assignee/creator but never copies `external_ref`.

## Identity and authorization

- **InsightBooks hub is the identity authority.** Users sign in to the hub; the hub maps its stable user id to a Flowlist `Actor { provider: "insightbooks", id, name }`.
- **v1 server-to-server auth:** scoped Workspace service token in `Authorization: Bearer …`; the authenticated hub passes the acting user using `X-Flowlist-Actor` (actor id), optional `X-Flowlist-Actor-Name` (percent-encoded display name) and optional `X-Flowlist-Actor-Provider` (default `insightbooks`). Mutations may also pass `actor` in the JSON body. These are trusted only together with a valid service token and only on the Workspace API.
- **Current scopes:** each server token can read/write only the listed allow-listed projects; `tasks.create`, `tasks.update`, `comments.create` are available through the endpoints below. No snapshot, undo/redo, personal library or file endpoints are exposed. Per-scope token management (`webhooks.manage`/token admin UI) and persistent workspace/member records are next.
- **InsightBooks permission check:** the hub checks `entries.approve`/role rules before creating, returning, claiming or showing approval-linked tasks. Flowlist stores the actor and records who updated/claimed/completed it.
- **Later:** standard OIDC/“Sign in with InsightBooks” for Flowlist desktop/Android workspace members; lightweight signed handoff comes before full OIDC.

## Phase 1a REST API (implemented on the separate Workspace server, default port 3031)

Run the opt-in server against a dedicated shared library directory (never the
personal mobile-sync server):

```sh
flowlist --data-dir /path/to/workspace-library workspace serve \
  --port 3031 --token "$FLOWLIST_WORKSPACE_TOKEN" \
  --project "Folder / Shared project"
```

The token is limited to the listed `--project` allow-lists; personal projects
and Inbox tasks are not visible or writable, and the existing `flowlist serve`
personal sync endpoints are not part of this server.

All endpoints return JSON and require the scoped service token unless noted. Errors use:

```json
{ "error": { "code": "invalid_request", "message": "…", "retryable": false } }
```

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/api/v1/info` | Server version, workspace name; no personal data |
| `POST` | `/api/v1/tasks` | Create a task; idempotent when `external_ref` matches an existing task (returns existing task with 200 and `created: false`; new task returns 201 with `created: true` and `{ "task": … }`) |
| `GET` | `/api/v1/tasks` | Filter by `assignee=me` (needs actor header), `assignee=<actor-id>` (optional `provider`), or external-reference fields (`provider`, `workspace_id`, `company_id`, `entity_type`, `entity_id`); returns `{ "tasks": […], "count": n }` |
| `GET` | `/api/v1/tasks/:id` | Read one task JSON (same shape as CLI JSON plus collaboration fields) |
| `PATCH` | `/api/v1/tasks/:id` | Update title, notes, assignee, priority, dates, or `completed`; sets `updated_by` |
| `POST` | `/api/v1/tasks/:id/claim` | Atomically assign an unassigned task to the authenticated actor |
| `POST` | `/api/v1/tasks/:id/comments` | Append an actor-attributed comment/activity entry (v1 stores a timestamped annotation prefixed with the actor display name) |

- **`POST /api/v1/tasks` minimum body:** `title` and `project` (id/short id/name/path in the allowlist); optional `notes`, `assignee`, `created_by`, `actor`, `external_ref`, `priority`, `due`, `defer`, `planned`, `estimate_min`, `flagged`.
- **Mutation responses:** `PATCH`, `claim` and `comments` return `{ "task": … }`; `PATCH` cannot move a task to another project and accepts `completed` to close it. `GET /api/v1/tasks/:id` also returns `{ "task": … }`.
- **Assignment:** `assignee: null` means unassigned. `PATCH` with `assignee: null` clears it.
- **Events:** `task.created`, `task.updated`, `task.completed`, `task.reassigned`, `task.claimed`, `comment.created`, `webhook.ping`.

## Webhooks (planned)

- Outgoing POST with JSON envelope `{ "id": "delivery-id", "event": "task.completed", "created_at": "…", "data": { … } }`.
- Headers: `X-Flowlist-Event`, `X-Flowlist-Delivery`, `X-Flowlist-Signature: sha256=<hex>` over the raw body using the webhook secret.
- Retry with exponential backoff; consumers dedupe by delivery id; replay/delivery status is retained for diagnostics.

## Deep links

- `flowlist://task/<id>` opens the task in Flowlist desktop/Android.
- Workspace web links use `/tasks/<id>`; InsightBooks links directly to its own review screen for approvals.
- Links carry identity only; they never encode amounts or permission-gated data.

## Acceptance checks for the first slice

1. Submit an InsightBooks bill → exactly one Flowlist task with `external_ref` appears, assigned or unassigned.
2. Retrying the same request returns the same task; no duplicates.
3. An eligible checker can see/claim an unassigned approval task; an ineligible user cannot.
4. `assignee=me` returns only the authenticated actor's tasks.
5. Approve/reject in InsightBooks closes the linked Flowlist task with a comment; ticking the task in Flowlist changes nothing in accounting.
6. A completely personal Flowlist library has no collaboration fields in `data.json`, no new UI, and no dependency on the Workspace server.
