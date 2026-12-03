-- App-wide event log for the admin "Activity log" page: sign-ins (and
-- failed attempts), registrations, account changes, places added / edited /
-- deleted, ratings, saves, invites and admin actions.
--
-- Deliberately self-contained so it can move to its own database later:
-- no foreign keys, and names (actor, subject) are copied in at write time
-- rather than joined, so entries survive the deletion of the account or
-- place they mention. `id` is monotonic and doubles as the pagination
-- cursor. Event type / category strings are defined in
-- `shared::events::{EventType, EventCategory}`.
CREATE TABLE event_log (
    id BIGSERIAL PRIMARY KEY,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    category TEXT NOT NULL,
    event_type TEXT NOT NULL,
    actor_id UUID,
    actor_name TEXT NOT NULL DEFAULT '',
    subject_type TEXT NOT NULL DEFAULT '',
    subject_id TEXT NOT NULL DEFAULT '',
    subject_name TEXT NOT NULL DEFAULT '',
    summary TEXT NOT NULL,
    details JSONB NOT NULL DEFAULT '{}',
    ip TEXT NOT NULL DEFAULT '',
    user_agent TEXT NOT NULL DEFAULT ''
);

CREATE INDEX idx_event_log_category ON event_log (category, id DESC);
CREATE INDEX idx_event_log_type ON event_log (event_type, id DESC);
CREATE INDEX idx_event_log_actor ON event_log (actor_id, id DESC);

-- Back-fill from the history the app already kept, oldest first so ids
-- follow time order. Marked {"backfilled": true}; no IP / user agent.
INSERT INTO event_log (created_at, category, event_type, actor_id, actor_name,
                       subject_type, subject_id, subject_name, summary, details)
SELECT created_at, category, event_type, actor_id, coalesce(actor_name, ''),
       subject_type, subject_id, coalesce(subject_name, ''), summary,
       '{"backfilled": true}'::jsonb
