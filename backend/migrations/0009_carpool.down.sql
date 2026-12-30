-- Refuse to discard any historical itinerary, including archived trips.
LOCK TABLE recruitment_revisions IN ACCESS EXCLUSIVE MODE;
DO $$
BEGIN
    IF EXISTS (SELECT FROM recruitment_revisions WHERE category='carpool') THEN
        RAISE EXCEPTION 'cannot revert a populated carpool module';
    END IF;
END $$;
DROP INDEX carpool_departures;
ALTER TABLE recruitment_revisions
    DROP CONSTRAINT recruitment_ride_details,
    DROP CONSTRAINT recruitment_revisions_category_check,
    DROP COLUMN ride_origin, DROP COLUMN ride_destination,
    DROP COLUMN ride_mode, DROP COLUMN ride_cost,
    ADD CONSTRAINT recruitment_revisions_category_check
        CHECK (category IN ('competition','project','study'));
