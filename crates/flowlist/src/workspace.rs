//! Opt-in Flowlist Workspace server for scoped external integrations.
//!
//! This is deliberately separate from the personal mobile-sync server. It
//! serves only tasks in explicitly allow-listed shared projects, requires a
//! scoped bearer token, and never exposes snapshots, undo/redo or personal
//! libraries. A normal Flowlist user who never runs this command is unaffected.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use flowlist_core::command::{Command, NewTask, TaskPatch};
use flowlist_core::db::Db;
use flowlist_core::ids::ProjectId;
use flowlist_core::model::{Actor, ExternalRef, Priority, Task};
use flowlist_core::parse::{parse_stamp, with_default_time};
use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
use flowlist_core::time::now;
use serde::Deserialize;
use serde_json::{Value, json};

pub const DEFAULT_PORT: u16 = 3031;
pub const DEFAULT_BIND: &str = "0.0.0.0";
const MAX_BODY: usize = 256 * 1024;

#[derive(Clone, Debug)]
pub struct Options {
    pub port: u16,
    pub bind: String,
    pub token: String,
    /// Project ids, short ids, names or `Folder / Project` paths this token
    /// may access. At least one is required.
    pub projects: Vec<String>,
    pub workspace_name: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            bind: DEFAULT_BIND.to_string(),
            token: String::new(),
            projects: Vec::new(),
            workspace_name: "Flowlist Workspace".to_string(),
        }
    }
}

pub struct Running {
    pub port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    pub fn addr(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }

    pub fn wait(&self) {
        while !self.stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(250));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Shared {
    paths: DataPaths,
    token: String,
    allowed_projects: BTreeSet<ProjectId>,
    workspace_name: String,
}

pub fn start(paths: &DataPaths, options: Options) -> Result<Running> {
    if options.token.trim().is_empty() {
        bail!("a workspace service token is required (use --token or FLOWLIST_WORKSPACE_TOKEN)");
    }
    if options.projects.is_empty() {
        bail!("at least one --project allowlist entry is required");
    }
    paths.ensure()?;
    let store = Store::open(paths.clone()).context("opening the workspace library")?;
    let mut allowed_projects = BTreeSet::new();
    for spec in &options.projects {
        allowed_projects.insert(resolve_project_spec(store.db(), spec)?);
    }
    let listener = TcpListener::bind((options.bind.as_str(), options.port))
        .with_context(|| format!("binding {}:{}", options.bind, options.port))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let shared = Arc::new(Shared {
        paths: paths.clone(),
        token: options.token,
        allowed_projects,
        workspace_name: options.workspace_name,
    });
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let thread_shared = shared.clone();
    let thread = thread::Builder::new()
        .name("flowlist-workspace".to_string())
        .spawn(move || accept_loop(listener, thread_shared, thread_stop))
        .context("starting the workspace server thread")?;
    Ok(Running {
        port,
        stop,
        thread: Some(thread),
    })
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>, stop: Arc<AtomicBool>) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _peer)) => {
                let shared = shared.clone();
                thread::spawn(move || {
                    let _ = handle(stream, shared);
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => thread::sleep(Duration::from_millis(250)),
        }
    }
}

fn resolve_project_spec(db: &Db, spec: &str) -> Result<ProjectId> {
    let clean = spec.trim();
    if clean.is_empty() {
        bail!("project allowlist entry cannot be empty");
    }
    if let Ok(id) = db.resolve_project(clean) {
        return Ok(id);
    }
    let matches: Vec<ProjectId> = db
        .projects
        .values()
        .filter(|project| {
            project.name.eq_ignore_ascii_case(clean)
                || db.project_path(&project.id).eq_ignore_ascii_case(clean)
        })
        .map(|project| project.id.clone())
        .collect();
    match matches.len() {
        0 => bail!("workspace project not found: {clean}"),
        1 => Ok(matches.into_iter().next().expect("one match")),
        n => bail!("workspace project “{clean}” is ambiguous ({n} matches)"),
    }
}

