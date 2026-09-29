-- PHASE-8.5.3.2.1 (REASONBRAID-DOC-0212): region-routed node delivery.
--
-- Regional routing declared regions and pairs, and no delivery consulted them
-- (PHASE-8.5.3.1, F3). A node runs on a host, and a host is somewhere, so the
-- site gets ONE home region and a host a region. Dispatch then asks the route
-- from home to the host's region before it queues any work.

-- Exactly one home region: a partial unique index allows at most one row with
-- `home`, and the development profile's own region is marked here. A deployment
-- always has `dev-local` (migration 0053 inserts it), so there is always one.
ALTER TABLE site_regions ADD COLUMN home BOOLEAN NOT NULL DEFAULT false;
CREATE UNIQUE INDEX site_regions_one_home ON site_regions (home) WHERE home;
UPDATE site_regions SET home = true WHERE region_id = 'dev-local';

-- A host's region. NULL means the operator has not placed the host, and it is
-- in the home region; a placed host names a declared region.
ALTER TABLE hosts ADD COLUMN region_id TEXT REFERENCES site_regions (region_id);

COMMENT ON COLUMN site_regions.home IS
    'The site''s own region: dispatch routes from it to each node''s host region (PHASE-8.5.3.2.1).';
COMMENT ON COLUMN hosts.region_id IS
    'The declared region this host sits in; NULL is the site''s home region (PHASE-8.5.3.2.1).';
