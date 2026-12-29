//! The tools behind the protocol: authorization, then a read of the process
//! image that the scan keeps anyway, or work on a copy. Nothing here writes to the
//! simulator, which only `operate` does; a proposal waits for the user.

use super::call_log::{CallLog, OK};
use super::config::{Principal, Role};
use super::contract::{
    self, AssetArgs, CallError, CheckArgs, DescribeArgs, Encoding, NoArgs, Observation,
    ProposalArgs, ReadArgs, SubmitArgs, TagInfo, TagValue, TestArgs, TiaRequestArgs, TiaResultArgs,
    TiaStatusArgs, TiaTargetArgs, ASSET_ID, MAX_TAGS, TOOLS,
};
use super::project::{self, Workshop};
use super::tools;
use crate::plc::compiler::MemArea;
use crate::plc::memory::{PlcMemory, PointRead};
use crate::plc::symbols::{PlcSymbol, SymbolTable};
use crate::tia::bridge::TiaError;
use crate::tia::model::UnitKind;
use crate::tia::service::TiaService;
use chrono::Utc;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, CustomRequest,
    CustomResult, ErrorCode, Implementation, JsonObject, ListToolsResult, PaginatedRequestParams,
    ProtocolVersion, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// A scan takes a fraction of a cycle, so the first attempt nearly always holds.
const READ_ATTEMPTS: usize = 20;
const READ_PAUSE: Duration = Duration::from_millis(1);
const TIA_TIME: Duration = Duration::from_secs(100);

/// The revisions that know `structuredContent` and `outputSchema`.
const PROTOCOLS: &[ProtocolVersion] = &[
    ProtocolVersion::V_2025_06_18,
    ProtocolVersion::V_2025_11_25,
    ProtocolVersion::V_2026_07_28,
];

/// The tools that read the process image, for a viewer.
const READING: [&str; 4] = [
    contract::LIST_ASSETS,
    contract::DESCRIBE_TAGS,
    contract::READ_TAG_VALUES,
    contract::GET_DATA_HEALTH,
];

#[derive(Clone)]
pub struct TagServer {
    pub memory: Arc<PlcMemory>,
    pub symbols: Arc<SymbolTable>,
    pub log: Arc<CallLog>,
    pub workshop: Arc<Workshop>,
}

impl TagServer {
    /// One tool call of an authenticated principal. `None`: there is no such
    /// tool for this principal.
    pub async fn call(
        &self,
        principal: &Principal,
        name: &str,
        arguments: Option<JsonObject>,
    ) -> Option<Result<Value, CallError>> {
        let tool = visible_tools(principal).find(|tool| tool.name == name)?;
        Some(match tool.name.as_ref() {
            contract::LIST_ASSETS => self.list_assets(principal, arguments),
            contract::DESCRIBE_TAGS => self.describe_tags(principal, arguments),
            contract::READ_TAG_VALUES => self.read_tag_values(principal, arguments).await,
            contract::GET_DATA_HEALTH => self.get_data_health(arguments).await,
            contract::GET_GUIDE => {
                contract::parse::<NoArgs>(arguments).map(|_| json!({"guide": contract::GUIDE}))
            }
            contract::GET_PROJECT => contract::parse::<AssetArgs>(arguments).and_then(|args| {
                check_asset(&args.asset_id)?;
                Ok(self.workshop.current())
            }),
            contract::CHECK_PROJECT => self.check_project(arguments).await,
            contract::TEST_PROGRAM => self.test_program(arguments).await,
            contract::SUBMIT_PROPOSAL => self.submit_proposal(principal, arguments).await,
            contract::GET_PROPOSAL => contract::parse(arguments).and_then(|args: ProposalArgs| {
                check_asset(&args.asset_id)?;
                let found = self.workshop.outcome(&principal.id, &args.proposal_id);
                found.ok_or(CallError::AccessDenied)
            }),
            contract::TIA_STATUS => self.tia_status(arguments).await,
            contract::TIA_PREVIEW => self.tia_preview(arguments).await,
            contract::TIA_READ => self.tia_read(arguments).await,
            contract::TIA_REQUEST => self.tia_request(principal, arguments),
            contract::TIA_RESULT => contract::parse(arguments).and_then(|args: TiaResultArgs| {
                check_asset(&args.asset_id)?;
                let found = self.workshop.tia.request(&principal.id, &args.transfer_id);
                let found = found.ok_or(CallError::AccessDenied)?;
                Ok(json!({"transferId": found.id, "state": found.state, "note": found.note}))
            }),
            _ => self.more(principal, name, arguments).await,
        })
    }

