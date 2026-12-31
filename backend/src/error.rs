use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Serialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApiError {
    BadRequest,
    Unauthenticated,
    Forbidden,
    AccountMuted,
    NotFound,
    MethodNotAllowed,
    Conflict,
    BodyTooLarge,
    UnsupportedMedia,
    ValidationFailed,
    RateLimited,
    ModuleDisabled,
    DuplicateModule,
    ToolModuleDisabled,
    ToolModuleInUse,
    RideLocked,
    TeamFull,
    AlreadyMember,
    ApplicationPending,
    StaleVersion,
    DeadlinePassed,
    KeyReused,
    DuplicateTool,
    RankTaken,
    InvalidToolUrl,
    FeedbackPending,
    UnsafeContent,
    Internal,
    Unavailable,
}

impl ApiError {
    fn details(self) -> (StatusCode, &'static str) {
        use StatusCode as S;
        match self {
            Self::BadRequest => (S::BAD_REQUEST, "请求格式错误"),
            Self::Unauthenticated => (S::UNAUTHORIZED, "请先登录"),
            Self::AccountMuted => (S::FORBIDDEN, "账号禁言中，可在我的举报查看期限或申诉"),
            Self::Forbidden => (S::FORBIDDEN, "无操作权限"),
            Self::NotFound => (S::NOT_FOUND, "资源不存在"),
            Self::MethodNotAllowed => (S::METHOD_NOT_ALLOWED, "请求方法不支持"),
            Self::Conflict => (S::CONFLICT, "数据已变更，请刷新后重试"),
            Self::BodyTooLarge => (S::PAYLOAD_TOO_LARGE, "请求内容过大"),
            Self::UnsupportedMedia => (S::UNSUPPORTED_MEDIA_TYPE, "不支持的内容类型"),
            Self::ValidationFailed => (S::UNPROCESSABLE_ENTITY, "请检查输入"),
            Self::RateLimited => (S::TOO_MANY_REQUESTS, "操作过于频繁"),
            Self::DuplicateTool => (S::CONFLICT, "该工具链接已收录或已提交"),
            Self::RankTaken => (S::CONFLICT, "该推荐位已占用"),
            Self::InvalidToolUrl => (S::UNPROCESSABLE_ENTITY, "请填写公开的 HTTPS 工具原址"),
            Self::FeedbackPending => (S::CONFLICT, "该版本已有待处理反馈"),
            Self::ModuleDisabled => (S::CONFLICT, "该组队分类已停用"),
            Self::ToolModuleDisabled => (S::CONFLICT, "该工具模块已停用，请选择其他模块"),
            Self::ToolModuleInUse => (
                S::CONFLICT,
                "该模块仍有关联工具，请先移至其他模块或停用此模块",
            ),
            Self::DuplicateModule => (S::CONFLICT, "该分类名称已存在"),
            Self::RideLocked => (
                S::CONFLICT,
                "已有待审批申请或同行成员，不能更改路线、时间、方式和费用",
            ),
            Self::TeamFull => (S::CONFLICT, "队伍已满，请等待名额释放"),
            Self::AlreadyMember => (S::CONFLICT, "已是正式成员"),
            Self::ApplicationPending => (S::CONFLICT, "已有待审批申请"),
            Self::StaleVersion => (S::CONFLICT, "内容或状态已更新，请刷新后重试"),
            Self::DeadlinePassed => (S::CONFLICT, "已超过招募截止时间"),
            Self::KeyReused => (S::CONFLICT, "重复请求的内容不一致"),
            Self::UnsafeContent => (
                S::UNPROCESSABLE_ENTITY,
                "请移除外部联系方式、链接或交易引导",
            ),
            Self::Internal => (S::INTERNAL_SERVER_ERROR, "服务内部错误"),
            Self::Unavailable => (S::SERVICE_UNAVAILABLE, "服务暂未就绪，请稍后重试"),
        }
    }

    fn from_status(status: StatusCode) -> Self {
        match status.as_u16() {
            400 => Self::BadRequest,
            401 => Self::Unauthenticated,
            403 => Self::Forbidden,
            404 => Self::NotFound,
            405 => Self::MethodNotAllowed,
            409 => Self::Conflict,
            413 => Self::BodyTooLarge,
            415 => Self::UnsupportedMedia,
            422 => Self::ValidationFailed,
            429 => Self::RateLimited,
            503 => Self::Unavailable,
            _ => Self::Internal,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // Use the same finaliser for typed errors, extractor failures and router rejections.
        let mut response = self.details().0.into_response();
        response.extensions_mut().insert(self);
        if self == Self::RateLimited {
            response.headers_mut().insert(
                header::RETRY_AFTER,
                axum::http::HeaderValue::from_static("60"),
            );
        }
        response
    }
}

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    code: ApiError,
    message: &'static str,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorResponse {
    request_id: Uuid,
    error: ErrorBody,
}

pub(crate) fn normalise(response: &mut Response, request_id: Uuid) -> Option<ApiError> {
    let status = response.status();
    if !status.is_client_error() && !status.is_server_error() {
        return None;
    }
    let code = response
        .extensions()
        .get::<ApiError>()
        .copied()
        .unwrap_or_else(|| ApiError::from_status(status));
    let (status, message) = code.details();
    // Never forward a framework or driver error body. Retain protocol headers such as Allow.
    let mut safe = (
        status,
        Json(ErrorResponse {
            request_id,
            error: ErrorBody { code, message },
        }),
    )
        .into_response();
    for name in [header::ALLOW, header::RETRY_AFTER, header::WWW_AUTHENTICATE] {
        if let Some(value) = response.headers().get(&name) {
            safe.headers_mut().insert(name, value.clone());
        }
    }
    *response = safe;
    Some(code)
}
