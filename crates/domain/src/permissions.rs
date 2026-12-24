//! Roles come from Keycloak. Permissions are derived from them here, on every request.
use Permission::*;

macro_rules! permissions {
    ($($variant:ident => $name:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Permission { $($variant),* }

        impl Permission {
            pub const ALL: &'static [Permission] = &[$(Permission::$variant),*];
            pub fn name(self) -> &'static str {
                match self { $(Permission::$variant => $name),* }
            }
        }
    };
}
permissions! {
    ChallengeView => "challenge.view", ChallengeCreate => "challenge.create", ChallengeEdit => "challenge.edit",
    ChallengePublish => "challenge.publish", ChallengeAttempt => "challenge.attempt",
    SubmissionCreate => "submission.create", SubmissionReview => "submission.review",
    AnalyticsView => "analytics.view", AnalyticsResearch => "analytics.research", AuditView => "audit.view",
    LabLaunch => "lab.launch", LabReset => "lab.reset", LabAdmin => "lab.admin",
    CompetitionCreate => "competition.create", CompetitionManage => "competition.manage",
    SkillView => "skill.view", SkillManage => "skill.manage", BadgeView => "badge.view", BadgeManage => "badge.manage",
    PathView => "learning_path.view", PathManage => "learning_path.manage",
    UserView => "user.view", UserManage => "user.manage",
}

/// Holds every permission, including ones added later.
const WILDCARD_ROLE: &str = "sysadmin";

fn granted(role: &str) -> &'static [Permission] {
    match role {
        "faculty" => &[
            ChallengeView,
            ChallengeCreate,
            ChallengeEdit,
            ChallengePublish,
            SubmissionReview,
            AnalyticsView,
            AuditView,
            LabLaunch,
            LabReset,
            LabAdmin,
            CompetitionCreate,
            CompetitionManage,
            SkillView,
            SkillManage,
            BadgeView,
            BadgeManage,
            PathManage,
            PathView,
        ],
        "competition_organizer" => &[
            CompetitionCreate,
            CompetitionManage,
            ChallengeView,
            AnalyticsView,
            SkillView,
            BadgeView,
            PathManage,
            PathView,
        ],
        "lab_admin" => &[LabAdmin, LabLaunch, LabReset, ChallengeView, AnalyticsView, AuditView, SkillView, BadgeView],
        "researcher" => &[AnalyticsView, AnalyticsResearch, ChallengeView, SkillView, BadgeView],
        "student" => {
            &[ChallengeView, ChallengeAttempt, LabLaunch, LabReset, SubmissionCreate, SkillView, BadgeView, PathView]
        }
        _ => &[],
    }
}

pub fn allows(roles: &[String], permission: Permission) -> bool {
    roles.iter().any(|role| role == WILDCARD_ROLE || granted(role).contains(&permission))
}

/// The sorted names shown to the website, which uses them only to hide controls.
pub fn expand(roles: &[String]) -> Vec<&'static str> {
    let mut names: Vec<_> = if roles.iter().any(|role| role == WILDCARD_ROLE) {
        std::iter::once("*").chain(Permission::ALL.iter().map(|p| p.name())).collect()
    } else {
        roles.iter().flat_map(|role| granted(role)).map(|p| p.name()).collect()
    };
    names.sort_unstable();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_grant_only_their_own_permissions() {
        let roles = |names: &[&str]| names.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(allows(&roles(&["student"]), SubmissionCreate));
        assert!(!allows(&roles(&["student"]), ChallengeEdit));
        assert!(!allows(&roles(&["faculty"]), SubmissionCreate));
        assert!(!allows(&roles(&["researcher"]), LabLaunch));
        assert!(allows(&roles(&["unknown", "lab_admin"]), LabAdmin));
        assert!(!allows(&[], ChallengeView));
        assert!(Permission::ALL.iter().all(|p| allows(&roles(&["sysadmin"]), *p)));
        assert_eq!(expand(&roles(&["student", "student"])).len(), 8);
    }
}