    /// The tools of `tools`: reading on copies in turn, everything else at once.
    async fn more(
        &self,
        principal: &Principal,
        name: &str,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        macro_rules! args {
            () => {{
                let args = contract::parse(arguments)?;
                check(&args)?;
                args
            }};
        }
        macro_rules! operate {
            ($work:ident) => {{
                let (args, own) = (args!(), self.clone());
                let who = Principal::clone(principal);
                aside(move || own.$work(&who, &args)).await
            }};
        }
        let shop = Arc::clone(&self.workshop);
        match name {
            tools::S7_LIST => {
                let args: tools::ListArgs = args!();
                self.compute(move |shop| shop.list_items(&args)).await
            }
            tools::S7_ITEM => {
                let args: tools::ItemArgs = args!();
                self.compute(move |shop| shop.read_item(&args)).await
            }
            tools::S7_FIND => {
                let args: tools::FindArgs = args!();
                self.compute(move |shop| shop.find(&args)).await
            }
            tools::S7_TEST => {
                let args: tools::TestArgs = args!();
                self.compute(move |shop| shop.s7_test(args)).await
            }
            tools::S7_STATUS => {
                let _: AssetArgs = args!();
                aside(move || shop.s7_status()).await
            }
            tools::S7_READ => {
                let args: tools::NamesArgs = args!();
                aside(move || shop.s7_read(&args)).await
            }
            tools::APP_STATE => {
                let args: tools::StateArgs = args!();
                let (memory, log) = (Arc::clone(&self.memory), Arc::clone(&self.log));
                aside(move || shop.app_state(&memory, &log, &args)).await
            }
            tools::S7_SCENE => {
                let args: tools::SceneArgs = args!();
                aside(move || shop.get_scene(&args)).await
            }
            // A big program may have to be translated for it.
            tools::S7_SAVE_SCENE => {
                let args: tools::SaveSceneArgs = args!();
                let (own, who) = (self.clone(), Principal::clone(principal));
                self.compute(move |_| own.s7_save_scene(&who, &args)).await
            }
            tools::S7_CONTROL => operate!(s7_control),
            tools::S7_WRITE => operate!(s7_write),
            tools::S7_FORCE => operate!(s7_force),
            tools::S7_STARTS => operate!(s7_starts),
            tools::S7_PLANT => operate!(s7_plant),
            tools::LAD_CONTROL => operate!(lad_control),
            tools::LAD_WRITE => operate!(lad_write),
            tools::LAD_FORCE => operate!(lad_force),
            _ => Err(CallError::Internal),
        }
    }

    fn list_assets(
        &self,
        principal: &Principal,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        contract::parse::<NoArgs>(arguments)?;
        let readable = self
            .symbols
            .inspect(|table| readable_tags(principal, table).len());
        Ok(json!({"assets": [{
            "assetId": ASSET_ID,
            "name": "PLC Ladder Simulator",
            "kind": "simulator",
            "provenance": "simulated",
            "readableTags": readable,
        }]}))
    }

    fn describe_tags(
        &self,
        principal: &Principal,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        let args: DescribeArgs = contract::parse(arguments)?;
        let limit = args.limit.unwrap_or(MAX_TAGS);
        if !(1..=MAX_TAGS).contains(&limit) {
            return Err(CallError::InvalidArgument("limit must be 1 to 100"));
        }
        if let Some(after) = &args.after_tag_id {
            contract::check_tag_ids(std::slice::from_ref(after))?;
        }
        if let Some(ids) = &args.tag_ids {
            if args.after_tag_id.is_some() || args.limit.is_some() {
                return Err(CallError::InvalidArgument(
                    "tagIds cannot be combined with afterTagId or limit",
                ));
            }
            contract::check_tag_ids(ids)?;
        }
        check_asset(&args.asset_id)?;

        let (tags, next): (Vec<TagInfo>, Option<String>) =
            self.symbols.inspect(|table| match &args.tag_ids {
                Some(ids) => {
                    let tags = chosen_tags(principal, table, ids)?;
                    Ok((tags.into_iter().map(TagInfo::of).collect(), None))
                }
                None => {
                    let mut tags = readable_tags(principal, table);
                    if let Some(after) = &args.after_tag_id {
                        tags.retain(|tag| tag.id > *after);
                    }
                    tags.sort_unstable_by(|a, b| a.id.cmp(&b.id));
                    let more = tags.len() > limit;
                    tags.truncate(limit);
                    let next = tags.last().filter(|_| more).map(|tag| tag.id.clone());
                    Ok((tags.into_iter().map(TagInfo::of).collect(), next))
                }
            })?;
        Ok(json!({"assetId": ASSET_ID, "tags": tags, "nextAfterTagId": next}))
    }

