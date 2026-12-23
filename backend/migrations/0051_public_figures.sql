-- Which figures of a server check visitors see: cpu, memory, disk, network.
ALTER TABLE services ADD COLUMN public_figures TEXT[] NOT NULL DEFAULT '{}';
