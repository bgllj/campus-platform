use super::*;
use axum::response::Redirect;

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct ToolFilter {
    q: Option<String>,
    category: Option<String>,
    featured: Option<bool>,
    page: Option<i64>,
    page_size: Option<i64>,
}
#[utoipa::path(get,tag="tools",path="/api/v1/tools",params(ToolFilter),responses((status=200,description="已核验工具，按推荐位和核验时间排序",body=Page<ToolCard>)))]
pub(super) async fn list_tools(
    State(s): State<Auth>,
    Query(q): Query<ToolFilter>,
) -> Result<Json<Page<ToolCard>>> {
    let pg = Paging {
        page: q.page,
        page_size: q.page_size,
    };
    let (offset, limit) = pg.bounds()?;
    let term = q.q.unwrap_or_default();
    if term.chars().count() > 64
        || term.contains('\0')
        || q.category.as_deref().is_some_and(|c| !category(c))
    {
        return Err(ValidationFailed);
    }
    let rows=sqlx::query_as("SELECT t.id,t.name,t.category,m.name AS module_name,t.checked_by=p.author_id AS exempt,t.summary,t.tags,t.fee,t.requires_login,t.featured_rank
        FROM tools t JOIN tool_submissions p ON p.id=t.submission_id JOIN tool_modules m ON m.code=t.category WHERE t.listed AND m.enabled AND ($1::text IS NULL OR category=$1) AND (NOT $2 OR featured_rank IS NOT NULL)
        AND (strpos(lower(t.name),lower($3))>0 OR strpos(lower(summary),lower($3))>0
            OR EXISTS (SELECT FROM unnest(tags) tag WHERE strpos(lower(tag),lower($3))>0))
        ORDER BY featured_rank NULLS LAST,checked_at DESC,t.id OFFSET $4 LIMIT $5")
        .bind(q.category).bind(q.featured.unwrap_or(false)).bind(term.trim()).bind(offset).bind(limit).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
#[utoipa::path(get,tag="tools",path="/api/v1/tools/{id}",params(("id"=Uuid,Path)),responses((status=200,description="已上架工具使用说明与核验地址",body=Data<ToolDetail>)))]
pub(super) async fn tool_detail(
    State(s): State<Auth>,
    Path(id): Path<Uuid>,
) -> Result<Json<Data<ToolDetail>>> {
    Ok(data(
        sqlx::query_as("SELECT t.*,t.checked_by=p.author_id AS exempt,m.name AS module_name,m.enabled AS module_enabled FROM tools t JOIN tool_submissions p ON p.id=t.submission_id JOIN tool_modules m ON m.code=t.category WHERE t.id=$1 AND t.listed AND m.enabled")
            .bind(id)
            .fetch_optional(&s.pool)
            .await?
            .ok_or(NotFound)?,
    ))
}
#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct Visit {
    version: i64,
}
#[utoipa::path(get,tag="tools",path="/api/v1/tools/{id}/visit",params(("id"=Uuid,Path),Visit),responses((status=303,description="仅按仍在架的当前版本跳转到已核验的原址")))]
pub(super) async fn visit_tool(
    State(s): State<Auth>,
    Path(id): Path<Uuid>,
    Query(q): Query<Visit>,
) -> Result<Redirect> {
    let url: String =
        sqlx::query_scalar("SELECT t.url FROM tools t JOIN tool_modules m ON m.code=t.category WHERE t.id=$1 AND t.listed AND m.enabled AND t.version=$2")
            .bind(id)
            .bind(q.version)
            .fetch_optional(&s.pool)
            .await?
            .ok_or(NotFound)?;
    Ok(Redirect::to(&address(&url)?.0))
}
#[utoipa::path(get,tag="tools",path="/api/v1/admin/tools",security(("session"=[])),params(Paging),responses((status=200,description="可维护的全部工具，包括下架记录",body=Page<ToolDetail>)))]
pub(super) async fn managed_tools(
    State(s): State<Auth>,
    h: HeaderMap,
    Query(pg): Query<Paging>,
) -> Result<Json<Page<ToolDetail>>> {
    let actor = authenticate(&s, &h, false).await?.actor;
    let uid = actor.require_admin()?.id();
    let (offset, limit) = pg.bounds()?;
    let rows=sqlx::query_as("SELECT t.*,t.checked_by=p.author_id AS exempt,m.name AS module_name,m.enabled AS module_enabled FROM tools t JOIN tool_submissions p ON p.id=t.submission_id JOIN tool_modules m ON m.code=t.category
        WHERE (p.author_id<>$1 OR ($4 AND t.listed)) ORDER BY t.listed DESC,t.featured_rank NULLS LAST,t.checked_at DESC,t.id OFFSET $2 LIMIT $3")
        .bind(uid).bind(offset).bind(limit).bind(actor.is_super()).fetch_all(&s.pool).await?;
    Ok(pg.page(rows))
}