// ---------------------------------------------------------------------------
// HTTP

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn query(&self, key: &str) -> Option<String> {
        let query = self.path.split_once('?')?.1;
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            if percent_decode(name) == key {
                return Some(percent_decode(value));
            }
        }
        None
    }

    fn json(&self) -> std::result::Result<Value, Response> {
        serde_json::from_slice(&self.body)
            .map_err(|error| Response::error(400, "invalid_json", format!("invalid JSON: {error}")))
    }
}

struct Response {
    status: u16,
    content_type: String,
    body: Vec<u8>,
}

impl Response {
    fn json(status: u16, value: Value) -> Self {
        Self {
            status,
            content_type: "application/json".to_string(),
            body: serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec()),
        }
    }

    fn text(status: u16, text: impl Into<String>) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8".to_string(),
            body: text.into().into_bytes(),
        }
    }

    fn error(status: u16, code: &str, message: impl Into<String>) -> Self {
        let retryable = status >= 500 || status == 429;
        Self::json(
            status,
            json!({
                "error": {
                    "code": code,
                    "message": message.into(),
                    "retryable": retryable,
                }
            }),
        )
    }
}

fn handle(mut stream: TcpStream, shared: Arc<Shared>) -> Result<()> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let Some(request) = read_request(&mut stream)? else {
        return Ok(());
    };
    let response = route(&request, &shared);
    write_response(&mut stream, response)?;
    Ok(())
}

fn read_request(stream: &mut TcpStream) -> Result<Option<Request>> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        match stream.read(&mut chunk) {
            Ok(0) => return Ok(None),
            Ok(read) => {
                buffer.extend_from_slice(&chunk[..read]);
                if let Some(position) = find_bytes(&buffer, b"\r\n\r\n") {
                    break position;
                }
                if buffer.len() > 64 * 1024 {
                    return Ok(None);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let Some(request_line) = lines.next() else {
        return Ok(None);
    };
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut headers = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_string(), value.trim().to_string()));
        }
    }
    let length = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0);
    if length > MAX_BODY {
        return Ok(None);
    }
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => body.extend_from_slice(&chunk[..read]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    }
    body.truncate(length);
    Ok(Some(Request {
        method,
        path,
        headers,
        body,
    }))
}

fn write_response(stream: &mut TcpStream, response: Response) -> Result<()> {
    let reason = match response.status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        _ => "Server Error",
    };
    let head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()?;
    Ok(())
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                if let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                    out.push(high * 16 + low);
                    index += 3;
                    continue;
                }
                out.push(b'%');
                index += 1;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn token_matches(expected: &str, actual: &str) -> bool {
    let left = expected.as_bytes();
    let right = actual.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right) {
        diff |= a ^ b;
    }
    diff == 0
}

fn authorize(request: &Request, shared: &Shared) -> std::result::Result<(), Response> {
    let header = request.header("authorization").unwrap_or("");
    let token = header
        .strip_prefix("Bearer ")
        .or_else(|| header.strip_prefix("bearer "))
        .map(str::trim)
        .unwrap_or("");
    if token.is_empty() || !token_matches(&shared.token, token) {
        return Err(Response::error(
            401,
            "unauthorized",
            "a valid workspace service token is required",
        ));
    }
    Ok(())
}

fn actor_from_request(
    request: &Request,
    body_actor: Option<Actor>,
) -> std::result::Result<Actor, Response> {
    let actor = if let Some(actor) = body_actor {
        actor
    } else {
        let Some(id) = request
            .header("x-flowlist-actor")
            .map(str::trim)
            .filter(|id| !id.is_empty())
        else {
            return Err(Response::error(
                400,
                "missing_actor",
                "X-Flowlist-Actor or an actor object in the request body is required",
            ));
        };
        let name = request
            .header("x-flowlist-actor-name")
            .map(percent_decode)
            .unwrap_or_default();
        let provider = request
            .header("x-flowlist-actor-provider")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("insightbooks");
        Actor::new(provider, percent_decode(id), name)
    };
    actor
        .validate()
        .map_err(|error| Response::error(400, "invalid_actor", error.to_string()))?;
    Ok(actor)
}

