-- Revalidation refuses a downgrade that would erase an active role or exempt decision.
ALTER TABLE tool_events DROP CONSTRAINT tool_events_action_check,
  ADD CONSTRAINT tool_events_action_check CHECK(action IN ('approved','returned','updated','unlisted','restored'));
ALTER TABLE tool_submissions DROP CONSTRAINT tool_submissions_state_check,
  ADD CONSTRAINT tool_submissions_state_check CHECK(state IN ('pending','approved','returned'));
ALTER TABLE review_events DROP CONSTRAINT review_events_action_check,
  ADD CONSTRAINT review_events_action_check CHECK(action IN ('approved','removed'));
ALTER TABLE recruitment_revisions DROP CONSTRAINT recruitment_revisions_review_check,
  ADD CONSTRAINT recruitment_revisions_review_check CHECK(review IN ('pending','approved','removed'));
ALTER TABLE users DROP CONSTRAINT users_role_check,
  ADD CONSTRAINT users_role_check CHECK(role IN ('member','admin'));
