-- The departure time is the application deadline. Keep a complete route on
-- each immutable revision so moderation can refer to the version reported.
ALTER TABLE recruitment_revisions
    DROP CONSTRAINT recruitment_revisions_category_check,
    ADD COLUMN ride_origin text,
    ADD COLUMN ride_destination text,
    ADD COLUMN ride_mode text,
    ADD COLUMN ride_cost integer,
    ADD CONSTRAINT recruitment_revisions_category_check
        CHECK (category IN ('competition','project','study','carpool')),
    ADD CONSTRAINT recruitment_ride_details CHECK (
        CASE WHEN category = 'carpool' THEN
            ride_origin IS NOT NULL AND ride_destination IS NOT NULL
            AND char_length(btrim(ride_origin)) BETWEEN 1 AND 24
            AND char_length(btrim(ride_destination)) BETWEEN 1 AND 24
            AND lower(btrim(ride_origin)) <> lower(btrim(ride_destination))
            AND ride_mode IS NOT NULL AND ride_mode IN ('taxi','car')
            AND (ride_cost IS NULL OR ride_cost BETWEEN 0 AND 999)
            AND capacity_snapshot BETWEEN 2 AND 7
        ELSE
            ride_origin IS NULL AND ride_destination IS NULL
            AND ride_mode IS NULL AND ride_cost IS NULL
        END
    );
CREATE INDEX carpool_departures ON recruitment_revisions(deadline, team_id)
    WHERE category='carpool';