fn allowed_task(db: &Db, shared: &Shared, task: &Task) -> bool {
    db.effective_project(&task.id)
        .is_some_and(|id| shared.allowed_projects.contains(&id))
}

fn resolve_task(db: &Db, spec: &str) -> std::result::Result<flowlist_core::ids::TaskId, Response> {
    db.resolve_task(spec).map_err(|error| match error {
        flowlist_core::Error::NotFound { .. } => {
            Response::error(404, "not_found", format!("task not found: {spec}"))
        }
        other => Response::error(400, "invalid_task", other.to_string()),
    })
}

fn response_for_core_error(error: flowlist_core::Error) -> Response {
    let status = match &error {
        flowlist_core::Error::NotFound { .. } => 404,
        flowlist_core::Error::Ambiguous { .. } => 400,
        flowlist_core::Error::Invalid(_) => 409,
        _ => 500,
    };
    let code = match status {
        404 => "not_found",
        400 => "invalid_request",
        409 => "conflict",
        _ => "server_error",
    };
    Response::error(status, code, error.to_string())
}

fn route(request: &Request, shared: &Shared) -> Response {
    if request.method == "OPTIONS" {
        return Response::text(204, "");
    }
    if request.method == "GET" && request.path == "/" {
        return Response::text(
            200,
            "Flowlist Workspace server. Integration API is under /api/v1.\n",
        );
    }
    if let Err(response) = authorize(request, shared) {
        return response;
    }
    let path = request.path.split('?').next().unwrap_or("/");
    match (request.method.as_str(), path) {
        ("GET", "/api/v1/info") => {
            let store = match Store::open(shared.paths.clone()) {
                Ok(store) => store,
                Err(error) => return Response::error(500, "library_error", error.to_string()),
            };
            Response::json(
                200,
                json!({
                    "name": shared.workspace_name,
                    "product": "Flowlist Workspace",
                    "version": env!("CARGO_PKG_VERSION"),
                    "projects": shared.allowed_projects.iter().map(ToString::to_string).collect::<Vec<_>>(),
                }),
            )
        }
        ("POST", "/api/v1/tasks") => create_task(request, shared),
        ("GET", "/api/v1/tasks") => list_tasks(request, shared),
        ("PATCH", path)
            if path.starts_with("/api/v1/tasks/")
                && !path["/api/v1/tasks/".len()..].contains('/') =>
        {
            update_task(request, shared)
        }
        ("GET", path)
            if path.starts_with("/api/v1/tasks/")
                && !path["/api/v1/tasks/".len()..].contains('/') =>
        {
            get_task(request, shared)
        }
        ("POST", path) if path.ends_with("/claim") => claim_task(request, shared),
        ("POST", path) if path.ends_with("/comments") => comment_task(request, shared),
        _ => Response::error(404, "not_found", "unknown workspace endpoint"),
    }
}

#[derive(Deserialize)]
struct CreateTaskBody {
    title: String,
    #[serde(default)]
    notes: String,
    project: String,
    #[serde(default)]
    assignee: Option<Actor>,
    #[serde(default)]
    created_by: Option<Actor>,
    #[serde(default)]
    actor: Option<Actor>,
    #[serde(default)]
    external_ref: Option<ExternalRef>,
    #[serde(default)]
    priority: Option<String>,
    #[serde(default)]
    due: Option<String>,
    #[serde(default)]
    defer: Option<String>,
    #[serde(default)]
    planned: Option<String>,
    #[serde(default)]
    estimate_min: Option<u32>,
    #[serde(default)]
    flagged: bool,
}

fn parse_priority(value: &str) -> std::result::Result<Priority, Response> {
    let clean = value.trim().to_lowercase();
    Priority::from_slug(&clean)
        .or_else(|| {
            Priority::ALL
                .into_iter()
                .find(|priority| priority.label().eq_ignore_ascii_case(value.trim()))
        })
        .ok_or_else(|| {
            Response::error(
                400,
                "invalid_priority",
                "priority must be low, medium or high",
            )
        })
}

