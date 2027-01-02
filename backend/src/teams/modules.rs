//! A stable category code selects the form. Display names never select behaviour.
use super::*;

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct TeamModule {
    code: String,
    name: String,
    description: String,
    position: i32,
    enabled: bool,
    version: i64,
}
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ModuleInput {
    name: String,
    description: String,
    position: i32,
    enabled: bool,
    version: Option<i64>,
}

impl ModuleInput {
    fn prepare(&mut self) -> Result<()> {
        self.name = self.name.split_whitespace().collect::<Vec<_>>().join(" ");
        self.description = self.description.trim().to_owned();
        check(&self.name, 12)?;
        if self.name == "全部" || !(0..=9999).contains(&self.position) {
            return Err(ValidationFailed);
        }
        if !self.description.is_empty() {
            check(&self.description, 100)?;
        }
        Ok(())
    }
}

// Serialize new recruitment activity with admin toggles. A paused module
// does not close teams, reset applications or affect existing memberships.
pub(super) async fn require_enabled(tx: &mut Tx, code: &str) -> Result<()> {
    match sqlx::query_scalar("SELECT enabled FROM team_modules WHERE code=$1 FOR SHARE")
        .bind(code)
        .fetch_optional(&mut **tx)
        .await?
    {
        Some(true) => Ok(()),
        Some(false) => Err(ModuleDisabled),
        None => Err(ValidationFailed),
    }
}

type Modules = Result<Json<Data<Vec<TeamModule>>>>;
async fn list(pool: &PgPool, admin: bool) -> Modules {
    let rows = sqlx::query_as(
        "SELECT code,name,description,position,enabled,version
        FROM team_modules WHERE enabled OR $1 ORDER BY position,id",
    )
    .bind(admin)
    .fetch_all(pool)
    .await?;
    Ok(data(rows))
}
/// 已启用的组队分类，按显示顺序返回
#[utoipa::path(get,tag="teams",path="/api/v1/team-modules",operation_id="list_team_modules",responses((status=200,description="公开分类",body=Data<Vec<TeamModule>>)))]
pub(super) async fn active(State(s): State<Auth>) -> Modules {
    list(&s.pool, false).await
}
/// 全部组队分类（含停用）
#[utoipa::path(get,tag="teams",path="/api/v1/admin/team-modules",operation_id="admin_team_modules",security(("session"=[])),responses((status=200,description="分类设置",body=Data<Vec<TeamModule>>)))]
pub(super) async fn all(State(s): State<Auth>, h: HeaderMap) -> Modules {
    authenticate(&s, &h, false).await?.actor.require_admin()?;
    list(&s.pool, true).await
}

fn db_error(e: sqlx::Error) -> ApiError {
    if e.as_database_error().and_then(|e| e.constraint()) == Some("team_module_names") {
        DuplicateModule
    } else {
        e.into()
    }
}
async fn audit(
    tx: &mut Tx,
    r: RequestId,
    uid: i64,
    id: i64,
    version: i64,
    action: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO audit_events(request_id,actor_id,resource_type,resource_id,resource_version,action,reason_code)
     VALUES ($1,$2,'team_module',$3,$4,$5,'MODULE_SETTINGS')")
      .bind(r.0).bind(uid).bind(id).bind(version).bind(action).execute(&mut **tx).await?;
    Ok(())
}
/// 新增普通组队分类
#[utoipa::path(post,tag="teams",path="/api/v1/admin/team-modules",operation_id="create_team_module",params(("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),security(("session"=[])),request_body=ModuleInput,responses((status=200,description="新增分类代码",body=Data<Uuid>)))]
pub(super) async fn create(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Json(mut v): Json<ModuleInput>,
) -> Saved {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.require_admin()?.id();
    if v.version.is_some() {
        return Err(ValidationFailed);
    }
    v.prepare()?;
    let (code, new) = claim(&mut tx, &h, uid, "team_module", &v).await?;
    if !new {
        return Ok(data(code));
    }
    let id = sqlx::query_scalar(
        "INSERT INTO team_modules(code,name,description,position,enabled)
        VALUES ($1,$2,$3,$4,$5) RETURNING id",
    )
    .bind(code.to_string())
    .bind(v.name)
    .bind(v.description)
    .bind(v.position)
    .bind(v.enabled)
    .fetch_one(&mut *tx)
    .await
    .map_err(db_error)?;
    audit(&mut tx, r, uid, id, 1, "module.create").await?;
    tx.commit().await?;
    Ok(data(code))
}
/// 编辑、排序或启停组队分类
#[utoipa::path(put,tag="teams",path="/api/v1/admin/team-modules/{code}",operation_id="update_team_module",params(("code"=String,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=ModuleInput,responses((status=200,description="分类代码",body=Data<String>)))]
pub(super) async fn update(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(code): Path<String>,
    Json(mut v): Json<ModuleInput>,
) -> Result<Json<Data<String>>> {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.require_admin()?.id();
    v.prepare()?;
    if !category(&code) {
        return Err(ValidationFailed);
    }
    let (id, version, was_enabled): (i64, i64, bool) =
        sqlx::query_as("SELECT id,version,enabled FROM team_modules WHERE code=$1 FOR UPDATE")
            .bind(&code)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(NotFound)?;
    if v.version != Some(version) {
        return Err(StaleVersion);
    }
    sqlx::query("UPDATE team_modules SET name=$2,description=$3,position=$4,enabled=$5,version=version+1 WHERE id=$1")
        .bind(id).bind(v.name).bind(v.description).bind(v.position).bind(v.enabled)
        .execute(&mut *tx).await.map_err(db_error)?;
    let action = match (was_enabled, v.enabled) {
        (true, false) => "module.disable",
        (false, true) => "module.enable",
        _ => "module.edit",
    };
    audit(&mut tx, r, uid, id, version + 1, action).await?;
    tx.commit().await?;
    Ok(data(code))
}
