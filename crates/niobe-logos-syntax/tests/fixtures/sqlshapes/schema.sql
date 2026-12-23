-- SPDX-License-Identifier: Apache-2.0
-- Copyright (c) Viacheslav Shynkarenko

-- The shapes a drawing holds, in PostgreSQL.

CREATE SCHEMA drawing;

CREATE TYPE drawing.fill AS ENUM ('none', 'solid', 'hatched');

-- A shape on a drawing.
CREATE TABLE drawing.shapes (
    id bigserial PRIMARY KEY,
    "Label" text NOT NULL,
    fill drawing.fill NOT NULL DEFAULT 'none',
    sides integer CHECK (sides >= 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT shapes_label_unique UNIQUE ("Label")
);

CREATE INDEX shapes_by_fill ON drawing.shapes (fill);

CREATE VIEW drawing.polygons AS
    SELECT id, "Label", sides
    FROM drawing.shapes
    WHERE sides > 2;

CREATE MATERIALIZED VIEW drawing.counts AS
    SELECT fill, count(*) AS shapes FROM drawing.shapes GROUP BY fill;

/* The area of a regular polygon
   with the given sides and side length. */
CREATE OR REPLACE FUNCTION drawing.area(sides integer, side double precision)
RETURNS double precision
LANGUAGE sql IMMUTABLE
AS $$
    SELECT sides * side * side / (4 * tan(pi() / sides));
$$;

CREATE FUNCTION drawing.touch() RETURNS trigger
LANGUAGE plpgsql AS $body$
BEGIN
    NEW.created_at := now();
    RETURN NEW;
END;
$body$;

CREATE TRIGGER shapes_touch BEFORE UPDATE ON drawing.shapes
    FOR EACH ROW EXECUTE FUNCTION drawing.touch();

INSERT INTO drawing.shapes ("Label", sides) VALUES ('square', 4);
