package wordperch.server.study

import wordperch.server.library.*

import kotlinx.serialization.Serializable
import java.sql.Connection

@Serializable internal data class LocalProviderGrant(val id: String, val name: String, val allowed: Boolean,
                                                     val canSchedule: Boolean = false)
@Serializable internal data class LocalProviderGrantUpdate(val allowed: Boolean, val canSchedule: Boolean? = null)

internal fun canUseProvider(db: Connection, principal: String, profile: String, scheduled: Boolean = false): Boolean =
    db.prepareStatement("SELECT 1 FROM local_provider_grant WHERE principal_id=? AND profile=? AND (?=0 OR can_schedule=1)").use {
        it.setString(1, principal)
        it.setString(2, profile)
        it.setBoolean(3, scheduled)
        it.executeQuery().use { rows -> rows.next() }
    } && registryPluginChosen(db, principal, profile)

/** A provider from a registry plugin (#95) serves a reader only once they turned that plugin on. */
internal fun registryPluginChosen(db: Connection, principal: String, profile: String): Boolean {
    if (!profile.startsWith("plugin:")) return true
    val plugin = profile.split(':').getOrNull(1) ?: return true
    return db.prepareStatement("""SELECT NOT EXISTS (SELECT 1 FROM plugin_registry_install WHERE plugin_id=?)
        OR EXISTS (SELECT 1 FROM plugin_reader_choice WHERE principal_id=? AND plugin_id=?)""").use {
        it.setString(1, plugin); it.setString(2, principal); it.setString(3, plugin)
        it.executeQuery().use { rows -> rows.next() && rows.getInt(1) == 1 }
    }
}

internal fun providerGrants(db: Connection, source: String, profile: String): List<LocalProviderGrant> =
    db.prepareStatement("""
        SELECT r.id,r.name,g.principal_id IS NOT NULL,g.can_schedule FROM library_reader r
        LEFT JOIN local_provider_grant g ON g.principal_id=r.id AND g.profile=?
        WHERE r.connection_id=? AND r.active=1 ORDER BY lower(r.name),r.id
    """).use {
        it.setString(1, profile)
        it.setString(2, source)
        it.executeQuery().use { rows ->
            buildList {
                while (rows.next()) add(LocalProviderGrant(rows.getString(1), rows.getString(2), rows.getBoolean(3), rows.getBoolean(4)))
            }
        }
    }

internal fun changeProviderGrant(db: Connection, source: String, principal: String, profile: String, update: LocalProviderGrantUpdate,
                                 now: Long): LocalProviderGrant {
    val name = db.prepareStatement("SELECT name FROM library_reader WHERE id=? AND connection_id=? AND active=1").use {
        it.setString(1, principal)
        it.setString(2, source)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    } ?: throw ReaderFailure("provider_reader_not_found")
    val schedule = update.allowed && (update.canSchedule ?: canUseProvider(db, principal, profile, scheduled = true))
    if (update.allowed) db.prepareStatement("""
        INSERT INTO local_provider_grant(principal_id,profile,granted_at,can_schedule) VALUES(?,?,?,?)
        ON CONFLICT(principal_id,profile) DO UPDATE SET can_schedule=excluded.can_schedule
    """).use {
        it.setString(1, principal)
        it.setString(2, profile)
        it.setLong(3, now)
        it.setBoolean(4, schedule)
        it.executeUpdate()
    } else {
        db.prepareStatement("DELETE FROM local_provider_grant WHERE principal_id=? AND profile=?").use {
            it.setString(1, principal)
            it.setString(2, profile)
            it.executeUpdate()
        }
    }
    if (!schedule) db.prepareStatement("""
        UPDATE study_prompt_job SET state='cancelled',fence=NULL,reason=?
        WHERE principal_id=? AND profile=? AND state IN ('queued','running') AND (?=0 OR scheduled_at IS NOT NULL)
    """).use {
        it.setString(1, if (update.allowed) "study_schedule_grant_required" else "provider_grant_required")
        it.setString(2, principal)
        it.setString(3, profile)
        it.setBoolean(4, update.allowed)
        it.executeUpdate()
    }
    if (!schedule) {
        // Revocation is permanent for accepted work. Re-granting never revives a job or a schedule.
        db.prepareStatement("""
            UPDATE metadata_job SET state='cancelled',fence=NULL,reason=?,updated_at=?
            WHERE principal_id=? AND provider_profile=? AND state IN ('queued','running')
            AND (?=0 OR batch_id IN (SELECT id FROM metadata_batch WHERE schedule_id IS NOT NULL))
        """).use {
            it.setString(1, if (update.allowed) "study_schedule_grant_required" else "provider_grant_required")
            it.setLong(2, now); it.setString(3, principal); it.setString(4, profile)
            it.setBoolean(5, update.allowed); it.executeUpdate()
        }
        db.prepareStatement("""
            UPDATE metadata_schedule SET paused=1,etag=lower(hex(randomblob(16))),updated_at=?
            WHERE principal_id=? AND provider_profile=? AND paused=0
        """).use {
            it.setLong(1, now); it.setString(2, principal); it.setString(3, profile); it.executeUpdate()
        }
    }
    return LocalProviderGrant(principal, name, update.allowed, schedule)
}