fn create_task(request: &Request, shared: &Shared) -> Response {
    let body = match request.json() {
        Ok(Value::Object(object)) => object,
        Ok(_) => return Response::error(400, "invalid_request", "expected a JSON object"),
        Err(response) => return response,
    };
    let body: CreateTaskBody = match serde_json::from_value(Value::Object(body)) {
        Ok(value) => value,
        Err(error) => {
            return Response::error(
                400,
                "invalid_request",
                format!("invalid task body: {error}"),
            );
        }
    };
    let actor = match actor_from_request(request, body.actor) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let mut store = match Store::open(shared.paths.clone()) {
        Ok(store) => store,
        Err(error) => return Response::error(500, "library_error", error.to_string()),
    };
    let project = match resolve_project_spec(store.db(), &body.project) {
        Ok(project) => project,
        Err(error) => return Response::error(400, "invalid_project", error.to_string()),
    };
    if !shared.allowed_projects.contains(&project) {
        return Response::error(
            403,
            "project_not_allowed",
            "that project is not in this workspace token's allowlist",
        );
    }
    if let Some(reference) = &body.external_ref
        && let Some(existing) = store.db().task_by_external_ref(reference)
    {
        if !allowed_task(store.db(), shared, existing) {
            return Response::error(
                403,
                "project_not_allowed",
                "linked task is outside this workspace",
            );
        }
        if existing.is_trashed() {
            return Response::error(409, "task_trashed", "the linked task is in Trash");
        }
        let existing_id = existing.id.clone();
        return Response::json(
            200,
            json!({
                "task": crate::render::task_value(store.db(), &existing_id),
                "created": false,
            }),
        );
    }
    let mut task = NewTask::new(body.title);
    task.notes = body.notes;
    task.project = Some(project);
    task.assignee = body.assignee;
    task.created_by = body.created_by.or(Some(actor.clone()));
    task.updated_by = Some(actor);
    task.external_ref = body.external_ref;
    if let Some(priority) = &body.priority {
        match parse_priority(priority) {
            Ok(priority) => task.priority = Some(priority),
            Err(response) => return response,
        }
    }
    let reference_time = now();
    let settings = store.db().settings.clone();
    if let Some(value) = &body.due {
        match parse_stamp(value, reference_time) {
            Ok(stamp) => task.due = Some(with_default_time(stamp, settings.default_due_time)),
            Err(error) => return Response::error(400, "invalid_date", error.to_string()),
        }
    }
    if let Some(value) = &body.defer {
        match parse_stamp(value, reference_time) {
            Ok(stamp) => task.defer = Some(with_default_time(stamp, settings.default_defer_time)),
            Err(error) => return Response::error(400, "invalid_date", error.to_string()),
        }
    }
    if let Some(value) = &body.planned {
        match parse_stamp(value, reference_time) {
            Ok(stamp) => task.planned = Some(stamp),
            Err(error) => return Response::error(400, "invalid_date", error.to_string()),
        }
    }
    task.estimate_min = body.estimate_min;
    task.flagged = body.flagged;
    let outcome = match store.execute(Command::CreateTask(task)) {
        Ok(outcome) => outcome,
        Err(error) => return response_for_core_error(error),
    };
    let Some(created) = outcome.created.first() else {
        return Response::error(500, "server_error", "core did not return a task id");
    };
    let Ok(id) = store.db().resolve_task(created) else {
        return Response::error(500, "server_error", "created task could not be resolved");
    };
    Response::json(
        201,
        json!({
            "task": crate::render::task_value(store.db(), &id),
            "created": true,
        }),
    )
}

