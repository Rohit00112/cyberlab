-- Revoked peers kept their address and key reserved for ever, so the pool of 253 addresses ran out
-- after 253 registrations (D14 in PROJECT_SPEC.md). Only active peers need a unique address and key.
DROP INDEX ix_vpn_peers_allocated_ip;
DROP INDEX ix_vpn_peers_public_key;
CREATE UNIQUE INDEX uq_vpn_peers_active_ip ON vpn_peers (allocated_ip) WHERE is_active;
CREATE UNIQUE INDEX uq_vpn_peers_active_key ON vpn_peers (public_key) WHERE is_active;
