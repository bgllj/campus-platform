BEGIN;
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO ca_app;
GRANT SELECT ON ALL TABLES IN SCHEMA public TO ca_app;
GRANT INSERT, UPDATE ON users,verification_codes,sessions,avatar_cache,club_profile,activities,
    activity_registrations,teams,chat_rooms,team_memberships,recruitments,recruitment_revisions,
    team_modules,tool_modules,applications,notifications,comments,comment_likes,reports,idempotency_keys,chat_messages,
    chat_reports,tool_submissions,tools,tool_feedback,case_files,sanctions TO ca_app;
GRANT INSERT ON audit_events,review_events,tool_events TO ca_app;
GRANT DELETE ON sessions,verification_codes,avatar_cache,activity_registrations,comment_likes,
    idempotency_keys,chat_messages,chat_reports,tool_modules TO ca_app;
GRANT USAGE ON ALL SEQUENCES IN SCHEMA public TO ca_app;
COMMIT;
