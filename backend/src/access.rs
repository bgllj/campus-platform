//! Trusted actor data must come from the server-side session, never from a request DTO.
use crate::error::ApiError;

/// Optional policy extension. Email verification confers no campus eligibility.
pub trait CampusEligibility {
    fn is_verified_student(&self, actor: Actor) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Member,
    Admin,
    SuperAdmin,
}

#[derive(Clone, Copy)]
pub struct Actor {
    user_id: i64,
    role: Role,
}

#[derive(Clone, Copy)]
pub struct Admin(Actor);

impl Actor {
    pub fn new(user_id: i64, role: Role) -> Result<Self, ApiError> {
        if user_id <= 0 {
            return Err(ApiError::Forbidden);
        }
        Ok(Self { user_id, role })
    }

    pub fn user_id(self) -> i64 {
        self.user_id
    }

    pub fn require_admin(self) -> Result<Admin, ApiError> {
        match self.role {
            Role::Admin | Role::SuperAdmin => Ok(Admin(self)),
            Role::Member => Err(ApiError::Forbidden),
        }
    }

    pub fn is_super(self) -> bool {
        self.role == Role::SuperAdmin
    }
    pub fn require_super(self) -> Result<Admin, ApiError> {
        if self.is_super() {
            Ok(Admin(self))
        } else {
            Err(ApiError::Forbidden)
        }
    }
    pub(crate) fn role_code(self) -> &'static str {
        match self.role {
            Role::Member => "member",
            Role::Admin => "admin",
            Role::SuperAdmin => "super_admin",
        }
    }
    pub fn require_owner(self, owner_id: i64) -> Result<(), ApiError> {
        if self.user_id == owner_id {
            Ok(())
        } else {
            Err(ApiError::NotFound)
        }
    }
}

impl Admin {
    pub fn id(self) -> i64 {
        self.0.user_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_is_not_automatically_resource_owner() -> Result<(), ApiError> {
        let member = Actor::new(1, Role::Member)?;
        assert!(member.require_admin().is_err());
        member.require_owner(1)?;
        let admin = Actor::new(1, Role::Admin)?.require_admin()?;
        assert_eq!(admin.id(), 1);
        assert!(matches!(admin.0.require_owner(2), Err(ApiError::NotFound)));
        Ok(())
    }
}