    async fn read_tag_values(
        &self,
        principal: &Principal,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        let args: ReadArgs = contract::parse(arguments)?;
        contract::check_tag_ids(&args.tag_ids)?;
        let max_age = contract::max_age(args.max_age_ms)?;
        check_asset(&args.asset_id)?;

        let tags: Vec<(MemArea, u16, Encoding)> = self.symbols.inspect(|table| {
            let tags = chosen_tags(principal, table, &args.tag_ids)?;
            Ok(tags
                .into_iter()
                .map(|tag| (tag.area, tag.index, Encoding::of(tag.area, tag.data_type)))
                .collect())
        })?;
        let points: Vec<(MemArea, u16)> = tags.iter().map(|tag| (tag.0, tag.1)).collect();
        let read = self.read(&points).await?;
        let seen = Observation::new(&read, max_age, Utc::now());
        let values: Vec<TagValue> = args
            .tag_ids
            .iter()
            .zip(&tags)
            .zip(&read.values)
            .map(|((id, tag), point)| seen.value(id, tag.2, point))
            .collect();
        Ok(json!({
            "assetId": ASSET_ID,
            "observedAtUtc": seen.observed_at(),
            "values": values,
        }))
    }

    async fn get_data_health(&self, arguments: Option<JsonObject>) -> Result<Value, CallError> {
        let args: AssetArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        let read = self.read(&[]).await?;
        let seen = Observation::new(&read, contract::max_age(None)?, Utc::now());
        Ok(seen.health(self.memory.cycle_ms(), read.last_scan_us))
    }

