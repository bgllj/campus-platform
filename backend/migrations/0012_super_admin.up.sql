-- This migration follows 0011_tool_modules and changes constraints only.
-- Existing accounts, submissions and revisions keep their current status.
ALTER TABLE users DROP CONSTRAINT users_role_check,
  ADD CONSTRAINT users_role_check CHECK(role IN ('member','admin','super_admin'));
ALTER TABLE recruitment_revisions DROP CONSTRAINT recruitment_revisions_review_check,
  ADD CONSTRAINT recruitment_revisions_review_check CHECK(review IN ('pending','approved','removed','exempt'));
ALTER TABLE review_events DROP CONSTRAINT review_events_action_check,
  ADD CONSTRAINT review_events_action_check CHECK(action IN ('approved','removed','exempt'));
ALTER TABLE tool_submissions DROP CONSTRAINT tool_submissions_state_check,
  ADD CONSTRAINT tool_submissions_state_check CHECK(state IN ('pending','approved','returned','exempt'));
ALTER TABLE tool_events DROP CONSTRAINT tool_events_action_check,
  ADD CONSTRAINT tool_events_action_check CHECK(action IN ('approved','returned','updated','unlisted','restored','exempt','self_updated'));
