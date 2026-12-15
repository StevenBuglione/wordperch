package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

/** All changes live in the current review session. Back cancels the pending step first. */
@Composable
internal fun Journey.confirm(label: String, detail: String, done: String, accept: () -> Unit = {}) {
    when {
        enabled("done:$label") -> Item(done, "Undo", WpIcons.rotateCcw) { toggle("done:$label") }
        confirmation == label -> {
            Quote(label, detail)
            Action(WpIcons.check,"Confirm") {
                confirmation = null
                toggle("done:$label")
                accept()
            }
            Action(WpIcons.x,"Cancel") { confirmation = null }
        }
        else -> Item(label) { confirmation = label }
    }
}

@Composable
internal fun Operations(c: Conversation, p: Place) {
    val j = c.journey
    check(j.isAdmin)
    when (p) {
        ADMIN -> {
            val split = view.split || view.short
            Column(Modifier.fillMaxWidth().glass(shape).padding(gap),
                verticalArrangement=Arrangement.spacedBy(gap*.5f)) {
                Row(verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(10.dp)) {
                    WpIconView(WpIcons.circleCheck,meta+6,gold)
                    WpText(if(split) "Server online" else "Reading server",bodySize,ink,weight=FontWeight.Medium)
                }
                WpText("2 libraries   ·   2 readers   ·   3 devices",meta,wp.colors.text2)
                Spacer(Modifier.height(4.dp))
                Meter(.38f)
                WpText("38 GB of 100 GB used",meta,wp.colors.text2)
            }
            Section("Needs attention")
            Item("Library scan",if (j.enabled("retryScan")) "Completed" else "One file needs review",WpIcons.library) { if (split) j.selectSection(JOBS) else c.visit(JOBS) }
            Item("Reader feedback",if(j.enabled("done:Send reply")) "Replied" else "One new message",WpIcons.messageCircle) { if (split) j.selectSection(FEEDBACK) else c.visit(FEEDBACK) }
            Section("Quick actions")
            c.to(INVITE,icon=WpIcons.users)
            c.to(LINK_LIBRARY,icon=WpIcons.plus)
        }
        LIBRARIES -> {
            c.to(SOURCES,"Kavita and local books",WpIcons.library)
            c.to(LINK_LIBRARY,icon=WpIcons.plus)
            j.switch("Allow reader accounts")
            j.cycleRow("scan","Scan for changes","Every night","Hourly","Manually")
            c.to(INBOX,icon=WpIcons.download)
            c.to(MATCH,icon=WpIcons.link)
            c.to(ENRICH,icon=WpIcons.penLine)
        }
        READERS -> {
            c.to(INVITE,icon=WpIcons.plus)
            Section("Robin   ·   Reader")
            j.switch("Can borrow books")
            j.switch("May use Intelligence")
            if (j.enabled("May use Intelligence")) j.cycleRow("requests","Daily requests","5","10","20")
            c.to(HIDDEN,"Preview expired access",WpIcons.eye)
            j.confirm("Suspend access","Robin’s books and notes will stay in place.","Access suspended")
        }
        AUTH -> {
            Prose("Keep an administrator sign-in available while testing a new method.")
            j.switch("Allow password sign-in","For readers on this server")
            j.switch("Connect an identity provider","OpenID Connect")
            if(j.enabled("Connect an identity provider")) {
                j.cycleRow("group","Default group","Readers","Guests")
                c.to(LOGIN,"Try a sign-in",WpIcons.shieldCheck)
            }
        }
        AI_POLICY -> {
            j.switch("Allow personal accounts","Readers choose their own connection")
            j.switch("Prepare books in advance","Uses the sample server allowance")
            j.cycleRow("hours","Scheduled work","Paused","Nightly","Weekends")
            Section("Activity")
            Prose("3 completed   ·   1 refused   ·   No active requests")
            Meter(.3f)
            Item("Agent services","Isolated · Last check passed",WpIcons.server) { j.toggle("runtime") }
            if (j.enabled("runtime")) {
                Prose("Runtime ready. The last request needed a source that wasn’t approved.")
                j.cycleRow("updates","Check for updates","Weekly","Manually")
                j.confirm("Roll back version","Restart the sample service with the previous version.","Previous version selected")
            }
        }
        HOME_POLICY -> {
            j.switch("Feature seasonal collections")
            j.cycleRow("featured","Featured title",*titles.take(3).toTypedArray())
            BookRow(c,listOf(j.pick("featured"),3,4))
            c.to(PERSONALIZE,"Preview reader controls",WpIcons.layoutGrid)
            j.confirm("Publish selection","Readers can still hide this collection.","Selection published")
        }
        REGISTRY -> {
            c.to(PLUGINS,"Manage installed extensions",WpIcons.puzzle)
            j.switch("Check the community registry")
            Section("Available update")
            Prose("Dictionary   ·   1.2\nMay read a selected word. No network access.")
            j.confirm("Install update","Applies to new lookups. The old version can be restored.","Update installed")
        }
        FEEDBACK -> {
            Quote("Robin   ·   Today","Could we add a shelf for short books?")
            Field(j.feedback,"Reply to Robin",4,WpIcons.messageCircle)
            if (j.feedback.text.isNotBlank()) j.confirm("Send reply","Share this reply with Robin only.","Replied")
            j.switch("Mark resolved")
        }
        JOBS -> {
            val fixed = j.enabled("retryScan")
            Item("Scan library",if(fixed) "Completed · 8 books" else "Stopped at book 7 of 8",WpIcons.library) { j.toggle("details") }
            Meter(if(fixed) 1f else .875f)
            if(j.enabled("details") && !fixed) Prose("Orchard.epub was still being copied. Wait for it to finish before retrying.")
            if(!fixed) Action(WpIcons.refreshCw,"Retry scan",true) { j.toggle("retryScan") }
            Section("Scheduled")
            j.switch("Pause nightly tasks")
            j.cycleRow("scan","Library scan","Every night","Hourly","Manually")
        }
        KEYS -> {
            Prose("Issue access to one app at a time. This preview never creates or displays a secret.")
            j.cycleRow("scopeKey","Access","Library titles","Highlights","Reading progress")
            j.cycleRow("lifetime","Expires in","7 days","30 days","90 days")
            j.confirm("Create app key","Use the selected permissions and expiry for a sample key.","Sample key created")
            Section("Reading tracker")
            j.confirm("Revoke key","The tracker will lose access. Your notes stay here.","Key revoked")
        }
        HOST -> {
            Section("Server name")
            Field(j.serverName,"Library name",icon=WpIcons.server)
            j.switch("Allow household loans")
            j.cycleRow("cache","Offline storage limit","10 GB","25 GB","50 GB")
            j.switch("Keep a recovery copy")
            c.to(FIX,icon=WpIcons.info)
        }
        else -> error("Unknown admin page $p")
    }
}