    /// Work that takes the processor and not a wait, off the threads that answer
    /// requests and one at a time, whoever asks.
    async fn compute<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Workshop) -> T + Send + 'static,
    ) -> Result<T, CallError> {
        let _turn = self
            .workshop
            .computing
            .acquire()
            .await
            .map_err(|_| CallError::Internal)?;
        let workshop = Arc::clone(&self.workshop);
        tokio::task::spawn_blocking(move || work(&workshop))
            .await
            .map_err(|_| CallError::Internal)
    }

    async fn check_project(&self, arguments: Option<JsonObject>) -> Result<Value, CallError> {
        let args: CheckArgs = match contract::parse_project(arguments) {
            Ok(args) => args,
            Err(message) => {
                return Ok(
                    json!({"ok": false, "errors": misread(&message), "warnings": [],
                    "networks": [], "modbusTable": []}),
                )
            }
        };
        check_asset(&args.asset_id)?;
        self.compute(move |shop| shop.check(&args.project).report())
            .await
    }

    async fn test_program(&self, arguments: Option<JsonObject>) -> Result<Value, CallError> {
        let failed = |errors: Value| {
            json!({"ran": false, "errors": errors, "passed": false, "fault": null, "steps": [],
                "changes": []})
        };
        let args: TestArgs = match contract::parse_project(arguments) {
            Ok(args) => args,
            Err(message) => return Ok(failed(misread(&message))),
        };
        check_asset(&args.asset_id)?;
        let result = self
            .compute(move |shop| {
                let checked = shop.check(&args.project);
                if !checked.errors.is_empty() {
                    return Err(checked.errors);
                }
                project::run_scenario(&checked, &args.scenario).map_err(|finding| vec![finding])
            })
            .await?;
        Ok(match result {
            Ok(mut value) => {
                if let Some(fields) = value.as_object_mut() {
                    fields.insert("ran".into(), json!(true));
                    fields.insert("errors".into(), json!([]));
                }
                value
            }
            Err(errors) => failed(json!(project::first(&errors, 50))),
        })
    }

    async fn submit_proposal(
        &self,
        principal: &Principal,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        let refused = |errors: Value, warnings: Value| {
            json!({"accepted": false, "proposalId": null, "errors": errors, "warnings": warnings,
                "next": "Mend the errors and submit again."})
        };
        let args: SubmitArgs = match contract::parse_project(arguments) {
            Ok(args) => args,
            Err(message) => return Ok(refused(misread(&message), json!([]))),
        };
        check_asset(&args.asset_id)?;
        if args.title.trim().is_empty() || args.summary.trim().is_empty() {
            let message = "the user needs a title and a summary";
            return Ok(refused(misread(message), json!([])));
        }
        let client = principal.id.clone();
        let (warnings, sent) = self
            .compute(move |shop| {
                let checked = shop.check(&args.project);
                let warnings = json!(project::first(&checked.warnings, 50));
                if !checked.errors.is_empty() {
                    return (warnings, Err(project::first(&checked.errors, 50)));
                }
                let id = shop.submit(&client, &args.title, &args.summary, checked);
                (warnings, Ok(id))
            })
            .await?;
        let id = match sent {
            Ok(id) => id,
            Err(errors) => return Ok(refused(json!(errors), warnings)),
        };
        Ok(
            json!({"accepted": true, "proposalId": id, "errors": [], "warnings": warnings,
            "next": "Not loaded yet. Ask the user to review it in the MCP (AI) view of the app and \
                     to apply or reject it; get_proposal tells which."}),
        )
    }

    /// A look at TIA Portal, off the threads that answer requests. An error is a part
    /// of the answer: the client can tell the user what to do.
    async fn tia<T: Send + 'static>(
        &self,
        work: impl FnOnce(&TiaService) -> Result<T, TiaError> + Send + 'static,
    ) -> Result<Result<T, String>, CallError> {
        static TURN: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
        let _turn = TURN.acquire().await.map_err(|_| CallError::Internal)?;
        let tia = Arc::clone(&self.workshop.tia);
        let task = tokio::task::spawn_blocking(move || work(&tia));
        // Before the server gives up, so that the client learns the reason.
        let Ok(result) = tokio::time::timeout(TIA_TIME, task).await else {
            let message =
                "TIA Portal has not answered yet. If it shows a window Openness access, the \
                           user has to allow it; then try again";
            return Ok(Err(message.to_string()));
        };
        let result = result.map_err(|_| CallError::Internal)?;
        Ok(result.map_err(|e| contract::clean_text(&format!("{}: {}", e.code, e.message), 400)))
    }

    async fn tia_status(&self, arguments: Option<JsonObject>) -> Result<Value, CallError> {
        let args: TiaStatusArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        let result = self
            .tia(move |tia| {
                let status = tia.status()?;
                let Some(process) = args.process_id else {
                    return Ok((status, Value::Null));
                };
                let sessions = status.get("sessions").and_then(Value::as_array);
                let version = sessions.into_iter().flatten().find_map(|s| {
                    let same = s.get("processId")?.as_u64()? == u64::from(process);
                    same.then(|| s.get("version")?.as_u64()).flatten()
                });
                let version = version
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| TiaError::new("PROJECT_CLOSED", "it is not running"))?;
                let found = tia.inspect(process, version, &|_| {})?;
                Ok((status, found))
            })
            .await?;
        let (status, found, error) = match result {
            Ok((status, found)) => (status, found, None),
            Err(e) => (Value::Null, Value::Null, Some(e)),
        };
        let list = |value: &Value, key: &str, fields: &[(&str, &str)]| -> Vec<Value> {
            let all = value.get(key).and_then(Value::as_array);
            all.into_iter()
                .flatten()
                .map(|item| {
                    let pick = |&(to, from): &(&str, &str)| {
                        let value = item.get(from).cloned().unwrap_or(Value::Null);
                        (to.to_string(), value)
                    };
                    Value::Object(fields.iter().map(pick).collect())
                })
                .collect()
        };
        let versions: Vec<Value> = list(&status, "installed", &[("v", "version")])
            .iter()
            .filter_map(|i| i.get("v").cloned())
            .collect();
        let session = [
            ("processId", "processId"),
            ("version", "version"),
            ("project", "project"),
        ];
        let cpu = [("name", "name"), ("type", "type"), ("online", "online")];
        let problem = status.pointer("/problem/message").and_then(Value::as_str);
        Ok(json!({
            "installedVersions": versions,
            "sessions": list(&status, "sessions", &session),
            "cpus": list(&found, "cpus", &cpu),
            "error": error.or(problem.map(String::from)),
        }))
    }

    async fn tia_preview(&self, arguments: Option<JsonObject>) -> Result<Value, CallError> {
        let args: TiaTargetArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        let result = self
            .tia(move |tia| {
                let project = tia.project().ok_or_else(|| {
                    let message = "the project in the window is not one for Siemens";
                    TiaError::new("NOT_SIEMENS", message)
                })?;
                tia.preview(&project, &args.target, &|_| {})
            })
            .await?;
        Ok(match result {
            Ok(p) => json!({
                "ready": p.ready, "steps": p.steps, "findings": p.findings, "error": null,
            }),
            Err(e) => json!({"ready": false, "steps": [], "findings": [], "error": e}),
        })
    }

    async fn tia_read(&self, arguments: Option<JsonObject>) -> Result<Value, CallError> {
        let args: TiaTargetArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        let result = self
            .tia(move |tia| tia.pull(&args.target, false, &|_| {}))
            .await?;
        let found = match result {
            Ok(found) => found,
            Err(e) => {
                return Ok(json!({"blocks": [], "tags": [], "findings": [], "error": e}));
            }
        };
        let clean = |text: &str| contract::clean_text(text, project::MAX_TEXT);
        let blocks: Vec<Value> = found
            .project
            .programs
            .iter()
            .map(|unit| {
                let kind = if unit.kind == UnitKind::Main {
                    "OB"
                } else {
                    "FC"
                };
                json!({
                    "name": clean(&unit.name), "kind": kind,
                    "networks": crate::tia::service::networks(unit),
                })
            })
            .collect();
        let tags: Vec<Value> = found
            .project
            .tags
            .iter()
            .map(|t| {
                json!({
                    "name": clean(&t.name), "address": t.address_display, "type": t.data_type,
                    "comment": clean(&t.comment),
                })
            })
            .collect();
        Ok(json!({
            "blocks": blocks, "tags": tags, "findings": found.findings.0, "error": null,
        }))
    }

    fn tia_request(
        &self,
        principal: &Principal,
        arguments: Option<JsonObject>,
    ) -> Result<Value, CallError> {
        let args: TiaRequestArgs = contract::parse(arguments)?;
        check_asset(&args.asset_id)?;
        if args.title.trim().is_empty() || args.summary.trim().is_empty() {
            return Err(CallError::InvalidArgument(
                "the user needs a title and a summary",
            ));
        }
        let id = self.workshop.tia.ask(
            &principal.id,
            args.direction,
            args.target,
            contract::clean_text(&args.title, project::MAX_TITLE),
            contract::clean_text(&args.summary, project::MAX_SUMMARY),
        );
        Ok(json!({
            "transferId": id,
            "next": "Nothing is transferred yet. Ask the user to open the TIA Portal view of the app \
                     and to start or reject it; tia_get_transfer tells which.",
        }))
    }

    /// The points from one finished scan. Waits for the end of a running one,
    /// for a limited time, and never makes the scan wait.
    async fn read(&self, points: &[(MemArea, u16)]) -> Result<PointRead, CallError> {
        for _ in 0..READ_ATTEMPTS {
            if let Some(read) = self.memory.read_points(points) {
                return Ok(read);
            }
            tokio::time::sleep(READ_PAUSE).await;
        }
        Err(CallError::SourceUnavailable)
    }
}

