//! Tool categories can be paused without rewriting publication decisions.
use super::*;
use crate::module_settings::{ModuleInput, ModuleKind::Tool};

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct ToolModule {
    code: String,
    name: String,
    description: String,
    position: i32,
    enabled: bool,
    version: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_count: Option<i64>,
}
// Serialize publication and fresh reports with module edits and deletions.
pub(super) async fn require_enabled(tx: &mut Tx, code: &str) -> Result<()> {
    match sqlx::query_scalar("SELECT enabled FROM tool_modules WHERE code=$1 FOR SHARE")
        .bind(code)
        .fetch_optional(&mut **tx)
        .await?
    {
        Some(true) => Ok(()),
        Some(false) => Err(ToolModuleDisabled),
        None => Err(ValidationFailed),
    }
}

type Modules = Result<Json<Data<Vec<ToolModule>>>>;
async fn list(pool: &sqlx::PgPool, admin: bool) -> Modules {
    let rows = sqlx::query_as(
        "SELECT m.code,m.name,m.description,m.position,m.enabled,m.version,
        CASE WHEN $1 THEN coalesce(t.total,0) END AS tool_count
        FROM tool_modules m LEFT JOIN
            (SELECT category,count(*) total FROM tools WHERE $1 GROUP BY category) t
            ON t.category=m.code
        WHERE m.enabled OR $1 ORDER BY m.position,m.id",
    )
    .bind(admin)
    .fetch_all(pool)
    .await?;
    Ok(data(rows))
}
/// 已启用的工具分类，按显示顺序返回
#[utoipa::path(get,tag="tools",path="/api/v1/tool-modules",operation_id="list_tool_modules",responses((status=200,description="公开分类",body=Data<Vec<ToolModule>>)))]
pub(super) async fn active(State(s): State<Auth>) -> Modules {
    list(&s.pool, false).await
}
/// 全部工具分类（含停用）
#[utoipa::path(get,tag="tools",path="/api/v1/admin/tool-modules",operation_id="admin_tool_modules",security(("session"=[])),responses((status=200,description="分类设置",body=Data<Vec<ToolModule>>)))]
pub(super) async fn all(State(s): State<Auth>, h: HeaderMap) -> Modules {
    authenticate(&s, &h, false).await?.actor.require_admin()?;
    list(&s.pool, true).await
}

/// 新增工具分类
#[utoipa::path(post,tag="tools",path="/api/v1/admin/tool-modules",operation_id="create_tool_module",params(("X-CSRF-Token"=String,Header),("Idempotency-Key"=Uuid,Header)),security(("session"=[])),request_body=ModuleInput,responses((status=200,description="新增分类代码",body=Data<Uuid>)))]
pub(super) async fn create(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Json(v): Json<ModuleInput>,
) -> Saved {
    Ok(data(Tool.create(&s, &h, r, v).await?))
}
/// 编辑、排序或启停工具分类
#[utoipa::path(put,tag="tools",path="/api/v1/admin/tool-modules/{code}",operation_id="update_tool_module",params(("code"=String,Path),("X-CSRF-Token"=String,Header)),security(("session"=[])),request_body=ModuleInput,responses((status=200,description="分类代码",body=Data<String>)))]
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
    Tool.update(&s, &h, r, &code, v).await?;
    Ok(data(code))
}

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct Version {
    version: i64,
}
/// 仅删除空模块，已下架的工具也保留关联
#[utoipa::path(delete,tag="tools",path="/api/v1/admin/tool-modules/{code}",operation_id="delete_tool_module",params(("code"=String,Path),Version,("X-CSRF-Token"=String,Header)),security(("session"=[])),responses((status=200,description="已删除的分类代码",body=Data<String>),(status=409,description="模块版本已变化或仍有关联工具")))]
pub(super) async fn remove(
    State(s): State<Auth>,
    h: HeaderMap,
    Extension(r): Extension<RequestId>,
    Path(code): Path<String>,
    Query(q): Query<Version>,
) -> Result<Json<Data<String>>> {
    let (mut tx, a, _) = writer(&s, &h).await?;
    let uid = a.require_admin()?.id();
    if !category(&code) {
        return Err(ValidationFailed);
    }
    let (id, version): (i64, i64) =
        sqlx::query_as("SELECT id,version FROM tool_modules WHERE code=$1 FOR UPDATE")
            .bind(&code)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(NotFound)?;
    if q.version != version {
        return Err(StaleVersion);
    }
    // The FK is the final guard, including tools hidden by an earlier review.
    sqlx::query("DELETE FROM tool_modules WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if e.as_database_error().and_then(|db| db.constraint()) == Some("tool_module_fk") {
                ToolModuleInUse
            } else {
                e.into()
            }
        })?;
    Tool.audit(&mut tx, r, uid, id, version + 1, "module.delete")
        .await?;
    tx.commit().await?;
    Ok(data(code))
}
