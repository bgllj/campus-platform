//! A stable category code selects the form. Display names never select behaviour.
use super::*;
use crate::module_settings::{ModuleInput, ModuleKind::Team};

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct TeamModule {
    code: String,
    name: String,
    description: String,
    position: i32,
    enabled: bool,
    version: i64,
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

/// 新增普通组队分类
#[utoipa::path(post,tag="teams",path="/api/v1/admin/team-modules",operation_id="create_team_module",params(("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),security(("session"=[])),request_body=ModuleInput,responses((status=200,description="新增分类代码",body=Data<Uuid>)))]
pub(super) async fn create(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Json(v): Json<ModuleInput>,
) -> Saved {
    Ok(data(Team.create(&s, &h, r, v).await?))
}
/// 编辑、排序或启停组队分类
#[utoipa::path(put,tag="teams",path="/api/v1/admin/team-modules/{code}",operation_id="update_team_module",params(("code"=String,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=ModuleInput,responses((status=200,description="分类代码",body=Data<String>)))]
pub(super) async fn update(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(code): Path<String>,
    Json(v): Json<ModuleInput>,
) -> Result<Json<Data<String>>> {
    if !category(&code) {
        return Err(ValidationFailed);
    }
    Team.update(&s, &h, r, &code, v).await?;
    Ok(data(code))
}