/// Work that may wait for a scan, off the threads that answer requests.
async fn aside(work: impl FnOnce() -> Value + Send + 'static) -> Result<Value, CallError> {
    let task = tokio::task::spawn_blocking(work);
    task.await.map_err(|_| CallError::Internal)
}

fn check(args: &impl tools::Addressed) -> Result<(), CallError> {
    check_asset(args.asset_id())
}

/// Arguments that do not fit the schema, as an error of the project.
fn misread(message: &str) -> Value {
    json!([{"at": "arguments", "message": message}])
}

fn check_asset(asset_id: &str) -> Result<(), CallError> {
    if asset_id == ASSET_ID {
        Ok(())
    } else {
        Err(CallError::AccessDenied)
    }
}

/// The tools this principal can see and call.
fn visible_tools(principal: &Principal) -> impl Iterator<Item = &'static Tool> {
    let role = principal.role;
    TOOLS.iter().filter(move |tool| match role {
        Role::Operator => true,
        Role::Engineer => !tools::OPERATING.contains(&tool.name.as_ref()),
        Role::Viewer => READING.contains(&tool.name.as_ref()),
        Role::Health => tool.name == contract::GET_DATA_HEALTH,
    })
}

/// The tags this principal may read. An id that several tags share names none of
/// them, because a grant for it would cover whichever comes first.
fn readable_tags<'a>(principal: &Principal, table: &'a [PlcSymbol]) -> Vec<&'a PlcSymbol> {
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for tag in table {
        *uses.entry(&tag.id).or_default() += 1;
    }
    table
        .iter()
        .filter(|tag| {
            uses.get(tag.id.as_str()) == Some(&1)
                && contract::is_tag_id(&tag.id)
                && principal.may_read(&tag.id)
        })
        .collect()
}