fn list_tasks(request: &Request, shared: &Shared) -> Response {
    let store = match Store::open(shared.paths.clone()) {
        Ok(store) => store,
        Err(error) => return Response::error(500, "library_error", error.to_string()),
    };
    let db = store.db();
    let mut tasks: Vec<&Task> = db
        .tasks
        .values()
        .filter(|task| !task.is_trashed() && allowed_task(db, shared, task))
        .collect();

    if let Some(assignee) = request.query("assignee") {
        if assignee == "me" {
            let actor = match actor_from_request(request, None) {
                Ok(actor) => actor,
                Err(response) => return response,
            };
            tasks.retain(|task| {
                task.assignee
                    .as_ref()
                    .is_some_and(|value| value.same_actor(&actor))
            });
        } else {
            let provider = request
                .query("provider")
                .unwrap_or_else(|| "insightbooks".to_string());
            let actor = Actor::new(provider, assignee, "");
            tasks.retain(|task| {
                task.assignee
                    .as_ref()
                    .is_some_and(|value| value.same_actor(&actor))
            });
        }
    }
    let has_ref_filter = [
        "provider",
        "workspace_id",
        "company_id",
        "entity_type",
        "entity_id",
    ]
    .iter()
    .any(|key| request.query(key).is_some());
    if has_ref_filter {
        let company_id = match request.query("company_id") {
            Some(value) => match value.parse::<i64>() {
                Ok(value) => Some(value),
                Err(_) => {
                    return Response::error(
                        400,
                        "invalid_request",
                        "company_id must be an integer",
                    );
                }
            },
            None => None,
        };
        let reference = ExternalRef {
            provider: request.query("provider").unwrap_or_default(),
            workspace_id: request.query("workspace_id").unwrap_or_default(),
            company_id,
            entity_type: request.query("entity_type").unwrap_or_default(),
            entity_id: request.query("entity_id").unwrap_or_default(),
            url: None,
            summary: None,
        };
        if let Err(error) = reference.validate() {
            return Response::error(400, "invalid_request", error.to_string());
        }
        tasks.retain(|task| {
            task.external_ref
                .as_ref()
                .is_some_and(|value| value.identity_key() == reference.identity_key())
        });
    }
    tasks.sort_by(|left, right| left.title.to_lowercase().cmp(&right.title.to_lowercase()));
    Response::json(
        200,
        json!({
            "tasks": tasks
                .iter()
                .map(|task| crate::render::task_value(db, &task.id))
                .collect::<Vec<_>>(),
            "count": tasks.len(),
        }),
    )
}

fn task_id_from_path(path: &str, suffix: &str) -> Option<String> {
    let rest = path.strip_prefix("/api/v1/tasks/")?;
    let id = rest.strip_suffix(suffix)?;
    if id.is_empty() || id.contains('/') {
        return None;
    }
    Some(percent_decode(id))
}

fn get_task(request: &Request, shared: &Shared) -> Response {
    let path = request.path.split('?').next().unwrap_or("/");
    let Some(spec) = task_id_from_path(path, "") else {
        return Response::error(404, "not_found", "unknown workspace endpoint");
    };
    let store = match Store::open(shared.paths.clone()) {
        Ok(store) => store,
        Err(error) => return Response::error(500, "library_error", error.to_string()),
    };
    let id = match resolve_task(store.db(), &spec) {
        Ok(id) => id,
        Err(response) => return response,
    };
    let Some(task) = store.db().tasks.get(&id) else {
        return Response::error(404, "not_found", "task not found");
    };
    if !allowed_task(store.db(), shared, task) {
        return Response::error(403, "project_not_allowed", "task is outside this workspace");
    }
    Response::json(
        200,
        json!({ "task": crate::render::task_value(store.db(), &id) }),
    )
}