FROM (
    -- Accounts created.
    SELECT u.created_at, 'sign_in' AS category,
           CASE WHEN u.password_hash IS NULL AND u.google_sub IS NOT NULL
                THEN 'google_registered' ELSE 'registered' END AS event_type,
           u.id AS actor_id, u.username AS actor_name,
           'user' AS subject_type, u.id::text AS subject_id, u.username AS subject_name,
           'Created account ' || u.username AS summary
    FROM users u

    UNION ALL
    -- Logins, failed logins, account changes, invite removals.
    SELECT a.created_at,
           CASE
               WHEN a.activity_type IN ('login', 'failed_login') THEN 'sign_in'
               WHEN a.activity_type = 'invite_deleted' THEN 'invite'
               WHEN a.actor_id IS DISTINCT FROM a.user_id THEN 'admin'
               ELSE 'account'
           END,
           CASE
               WHEN a.activity_type = 'login' THEN 'login'
               WHEN a.activity_type = 'failed_login' THEN 'login_failed'
               WHEN a.activity_type = 'invite_deleted' THEN 'invite_deleted'
               WHEN a.actor_id IS DISTINCT FROM a.user_id THEN 'admin_user_edited'
               WHEN a.field = 'password' THEN 'password_changed'
               WHEN a.field = 'google_unlink' THEN 'google_unlinked'
               ELSE 'profile_changed'
           END,
           a.actor_id, actor.username,
           'user', a.user_id::text, target.username,
           CASE
               WHEN a.activity_type = 'login' THEN 'Signed in'
               WHEN a.activity_type = 'failed_login' THEN 'Failed sign-in: wrong password'
               WHEN a.activity_type = 'invite_deleted'
                   THEN 'Removed expired invite for ' || a.old_value
               ELSE
                   CASE WHEN a.actor_id IS DISTINCT FROM a.user_id
                        THEN 'Edited user ' || target.username || ': ' ELSE '' END
                   || CASE
                          WHEN a.field = 'password' THEN 'Password changed'
                          WHEN a.field = 'google_unlink' THEN 'Unlinked Google account'
                          WHEN a.field = 'is_admin' THEN 'Admin '
                              || CASE WHEN a.old_value = 'true' THEN 'Yes' ELSE 'No' END || ' → '
                              || CASE WHEN a.new_value = 'true' THEN 'Yes' ELSE 'No' END
                          ELSE CASE a.field
                                   WHEN 'username' THEN 'Username'
                                   WHEN 'given_name' THEN 'Given name'
                                   WHEN 'family_name' THEN 'Family name'
                                   ELSE a.field END
                               || ': ' || CASE WHEN trim(a.old_value) = '' THEN '(empty)' ELSE a.old_value END
                               || ' → ' || CASE WHEN trim(a.new_value) = '' THEN '(empty)' ELSE a.new_value END
                      END
           END
    FROM user_activity a
    JOIN users target ON target.id = a.user_id
    LEFT JOIN users actor ON actor.id = a.actor_id

    UNION ALL
    -- Places added (or promoted from OpenStreetMap).
    SELECT p.created_at, 'place',
           CASE WHEN p.source = 'overpass' THEN 'place_promoted' ELSE 'place_created' END,
           p.user_id, u.username,
           'place', p.id::text, p.name,
           'Added ' || p.name || CASE WHEN p.source = 'overpass' THEN ' from OpenStreetMap' ELSE '' END
    FROM places p LEFT JOIN users u ON u.id = p.user_id

    UNION ALL
    -- Places deleted.
    SELECT p.deleted_at, 'place', 'place_deleted',
           p.deleted_by, u.username,
           'place', p.id::text, p.name,
           'Deleted ' || p.name
    FROM places p LEFT JOIN users u ON u.id = p.deleted_by
    WHERE p.deleted_at IS NOT NULL

    UNION ALL
    -- Place edits: one event per save (all fields changed together share
    -- the transaction's timestamp).
    SELECT e.created_at, 'place', 'place_edited',
           e.user_id, min(u.username),
           'place', e.place_id::text, min(p.name),
           'Edited ' || min(p.name) || ' — ' || string_agg(
               CASE e.field
                   WHEN 'name' THEN 'Name'
                   WHEN 'place_type' THEN 'Type'
                   WHEN 'location' THEN 'Location'
                   WHEN 'address' THEN 'Address'
                   WHEN 'door_ft' THEN 'Bathroom distance (ft)'
                   WHEN 'door_note' THEN 'Bathroom directions'
                   WHEN 'parking' THEN 'Parking'
                   WHEN 'purchase_required' THEN 'Purchase required'
                   WHEN 'code_required' THEN 'Code required'
                   WHEN 'amenities' THEN 'Amenities'
                   WHEN 'hours' THEN 'Hours'
                   ELSE e.field
               END
               || ': ' || CASE WHEN trim(e.old_value) = '' THEN '(empty)' ELSE e.old_value END
               || ' → ' || CASE WHEN trim(e.new_value) = '' THEN '(empty)' ELSE e.new_value END,
               '; ' ORDER BY e.field)
    FROM place_edits e
    JOIN places p ON p.id = e.place_id
    LEFT JOIN users u ON u.id = e.user_id
    GROUP BY e.place_id, e.user_id, e.created_at

    UNION ALL
    -- Ratings.
    SELECT r.created_at, 'rating', 'rating_posted',
           r.user_id, u.username,
           'place', r.place_id::text, p.name,
           'Rated ' || p.name || ' — cleanliness ' || r.clean || '/5'
               || coalesce(', coffee ' || r.coffee || '/5', '')
               || coalesce(', food ' || r.food || '/5', '')
    FROM reviews r
    JOIN places p ON p.id = r.place_id
    LEFT JOIN users u ON u.id = r.user_id

    UNION ALL
    -- Invites issued.
    SELECT i.created_at, 'invite', 'invite_created',
           i.inviter_id, u.username,
           'invite', i.code, i.name,
           'Created invite' || CASE WHEN i.name <> '' THEN ' for ' || i.name ELSE '' END
    FROM invitations i LEFT JOIN users u ON u.id = i.inviter_id
) history
ORDER BY created_at;