/// The tags with these ids, in this order, or a refusal of them all.
fn chosen_tags<'a>(
    principal: &Principal,
    table: &'a [PlcSymbol],
    ids: &[String],
) -> Result<Vec<&'a PlcSymbol>, CallError> {
    let readable: HashMap<&str, &PlcSymbol> = readable_tags(principal, table)
        .into_iter()
        .map(|tag| (tag.id.as_str(), tag))
        .collect();
    ids.iter()
        .map(|id| readable.get(id.as_str()).copied())
        .collect::<Option<Vec<_>>>()
        .ok_or(CallError::AccessDenied)
}

/// Who sends the request, as `http` established it. Nothing in the message can
/// change this.
fn principal_of(context: &RequestContext<RoleServer>) -> Result<Arc<Principal>, ErrorData> {
    context
        .extensions
        .get::<hyper::http::request::Parts>()
        .and_then(|parts| parts.extensions.get::<Arc<Principal>>())
        .cloned()
        .ok_or_else(|| ErrorData::internal_error("internal error", None))
}

impl ServerHandler for TagServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "plc-ladder-sim",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
            .with_instructions(contract::INSTRUCTIONS)
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(PROTOCOLS)
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let principal = principal_of(&context)?;
        if request.is_some_and(|page| page.cursor.is_some()) {
            return Err(ErrorData::invalid_params("unknown cursor", None));
        }
        let tools = visible_tools(&principal).cloned().collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        TOOLS.iter().find(|tool| tool.name == name).cloned()
    }

    /// The default would repeat the name of the method, of any length, in the
    /// answer.
    async fn on_custom_request(
        &self,
        _request: CustomRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<CustomResult, ErrorData> {
        let principal = principal_of(&context)?;
        self.log
            .note(Some(&principal), "unknown_method", "UNKNOWN_METHOD", "");
        Err(ErrorData::new(
            ErrorCode::METHOD_NOT_FOUND,
            "unknown method",
            None,
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let principal = principal_of(&context)?;
        let correlation_id = uuid::Uuid::new_v4().to_string();
        let detail = format!("correlation={correlation_id}");
        let Some(result) = self
            .call(&principal, &request.name, request.arguments)
            .await
        else {
            self.log
                .note(Some(&principal), "unknown_tool", "UNKNOWN_TOOL", &detail);
            return Err(ErrorData::invalid_params("unknown tool", None));
        };
        let target =
            TOOLS
                .iter()
                .find(|tool| tool.name == request.name)
                .map_or("unknown_tool", |tool| match &tool.name {
                    Cow::Borrowed(name) => name,
                    Cow::Owned(_) => "unknown_tool",
                });
        let outcome = result.as_ref().map_or_else(|e| e.code(), |_| OK);
        self.log.note(Some(&principal), target, outcome, &detail);
        Ok(match result {
            Ok(value) => CallToolResult::structured(value),
            // Text only: some clients check structured content against the output
            // schema even when it is an error.
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                e.body(&correlation_id).to_string(),
            )]),
        }
        .into())
    }
}