fn update_task(request: &Request, shared: &Shared) -> Response {
    let path = request.path.split('?').next().unwrap_or("/");
    let Some(spec) = task_id_from_path(path, "") else {
        return Response::error(404, "not_found", "unknown workspace endpoint");
    };
    let Value::Object(mut body) = (match request.json() {
        Ok(value) => value,
        Err(response) => return response,
    }) else {
        return Response::error(400, "invalid_request", "expected a JSON object");
    };
    if body.contains_key("project") || body.contains_key("project_path") {
        return Response::error(
            400,
            "invalid_request",
            "integration updates cannot move a task to another project",
        );
    }
    let completed = body.remove("completed").and_then(|value| value.as_bool());
    let body_actor = body
        .remove("actor")
        .and_then(|value| serde_json::from_value::<Actor>(value).ok());
    body.remove("updated_by");
    let actor = match actor_from_request(request, body_actor) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let mut patch: TaskPatch = match serde_json::from_value(Value::Object(body)) {
        Ok(patch) => patch,
        Err(error) => {
            return Response::error(400, "invalid_request", format!("invalid patch: {error}"));
        }
    };
    patch.updated_by = Some(Some(actor));
    let mut store = match Store::open(shared.paths.clone()) {
        Ok(store) => store,
        Err(error) => return Response::error(500, "library_error", error.to_string()),
    };
    let id = match resolve_task(store.db(), &spec) {
        Ok(id) => id,
        Err(response) => return response,
    };
    let Some(task) = store.db().tasks.get(&id) else {
        return Response::error(404, "not_found", "task not found");
    };
    if !allowed_task(store.db(), shared, task) {
        return Response::error(403, "project_not_allowed", "task is outside this workspace");
    }
    if let Err(error) = store.execute(Command::UpdateTask {
        id: id.clone(),
        patch,
    }) {
        return response_for_core_error(error);
    }
    if let Some(completed) = completed
        && let Err(error) = store.execute(Command::CompleteTasks {
            ids: vec![id.clone()],
            completed,
        })
    {
        return response_for_core_error(error);
    }
    Response::json(
        200,
        json!({ "task": crate::render::task_value(store.db(), &id) }),
    )
}

fn claim_task(request: &Request, shared: &Shared) -> Response {
    let path = request.path.split('?').next().unwrap_or("/");
    let Some(spec) = task_id_from_path(path, "/claim") else {
        return Response::error(404, "not_found", "unknown workspace endpoint");
    };
    let body_actor = match request.json() {
        Ok(Value::Object(mut body)) => body
            .remove("actor")
            .and_then(|value| serde_json::from_value::<Actor>(value).ok()),
        Ok(_) => None,
        Err(_) => None,
    };
    let actor = match actor_from_request(request, body_actor) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let mut store = match Store::open(shared.paths.clone()) {
        Ok(store) => store,
        Err(error) => return Response::error(500, "library_error", error.to_string()),
    };
    let id = match resolve_task(store.db(), &spec) {
        Ok(id) => id,
        Err(response) => return response,
    };
    let Some(task) = store.db().tasks.get(&id) else {
        return Response::error(404, "not_found", "task not found");
    };
    if !allowed_task(store.db(), shared, task) {
        return Response::error(403, "project_not_allowed", "task is outside this workspace");
    }
    if let Err(error) = store.execute(Command::ClaimTask {
        id: id.clone(),
        actor,
    }) {
        return response_for_core_error(error);
    }
    Response::json(
        200,
        json!({ "task": crate::render::task_value(store.db(), &id) }),
    )
}

