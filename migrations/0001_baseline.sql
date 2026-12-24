-- The schema of the last Python release (Alembic revision b7a91c2e5f60), taken with pg_dump.
-- Databases that already have it are marked as migrated without running this file.

CREATE TABLE announcements (
    id uuid NOT NULL,
    title character varying(200) NOT NULL,
    body text NOT NULL,
    author_id uuid,
    target character varying(120) DEFAULT 'all'::character varying NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE audit_logs (
    id uuid NOT NULL,
    event character varying(64) NOT NULL,
    user_id uuid,
    target_id character varying(120),
    ip_address character varying(45),
    details json,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE badges (
    id uuid NOT NULL,
    code character varying(64) NOT NULL,
    name character varying(120) NOT NULL,
    description text,
    criteria json NOT NULL,
    icon character varying(32),
    skill_id uuid,
    is_active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE challenge_skills (
    id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    skill_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE challenges (
    id uuid NOT NULL,
    slug character varying(120) NOT NULL,
    title character varying(200) NOT NULL,
    description text NOT NULL,
    instructions text,
    category character varying(32) NOT NULL,
    difficulty character varying(16) NOT NULL,
    points integer NOT NULL,
    estimated_minutes integer,
    skills json,
    prerequisites json,
    hints json,
    flag_hash character varying(64),
    flag_format character varying(120),
    environment_type character varying(32) NOT NULL,
    author_id uuid,
    status character varying(16) NOT NULL,
    version integer NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    hint_penalty integer NOT NULL,
    lab_config json,
    difficulty_score double precision DEFAULT 0.2 NOT NULL,
    difficulty_scored_at_count integer DEFAULT 0 NOT NULL,
    template_version_id uuid
);

CREATE TABLE competition_challenges (
    id uuid NOT NULL,
    competition_id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    points integer,
    "position" integer NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE competition_participants (
    id uuid NOT NULL,
    competition_id uuid NOT NULL,
    user_id uuid NOT NULL,
    team_id uuid,
    joined_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE competitions (
    id uuid NOT NULL,
    slug character varying(120) NOT NULL,
    title character varying(200) NOT NULL,
    description text,
    rules text,
    status character varying(16) NOT NULL,
    start_at timestamp with time zone,
    end_at timestamp with time zone,
    registration_ends_at timestamp with time zone,
    allow_teams boolean NOT NULL,
    max_team_size integer NOT NULL,
    scoring_mode character varying(16) NOT NULL,
    freeze_leaderboard boolean NOT NULL,
    frozen_at timestamp with time zone,
    created_by uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE compute_nodes (
    id uuid NOT NULL,
    name character varying(120) NOT NULL,
    hostname character varying(255) NOT NULL,
    provider_type character varying(32) DEFAULT 'docker'::character varying NOT NULL,
    api_endpoint character varying(512),
    total_cpu_cores double precision DEFAULT '4'::double precision NOT NULL,
    total_memory_mb integer DEFAULT 8192 NOT NULL,
    total_disk_gb integer DEFAULT 100 NOT NULL,
    allocated_cpu_cores double precision DEFAULT '0'::double precision NOT NULL,
    allocated_memory_mb integer DEFAULT 0 NOT NULL,
    allocated_disk_gb integer DEFAULT 0 NOT NULL,
    max_instances integer DEFAULT 20 NOT NULL,
    active_instances integer DEFAULT 0 NOT NULL,
    status character varying(32) DEFAULT 'online'::character varying NOT NULL,
    is_cordoned boolean DEFAULT false NOT NULL,
    is_drained boolean DEFAULT false NOT NULL,
    last_heartbeat_at timestamp with time zone,
    metadata_json json,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE hint_reveals (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    hint_index integer NOT NULL,
    revealed_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE lab_instances (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    status character varying(16) NOT NULL,
    container_id character varying(128),
    container_name character varying(128),
    network_name character varying(128),
    connection_hint text,
    expires_at timestamp with time zone,
    error_message text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    flag_hash character varying(64),
    flag_path character varying(255),
    provider character varying(16) DEFAULT 'docker'::character varying NOT NULL,
    provider_ref character varying(255)
);

CREATE TABLE learning_path_steps (
    id uuid NOT NULL,
    learning_path_id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    step_order integer NOT NULL
);

CREATE TABLE learning_paths (
    id uuid NOT NULL,
    slug character varying(120) NOT NULL,
    title character varying(200) NOT NULL,
    description text,
    is_published boolean DEFAULT false NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE machine_template_versions (
    id uuid NOT NULL,
    template_id uuid NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    config_snapshot json NOT NULL,
    image_ref character varying(512),
    image_hash character varying(128),
    build_log text,
    artifact_manifest json,
    status character varying(16) DEFAULT 'building'::character varying NOT NULL,
    validation_result json,
    validated_at timestamp with time zone,
    published_at timestamp with time zone,
    created_by uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE machine_templates (
    id uuid NOT NULL,
    slug character varying(120) NOT NULL,
    title character varying(200) NOT NULL,
    description text DEFAULT ''::text NOT NULL,
    category character varying(64) DEFAULT 'general'::character varying NOT NULL,
    difficulty character varying(16) DEFAULT 'intermediate'::character varying NOT NULL,
    os_type character varying(32) DEFAULT 'linux'::character varying NOT NULL,
    architecture character varying(16) DEFAULT 'x86_64'::character varying NOT NULL,
    base_image character varying(512) NOT NULL,
    services json,
    challenge_modules json,
    resource_spec json,
    network_policy json,
    exposure_policy character varying(16) DEFAULT 'vpn_only'::character varying NOT NULL,
    flag_definitions json,
    hint_config json,
    max_lease_minutes integer DEFAULT 120 NOT NULL,
    estimated_minutes integer,
    tags json,
    prerequisites json,
    status character varying(16) DEFAULT 'draft'::character varying NOT NULL,
    author_id uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE notifications (
    id uuid NOT NULL,
    user_id uuid,
    title character varying(200) NOT NULL,
    body text NOT NULL,
    link character varying(500),
    is_read boolean DEFAULT false NOT NULL,
    source character varying(32) DEFAULT 'system'::character varying NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE provisioning_jobs (
    id uuid NOT NULL,
    lab_instance_id uuid NOT NULL,
    user_id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    idempotency_key character varying(128),
    status character varying(16) DEFAULT 'pending'::character varying NOT NULL,
    worker_id character varying(128),
    celery_task_id character varying(128),
    compute_node_id uuid,
    attempt integer DEFAULT 1 NOT NULL,
    max_attempts integer DEFAULT 3 NOT NULL,
    config json,
    error_details json,
    started_at timestamp with time zone,
    completed_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE proxmox_sdn_leases (
    vnet character varying(8) NOT NULL,
    user_id uuid NOT NULL,
    assigned_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE recommendation_logs (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    source character varying(16) DEFAULT 'adaptive'::character varying NOT NULL,
    generated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE research_datasets (
    id uuid NOT NULL,
    name character varying(120) NOT NULL,
    description text,
    kind character varying(32) NOT NULL,
    pseudonymized boolean DEFAULT true NOT NULL,
    row_count integer DEFAULT 0 NOT NULL,
    file_ref character varying(255),
    created_by uuid,
    expires_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE research_experiments (
    id uuid NOT NULL,
    name character varying(120) NOT NULL,
    description text,
    model_ref character varying(120) NOT NULL,
    params json,
    metrics json,
    status character varying(16) DEFAULT 'queued'::character varying NOT NULL,
    created_by uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE resource_reservations (
    id uuid NOT NULL,
    compute_node_id uuid NOT NULL,
    job_id uuid,
    lab_instance_id uuid,
    cpu_cores double precision NOT NULL,
    memory_mb integer NOT NULL,
    disk_gb integer DEFAULT 5 NOT NULL,
    status character varying(16) DEFAULT 'reserved'::character varying NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE score_events (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    competition_id uuid,
    challenge_id uuid,
    event_type character varying(32) NOT NULL,
    points integer NOT NULL,
    current_total integer NOT NULL,
    is_first_blood boolean DEFAULT false NOT NULL,
    is_frozen boolean DEFAULT false NOT NULL,
    recorded_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE skills (
    id uuid NOT NULL,
    slug character varying(80) NOT NULL,
    name character varying(120) NOT NULL,
    description text,
    parent_id uuid,
    icon character varying(32),
    is_active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE submissions (
    id uuid NOT NULL,
    challenge_id uuid NOT NULL,
    user_id uuid NOT NULL,
    is_correct boolean NOT NULL,
    earned_points integer NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE team_members (
    id uuid NOT NULL,
    team_id uuid NOT NULL,
    user_id uuid NOT NULL,
    role character varying(16) NOT NULL,
    joined_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE teams (
    id uuid NOT NULL,
    competition_id uuid NOT NULL,
    name character varying(120) NOT NULL,
    created_by uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE user_badges (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    badge_id uuid NOT NULL,
    earned_at timestamp with time zone DEFAULT now() NOT NULL,
    evidence json
);

CREATE TABLE user_skill_profiles (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    skill_id uuid NOT NULL,
    competency_level double precision DEFAULT 0.0 NOT NULL,
    last_updated timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE users (
    id uuid NOT NULL,
    keycloak_sub character varying(64) NOT NULL,
    email character varying(320),
    display_name character varying(150),
    is_active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    roles json
);

CREATE TABLE vpn_peers (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    public_key character varying(64) NOT NULL,
    preshared_key_hash character varying(128),
    allocated_ip character varying(64) NOT NULL,
    is_active boolean DEFAULT true NOT NULL,
    allowed_subnets json,
    handshake_at timestamp with time zone,
    tx_bytes bigint DEFAULT '0'::bigint NOT NULL,
    rx_bytes bigint DEFAULT '0'::bigint NOT NULL,
    expires_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

ALTER TABLE ONLY announcements
    ADD CONSTRAINT announcements_pkey PRIMARY KEY (id);

ALTER TABLE ONLY audit_logs
    ADD CONSTRAINT audit_logs_pkey PRIMARY KEY (id);

ALTER TABLE ONLY badges
    ADD CONSTRAINT badges_code_key UNIQUE (code);

ALTER TABLE ONLY badges
    ADD CONSTRAINT badges_pkey PRIMARY KEY (id);

ALTER TABLE ONLY challenge_skills
    ADD CONSTRAINT challenge_skills_pkey PRIMARY KEY (id);

ALTER TABLE ONLY challenges
    ADD CONSTRAINT challenges_pkey PRIMARY KEY (id);

ALTER TABLE ONLY competition_challenges
    ADD CONSTRAINT competition_challenges_pkey PRIMARY KEY (id);

ALTER TABLE ONLY competition_participants
    ADD CONSTRAINT competition_participants_pkey PRIMARY KEY (id);

ALTER TABLE ONLY competitions
    ADD CONSTRAINT competitions_pkey PRIMARY KEY (id);

ALTER TABLE ONLY competitions
    ADD CONSTRAINT competitions_slug_key UNIQUE (slug);

ALTER TABLE ONLY compute_nodes
    ADD CONSTRAINT compute_nodes_pkey PRIMARY KEY (id);

ALTER TABLE ONLY hint_reveals
    ADD CONSTRAINT hint_reveals_pkey PRIMARY KEY (id);

ALTER TABLE ONLY lab_instances
    ADD CONSTRAINT lab_instances_pkey PRIMARY KEY (id);

ALTER TABLE ONLY learning_path_steps
    ADD CONSTRAINT learning_path_steps_pkey PRIMARY KEY (id);

ALTER TABLE ONLY learning_paths
    ADD CONSTRAINT learning_paths_pkey PRIMARY KEY (id);

ALTER TABLE ONLY machine_template_versions
    ADD CONSTRAINT machine_template_versions_pkey PRIMARY KEY (id);

ALTER TABLE ONLY machine_templates
    ADD CONSTRAINT machine_templates_pkey PRIMARY KEY (id);

ALTER TABLE ONLY notifications
    ADD CONSTRAINT notifications_pkey PRIMARY KEY (id);

ALTER TABLE ONLY provisioning_jobs
    ADD CONSTRAINT provisioning_jobs_pkey PRIMARY KEY (id);

ALTER TABLE ONLY proxmox_sdn_leases
    ADD CONSTRAINT proxmox_sdn_leases_pkey PRIMARY KEY (vnet);

ALTER TABLE ONLY recommendation_logs
    ADD CONSTRAINT recommendation_logs_pkey PRIMARY KEY (id);

ALTER TABLE ONLY research_datasets
    ADD CONSTRAINT research_datasets_pkey PRIMARY KEY (id);

ALTER TABLE ONLY research_experiments
    ADD CONSTRAINT research_experiments_pkey PRIMARY KEY (id);

ALTER TABLE ONLY resource_reservations
    ADD CONSTRAINT resource_reservations_pkey PRIMARY KEY (id);

ALTER TABLE ONLY score_events
    ADD CONSTRAINT score_events_pkey PRIMARY KEY (id);

ALTER TABLE ONLY skills
    ADD CONSTRAINT skills_pkey PRIMARY KEY (id);

ALTER TABLE ONLY skills
    ADD CONSTRAINT skills_slug_key UNIQUE (slug);

ALTER TABLE ONLY submissions
    ADD CONSTRAINT submissions_pkey PRIMARY KEY (id);

ALTER TABLE ONLY team_members
    ADD CONSTRAINT team_members_pkey PRIMARY KEY (id);

ALTER TABLE ONLY teams
    ADD CONSTRAINT teams_pkey PRIMARY KEY (id);

ALTER TABLE ONLY user_badges
    ADD CONSTRAINT user_badges_pkey PRIMARY KEY (id);

ALTER TABLE ONLY user_skill_profiles
    ADD CONSTRAINT user_skill_profiles_pkey PRIMARY KEY (id);

ALTER TABLE ONLY users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);

ALTER TABLE ONLY vpn_peers
    ADD CONSTRAINT vpn_peers_pkey PRIMARY KEY (id);

CREATE INDEX ix_audit_logs_created_at ON audit_logs USING btree (created_at);

CREATE INDEX ix_audit_logs_event ON audit_logs USING btree (event);

CREATE INDEX ix_audit_logs_target_id ON audit_logs USING btree (target_id);

CREATE INDEX ix_audit_logs_user_id ON audit_logs USING btree (user_id);

CREATE UNIQUE INDEX ix_badges_code ON badges USING btree (code);

CREATE INDEX ix_challenges_author_id ON challenges USING btree (author_id);

CREATE UNIQUE INDEX ix_challenges_slug ON challenges USING btree (slug);

CREATE INDEX ix_challenges_template_version_id ON challenges USING btree (template_version_id);

CREATE UNIQUE INDEX ix_compute_nodes_name ON compute_nodes USING btree (name);

CREATE INDEX ix_compute_nodes_status ON compute_nodes USING btree (status);

CREATE INDEX ix_hint_reveals_challenge_id ON hint_reveals USING btree (challenge_id);

CREATE INDEX ix_hint_reveals_user_id ON hint_reveals USING btree (user_id);

CREATE INDEX ix_lab_instances_user_status ON lab_instances USING btree (user_id, status);

CREATE INDEX ix_learning_path_step_order ON learning_path_steps USING btree (learning_path_id, step_order);

CREATE UNIQUE INDEX ix_learning_paths_slug ON learning_paths USING btree (slug);

CREATE INDEX ix_machine_template_versions_template_id ON machine_template_versions USING btree (template_id);

CREATE UNIQUE INDEX ix_machine_templates_slug ON machine_templates USING btree (slug);

CREATE INDEX ix_notifications_user_read ON notifications USING btree (user_id, is_read);

CREATE INDEX ix_provisioning_jobs_celery_task_id ON provisioning_jobs USING btree (celery_task_id);

CREATE UNIQUE INDEX ix_provisioning_jobs_idempotency_key ON provisioning_jobs USING btree (idempotency_key);

CREATE INDEX ix_provisioning_jobs_lab ON provisioning_jobs USING btree (lab_instance_id);

CREATE INDEX ix_provisioning_jobs_status ON provisioning_jobs USING btree (status);

CREATE INDEX ix_proxmox_sdn_leases_user_id ON proxmox_sdn_leases USING btree (user_id);

CREATE INDEX ix_recommendation_logs_challenge ON recommendation_logs USING btree (challenge_id);

CREATE INDEX ix_recommendation_logs_user_date ON recommendation_logs USING btree (user_id, generated_at);

CREATE INDEX ix_resource_reservations_node ON resource_reservations USING btree (compute_node_id);

CREATE INDEX ix_resource_reservations_status ON resource_reservations USING btree (status);

CREATE INDEX ix_score_events_competition_id ON score_events USING btree (competition_id);

CREATE INDEX ix_score_events_recorded_at ON score_events USING btree (recorded_at);

CREATE INDEX ix_score_events_user_id ON score_events USING btree (user_id);

CREATE UNIQUE INDEX ix_skills_slug ON skills USING btree (slug);

CREATE INDEX ix_submissions_challenge_id ON submissions USING btree (challenge_id);

CREATE INDEX ix_submissions_created_at ON submissions USING btree (created_at);

CREATE INDEX ix_submissions_user_id ON submissions USING btree (user_id);

CREATE INDEX ix_teams_competition_id ON teams USING btree (competition_id);

CREATE INDEX ix_user_skill_profiles_skill_id ON user_skill_profiles USING btree (skill_id);

CREATE INDEX ix_user_skill_profiles_user_id ON user_skill_profiles USING btree (user_id);

CREATE INDEX ix_users_email ON users USING btree (email);

CREATE UNIQUE INDEX ix_users_keycloak_sub ON users USING btree (keycloak_sub);

CREATE UNIQUE INDEX ix_vpn_peers_allocated_ip ON vpn_peers USING btree (allocated_ip);

CREATE UNIQUE INDEX ix_vpn_peers_public_key ON vpn_peers USING btree (public_key);

CREATE INDEX ix_vpn_peers_user_id ON vpn_peers USING btree (user_id);

CREATE UNIQUE INDEX uq_challenge_skill ON challenge_skills USING btree (challenge_id, skill_id);

CREATE UNIQUE INDEX uq_competition_challenge ON competition_challenges USING btree (competition_id, challenge_id);

CREATE UNIQUE INDEX uq_competition_participant ON competition_participants USING btree (competition_id, user_id);

CREATE UNIQUE INDEX uq_hint_reveal ON hint_reveals USING btree (user_id, challenge_id, hint_index);

CREATE UNIQUE INDEX uq_learning_path_challenge ON learning_path_steps USING btree (learning_path_id, challenge_id);

CREATE UNIQUE INDEX uq_submissions_correct ON submissions USING btree (challenge_id, user_id) WHERE is_correct;

CREATE UNIQUE INDEX uq_team_member ON team_members USING btree (team_id, user_id);

CREATE UNIQUE INDEX uq_user_badge ON user_badges USING btree (user_id, badge_id);

CREATE UNIQUE INDEX uq_user_skill_profile ON user_skill_profiles USING btree (user_id, skill_id);

ALTER TABLE ONLY announcements
    ADD CONSTRAINT announcements_author_id_fkey FOREIGN KEY (author_id) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY audit_logs
    ADD CONSTRAINT audit_logs_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY badges
    ADD CONSTRAINT badges_skill_id_fkey FOREIGN KEY (skill_id) REFERENCES skills(id) ON DELETE SET NULL;

ALTER TABLE ONLY challenge_skills
    ADD CONSTRAINT challenge_skills_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY challenge_skills
    ADD CONSTRAINT challenge_skills_skill_id_fkey FOREIGN KEY (skill_id) REFERENCES skills(id) ON DELETE CASCADE;

ALTER TABLE ONLY challenges
    ADD CONSTRAINT challenges_author_id_fkey FOREIGN KEY (author_id) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY competition_challenges
    ADD CONSTRAINT competition_challenges_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY competition_challenges
    ADD CONSTRAINT competition_challenges_competition_id_fkey FOREIGN KEY (competition_id) REFERENCES competitions(id) ON DELETE CASCADE;

ALTER TABLE ONLY competition_participants
    ADD CONSTRAINT competition_participants_competition_id_fkey FOREIGN KEY (competition_id) REFERENCES competitions(id) ON DELETE CASCADE;

ALTER TABLE ONLY competition_participants
    ADD CONSTRAINT competition_participants_team_id_fkey FOREIGN KEY (team_id) REFERENCES teams(id) ON DELETE SET NULL;

ALTER TABLE ONLY competition_participants
    ADD CONSTRAINT competition_participants_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY competitions
    ADD CONSTRAINT competitions_created_by_fkey FOREIGN KEY (created_by) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY challenges
    ADD CONSTRAINT fk_challenges_template_version_id FOREIGN KEY (template_version_id) REFERENCES machine_template_versions(id) ON DELETE SET NULL;

ALTER TABLE ONLY hint_reveals
    ADD CONSTRAINT hint_reveals_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY hint_reveals
    ADD CONSTRAINT hint_reveals_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY lab_instances
    ADD CONSTRAINT lab_instances_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY lab_instances
    ADD CONSTRAINT lab_instances_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY learning_path_steps
    ADD CONSTRAINT learning_path_steps_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY learning_path_steps
    ADD CONSTRAINT learning_path_steps_learning_path_id_fkey FOREIGN KEY (learning_path_id) REFERENCES learning_paths(id) ON DELETE CASCADE;

ALTER TABLE ONLY machine_template_versions
    ADD CONSTRAINT machine_template_versions_created_by_fkey FOREIGN KEY (created_by) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY machine_template_versions
    ADD CONSTRAINT machine_template_versions_template_id_fkey FOREIGN KEY (template_id) REFERENCES machine_templates(id) ON DELETE CASCADE;

ALTER TABLE ONLY machine_templates
    ADD CONSTRAINT machine_templates_author_id_fkey FOREIGN KEY (author_id) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY notifications
    ADD CONSTRAINT notifications_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY provisioning_jobs
    ADD CONSTRAINT provisioning_jobs_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY provisioning_jobs
    ADD CONSTRAINT provisioning_jobs_compute_node_id_fkey FOREIGN KEY (compute_node_id) REFERENCES compute_nodes(id) ON DELETE SET NULL;

ALTER TABLE ONLY provisioning_jobs
    ADD CONSTRAINT provisioning_jobs_lab_instance_id_fkey FOREIGN KEY (lab_instance_id) REFERENCES lab_instances(id) ON DELETE CASCADE;

ALTER TABLE ONLY provisioning_jobs
    ADD CONSTRAINT provisioning_jobs_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY recommendation_logs
    ADD CONSTRAINT recommendation_logs_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY recommendation_logs
    ADD CONSTRAINT recommendation_logs_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY research_datasets
    ADD CONSTRAINT research_datasets_created_by_fkey FOREIGN KEY (created_by) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY research_experiments
    ADD CONSTRAINT research_experiments_created_by_fkey FOREIGN KEY (created_by) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY resource_reservations
    ADD CONSTRAINT resource_reservations_compute_node_id_fkey FOREIGN KEY (compute_node_id) REFERENCES compute_nodes(id) ON DELETE CASCADE;

ALTER TABLE ONLY resource_reservations
    ADD CONSTRAINT resource_reservations_job_id_fkey FOREIGN KEY (job_id) REFERENCES provisioning_jobs(id) ON DELETE SET NULL;

ALTER TABLE ONLY resource_reservations
    ADD CONSTRAINT resource_reservations_lab_instance_id_fkey FOREIGN KEY (lab_instance_id) REFERENCES lab_instances(id) ON DELETE SET NULL;

ALTER TABLE ONLY score_events
    ADD CONSTRAINT score_events_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE SET NULL;

ALTER TABLE ONLY score_events
    ADD CONSTRAINT score_events_competition_id_fkey FOREIGN KEY (competition_id) REFERENCES competitions(id) ON DELETE SET NULL;

ALTER TABLE ONLY score_events
    ADD CONSTRAINT score_events_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY skills
    ADD CONSTRAINT skills_parent_id_fkey FOREIGN KEY (parent_id) REFERENCES skills(id) ON DELETE SET NULL;

ALTER TABLE ONLY submissions
    ADD CONSTRAINT submissions_challenge_id_fkey FOREIGN KEY (challenge_id) REFERENCES challenges(id) ON DELETE CASCADE;

ALTER TABLE ONLY submissions
    ADD CONSTRAINT submissions_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY team_members
    ADD CONSTRAINT team_members_team_id_fkey FOREIGN KEY (team_id) REFERENCES teams(id) ON DELETE CASCADE;

ALTER TABLE ONLY team_members
    ADD CONSTRAINT team_members_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY teams
    ADD CONSTRAINT teams_competition_id_fkey FOREIGN KEY (competition_id) REFERENCES competitions(id) ON DELETE CASCADE;

ALTER TABLE ONLY teams
    ADD CONSTRAINT teams_created_by_fkey FOREIGN KEY (created_by) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE ONLY user_badges
    ADD CONSTRAINT user_badges_badge_id_fkey FOREIGN KEY (badge_id) REFERENCES badges(id) ON DELETE CASCADE;

ALTER TABLE ONLY user_badges
    ADD CONSTRAINT user_badges_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY user_skill_profiles
    ADD CONSTRAINT user_skill_profiles_skill_id_fkey FOREIGN KEY (skill_id) REFERENCES skills(id) ON DELETE CASCADE;

ALTER TABLE ONLY user_skill_profiles
    ADD CONSTRAINT user_skill_profiles_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;

ALTER TABLE ONLY vpn_peers
    ADD CONSTRAINT vpn_peers_user_id_fkey FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE;
