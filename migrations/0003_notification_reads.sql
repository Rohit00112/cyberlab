-- A broadcast is one shared row, so its is_read flag hid it from everyone as soon as one person
-- opened it (D06 in PROJECT_SPEC.md). Read state is now kept for each person.
CREATE TABLE notification_reads (
    notification_id uuid        NOT NULL REFERENCES notifications (id) ON DELETE CASCADE,
    user_id         uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    read_at         timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (notification_id, user_id)
);
CREATE INDEX ix_notification_reads_user ON notification_reads (user_id);
CREATE INDEX ix_notifications_created_at ON notifications (created_at);

-- Old broadcasts that were already marked as read stay read for existing users.
INSERT INTO notification_reads (notification_id, user_id)
SELECT n.id, u.id FROM notifications n CROSS JOIN users u WHERE n.user_id IS NULL AND n.is_read;