fn comment_task(request: &Request, shared: &Shared) -> Response {
    let path = request.path.split('?').next().unwrap_or("/");
    let Some(spec) = task_id_from_path(path, "/comments") else {
        return Response::error(404, "not_found", "unknown workspace endpoint");
    };
    let Value::Object(mut body) = (match request.json() {
        Ok(value) => value,
        Err(response) => return response,
    }) else {
        return Response::error(400, "invalid_request", "expected a JSON object");
    };
    let text = body.remove("text").and_then(|value| {
        value
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(ToOwned::to_owned)
    });
    let Some(text) = text else {
        return Response::error(400, "invalid_request", "comment text is required");
    };
    let body_actor = body
        .remove("actor")
        .and_then(|value| serde_json::from_value::<Actor>(value).ok());
    let actor = match actor_from_request(request, body_actor) {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    let mut store = match Store::open(shared.paths.clone()) {
        Ok(store) => store,
        Err(error) => return Response::error(500, "library_error", error.to_string()),
    };
    let id = match resolve_task(store.db(), &spec) {
        Ok(id) => id,
        Err(response) => return response,
    };
    let Some(task) = store.db().tasks.get(&id) else {
        return Response::error(404, "not_found", "task not found");
    };
    if !allowed_task(store.db(), shared, task) {
        return Response::error(403, "project_not_allowed", "task is outside this workspace");
    }
    let patch = TaskPatch {
        updated_by: Some(Some(actor.clone())),
        ..TaskPatch::default()
    };
    if let Err(error) = store.execute(Command::UpdateTask {
        id: id.clone(),
        patch,
    }) {
        return response_for_core_error(error);
    }
    if let Err(error) = store.execute(Command::AnnotateTasks {
        ids: vec![id.clone()],
        text: format!("{}: {text}", actor.display_name()),
    }) {
        return response_for_core_error(error);
    }
    Response::json(
        201,
        json!({ "task": crate::render::task_value(store.db(), &id) }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flowlist_core::command::NewProject;
    use std::net::TcpStream;

    fn setup_workspace() -> (tempfile::TempDir, DataPaths, ProjectId, ProjectId) {
        let dir = tempfile::tempdir().unwrap();
        let paths = DataPaths::new(dir.path().join("workspace"));
        let mut store = Store::open(paths.clone()).unwrap();
        let shared = store
            .execute(Command::CreateProject(NewProject::new(
                "InsightBooks approvals",
            )))
            .unwrap()
            .created[0]
            .clone();
        let shared = store.db().resolve_project(&shared).unwrap();
        let personal = store
            .execute(Command::CreateProject(NewProject::new("Personal")))
            .unwrap()
            .created[0]
            .clone();
        let personal = store.db().resolve_project(&personal).unwrap();
        let mut private_task = NewTask::in_project("Private note", personal.clone());
        private_task.assignee = Some(Actor::new("insightbooks", "42", "Reviewer"));
        store.execute(Command::CreateTask(private_task)).unwrap();
        (dir, paths, shared, personal)
    }

    fn start_test(paths: &DataPaths, shared: ProjectId) -> Running {
        start(
            paths,
            Options {
                port: 0,
                bind: "127.0.0.1".into(),
                token: "test-token".into(),
                projects: vec![shared.to_string()],
                workspace_name: "Test Workspace".into(),
            },
        )
        .unwrap()
    }

    fn http(
        port: u16,
        method: &str,
        path: &str,
        token: Option<&str>,
        actor: Option<(&str, &str)>,
        body: Option<&str>,
    ) -> (u16, Value) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let body = body.unwrap_or("");
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        );
        if let Some(token) = token {
            request.push_str(&format!("Authorization: Bearer {token}\r\n"));
        }
        if let Some((id, name)) = actor {
            request.push_str(&format!(
                "X-Flowlist-Actor: {id}\r\nX-Flowlist-Actor-Name: {name}\r\n"
            ));
        }
        request.push_str("\r\n");
        request.push_str(body);
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|value| value.parse().ok())
            .unwrap();
        let value = serde_json::from_str(body).unwrap_or(Value::Null);
        (status, value)
    }

    #[test]
    fn workspace_api_is_scoped_idempotent_and_requires_a_token() {
        let (_dir, paths, shared, personal) = setup_workspace();
        let running = start_test(&paths, shared.clone());
        let port = running.port;

        let (status, _) = http(port, "GET", "/api/v1/tasks", None, None, None);
        assert_eq!(status, 401);
        let (status, info) = http(port, "GET", "/api/v1/info", Some("test-token"), None, None);
        assert_eq!(status, 200);
        assert_eq!(info["product"], "Flowlist Workspace");
        assert_eq!(info["projects"].as_array().unwrap().len(), 1);

        let create = json!({
            "title": "Review purchase bill",
            "project": shared.to_string(),
            "assignee": { "provider": "insightbooks", "id": "42", "name": "Reviewer" },
            "external_ref": {
                "provider": "insightbooks",
                "workspace_id": "ib-hub-1",
                "company_id": 1,
                "entity_type": "approval",
                "entity_id": 123,
                "url": "http://hub/review/123",
                "summary": "Review bill"
            },
            "priority": "high",
            "due": "tomorrow"
        })
        .to_string();
        let (status, created) = http(
            port,
            "POST",
            "/api/v1/tasks",
            Some("test-token"),
            Some(("7", "Submitter")),
            Some(&create),
        );
        assert_eq!(status, 201, "{created}");
        assert_eq!(created["created"], true);
        let id = created["task"]["id"].as_str().unwrap().to_string();
        assert_eq!(created["task"]["assignee"]["id"], "42");
        assert_eq!(created["task"]["created_by"]["name"], "Submitter");
        assert_eq!(created["task"]["external_ref"]["entity_id"], "123");

        // Retrying the same request is idempotent.
        let (status, retry) = http(
            port,
            "POST",
            "/api/v1/tasks",
            Some("test-token"),
            Some(("7", "Submitter")),
            Some(&create),
        );
        assert_eq!(status, 200, "{retry}");
        assert_eq!(retry["created"], false);
        assert_eq!(retry["task"]["id"], id.as_str());

        // Personal tasks in unallowed projects are never visible.
        let (status, listed) = http(
            port,
            "GET",
            "/api/v1/tasks?assignee=me",
            Some("test-token"),
            Some(("42", "Reviewer")),
            None,
        );
        assert_eq!(status, 200, "{listed}");
        assert_eq!(listed["count"], 1);
        assert_eq!(listed["tasks"][0]["title"], "Review purchase bill");
        let (status, all) = http(port, "GET", "/api/v1/tasks", Some("test-token"), None, None);
        assert_eq!(status, 200);
        assert_eq!(all["count"], 1);

        // Claim an unassigned task; another actor cannot steal it.
        let unassigned = json!({
            "title": "Unassigned approval",
            "project": shared.to_string()
        })
        .to_string();
        let (status, open) = http(
            port,
            "POST",
            "/api/v1/tasks",
            Some("test-token"),
            Some(("7", "Submitter")),
            Some(&unassigned),
        );
        assert_eq!(status, 201, "{open}");
        let open_id = open["task"]["id"].as_str().unwrap();
        let (status, claimed) = http(
            port,
            "POST",
            &format!("/api/v1/tasks/{open_id}/claim"),
            Some("test-token"),
            Some(("42", "Reviewer")),
            Some("{}"),
        );
        assert_eq!(status, 200, "{claimed}");
        assert_eq!(claimed["task"]["assignee"]["id"], "42");
        let (status, _) = http(
            port,
            "POST",
            &format!("/api/v1/tasks/{open_id}/claim"),
            Some("test-token"),
            Some(("77", "Other")),
            Some("{}"),
        );
        assert_eq!(status, 409);

        // Update, comment and complete with actor attribution.
        let (status, patched) = http(
            port,
            "PATCH",
            &format!("/api/v1/tasks/{id}"),
            Some("test-token"),
            Some(("42", "Reviewer")),
            Some(r#"{"title":"Review SVVF/75","completed":true}"#),
        );
        assert_eq!(status, 200, "{patched}");
        assert_eq!(patched["task"]["title"], "Review SVVF/75");
        assert_eq!(patched["task"]["completed"], true);
        assert_eq!(patched["task"]["updated_by"]["id"], "42");
        let (status, commented) = http(
            port,
            "POST",
            &format!("/api/v1/tasks/{id}/comments"),
            Some("test-token"),
            Some(("42", "Reviewer")),
            Some(r#"{"text":"Approved in InsightBooks"}"#),
        );
        assert_eq!(status, 201, "{commented}");
        assert!(
            commented["task"]["annotations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["text"]
                    .as_str()
                    .unwrap()
                    .contains("Approved in InsightBooks"))
        );

        // A token scoped to this project cannot create in another project.
        let (status, denied) = http(
            port,
            "POST",
            "/api/v1/tasks",
            Some("test-token"),
            Some(("7", "Submitter")),
            Some(&json!({"title":"Nope","project":personal.to_string()}).to_string()),
        );
        assert_eq!(status, 403, "{denied}");
    }
}
