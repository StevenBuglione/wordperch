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

/** All providers, identities, devices and import results are examples. No credential fields. */
@Composable
internal fun SetupFlow(c: Conversation, p: Place) {
    val j = c.journey
    val provider = providers[j.provider]
    when (p) {
        JOIN -> Shell(c,"Welcome","Find your library","Choose the reading server you recognize.",WpIcons.server) {
            Item("Home library","Found nearby",WpIcons.library,true) { c.visit(LOGIN) }
            c.to(PAIR_DEVICE,"Use a phone to sign in",WpIcons.tv)
            if (j.isAdmin) c.to(CLAIM,"Set up this server for the first time",WpIcons.plus)
            c.to(FIX,"Server missing?",WpIcons.info)
        }
        CLAIM -> Shell(c,"Setup","Make this library yours","This example uses a one-time code from the server owner.",WpIcons.lock) {
            Field(j.serverName,"Library name",icon=WpIcons.library)
            Item("Where is my code?",icon=WpIcons.info) { j.toggle("ownerHelp") }
            if(j.enabled("ownerHelp")) Prose("Open the server’s setup page on the device where you installed it. If you don’t manage it, ask the owner for an invitation.")
            Action(WpIcons.check,"Use sample code",true) { c.visit(LINK_LIBRARY) }
            c.to(FIX,"I lost access")
        }
        LOGIN -> Shell(c,"Sign in",j.serverName.text.toString(),"Sample profiles only. No passwords are collected.",WpIcons.userRound) {
            listOf("Alex","Robin").forEachIndexed { i,name ->
                Item(name,if(i==0) "Administrator" else "Reader",WpIcons.userRound,i==0) {
                    j.choose("reader",i)
                    c.visit(HOME)
                }
            }
            Item("Continue with an identity provider","Sample sign-in",WpIcons.shieldCheck) { c.visit(PAIR_DEVICE) }
            c.to(JOIN,"Choose another server")
        }
        LINK_LIBRARY -> Shell(c,"Add library","Bring your books","Only the collections you choose appear on Home.",WpIcons.library) {
            j.cycleRow("source","Source","Kavita","Watched folder","Upload","Another reading app")
            if(j.pick("source")==0) {
                j.switch("Include audiobooks","2 titles")
                BookRow(c,listOf(0,3,2))
                Action(WpIcons.check,"Connect sample library",true) { c.visit(SOURCES) }
            } else c.to(INBOX,"Preview the import",WpIcons.download,true)
            if(j.isAdmin) c.to(INVITE,"Invite another reader",WpIcons.users)
            c.to(EMPTY,"Preview an empty collection")
        }
        INVITE -> Shell(c,"Household","Invite a reader","Robin gets a separate profile. Your notes remain private.",WpIcons.users) {
            j.switch("Share the home library",BOOK)
            j.switch("Allow borrowing")
            j.confirm("Create invitation","The invitation can be used once.","Invitation ready")
            if(j.enabled("done:Create invitation")) {
                Quote("Sample code   ·   Valid for 10 minutes","MOSS  82")
                c.to(LOGIN,"Preview Robin’s sign-in",WpIcons.userRound)
            }
        }
        PAIR_DEVICE, AUTH_CODE -> {
            val display = p==PAIR_DEVICE
            val paired = if(display) j.enabled("paired") else j.provider in j.linked
            Shell(c,if(display) "Devices" else "AI accounts",if(paired) "Connected" else if(display) "Link this display" else "Continue with $provider",
                if(paired) "Only this fictional session is linked." else "Match the code on your own device before approving.",WpIcons.smartphone) {
                if(!paired) {
                    Quote("Sample code","MAP  742")
                    Action(WpIcons.shieldCheck,"Simulate approval",true) {
                        if(display) j.toggle("paired") else j.linked.add(j.provider)
                    }
                    if(!display) c.to(EXPIRED,"Try an expired code")
                    Action(WpIcons.x,"Cancel") { c.back() }
                } else {
                    Action(WpIcons.check,"Done",true) { c.visit(if(display) HOME else ACCOUNTS) }
                    if(display) Item("Unpair display") { j.toggle("paired") }
                }
            }
        }
        EXPIRED -> Shell(c,"Sign-in","That code expired","Nothing was connected. Request a fresh code to try again.",WpIcons.hourglass) {
            c.to(AUTH_CODE,icon=WpIcons.refreshCw,first=true,label="Get another code")
            c.to(ACCOUNTS,icon=WpIcons.chevronLeft)
        }
        DEPART -> {
            val title = listOf("Sign out","Change server","Delete profile")[j.pick("leave")]
            Shell(c,"Account",title,"Check what stays on this device before continuing.",WpIcons.shieldCheck) {
                Prose(if(j.pick("leave")==2) "This would remove your private notes, history and settings. Shared books would remain."
                    else "Downloaded files would be removed from this device. Saved notes stay on the server.")
                if(j.linked.isNotEmpty()) c.to(ACCOUNTS,"Review connected accounts",WpIcons.link)
                c.to(TRANSFER,"Keep a copy first",WpIcons.download)
                j.confirm(title,"This is a rehearsal. No data or access will change.","Preview complete") { c.visit(if(j.pick("leave")==1) JOIN else LOGIN) }
                Action(WpIcons.x,"Cancel") { c.back() }
            }
        }
        BUDGET -> Shell(c,"Intelligence","Plan & limits","Example activity for this profile only.",WpIcons.sparkles) {
            Quote(provider,"3 of 10 requests used")
            Meter(.3f)
            j.switch("Ask before paid requests")
            j.switch("Warn near my limit")
            c.to(RECEIPT,"Last explanation",WpIcons.history,true)
            c.to(ACCOUNTS,"Manage accounts",WpIcons.plug)
        }
        TRANSFER -> Shell(c,"My data","Import & export","Review what’s included before making a copy.",WpIcons.download) {
            j.cycleRow("way","Direction","Export my data","Import a backup")
            if (j.pick("way")==0) {
                j.switch("Include reading history")
                j.switch("Include saved discoveries")
                c.to(EXPORT,"Only selected highlights",WpIcons.highlighter)
                j.confirm("Prepare export","Includes notes and highlights. Account secrets are always excluded.","Sample export ready")
            } else {
                Quote("Sample backup","18 notes   ·   2 conflicts")
                c.to(CONFLICT,"Review differences",WpIcons.history)
                j.confirm("Import matching notes","Leave both conflicting drafts untouched.","16 notes imported")
            }
        }
        AUTOMATION -> Shell(c,"Notes","When I save a highlight","Only new highlights from selected books are included.",WpIcons.refreshCw) {
            j.cycleRow("target","Destination","Markdown folder","Readwise","Webhook")
            j.switch("Include this book",BOOK)
            j.confirm("Enable rule","Make one copy when a highlight is saved.","Rule enabled")
            if(j.enabled("done:Enable rule")) c.to(OUTBOX,"View recent deliveries",WpIcons.history)
        }
        TOKEN -> Shell(c,"App access","Reading tracker","This example app has access to your bookshelf.",WpIcons.lock) {
            j.switch("Allow highlight access")
            j.switch("Allow reading progress")
            j.confirm("Remove access","Future updates to this app would stop.","Access removed")
        }
        SYNC_SERVICE -> {
            val service = readerLinks[j.pick("service")]
            Shell(c,"Sharing",service,"Choose what this service can receive. Earlier copies may remain there.",WpIcons.link) {
                j.cycleRow("service","Service",*readerLinks.toTypedArray())
                j.switch("$service progress")
                j.switch("$service highlights")
                j.confirm("Link $service","Share only the selected fields.","$service linked")
                c.to(MOVE,"Review a position conflict",WpIcons.mapPin)
            }
        }
        OFFLINE -> Shell(c,"Downloads","On this device","The server keeps the original.",WpIcons.download) {
            val downloaded = j.enabled("Keep offline")
            Item(BOOK,if(downloaded) "Available offline · 14 MB" else "Ready to download",WpIcons.bookOpen,true) { j.toggle("Keep offline") }
            if(downloaded) c.to(PAGE,"Read offline",WpIcons.bookOpen)
            c.to(OUTBOX,"Changes waiting to sync",WpIcons.cloudOff)
        }
        HIDDEN -> Shell(c,"Household",if(j.enabled("expiredLoan")) "Loan expired" else "Book unavailable",
            "Your place and private notes are still yours.",WpIcons.lock) {
            Item("Expired access",first=true,checked=j.enabled("expiredLoan")) { j.toggle("expiredLoan") }
            c.to(BOOKS,"Find my notes",WpIcons.notebookPen)
            c.to(COPIES,"Check other editions",WpIcons.library)
        }
        UNLINK -> Shell(c,"Editions","Separate two copies","Both files will remain in your library.",WpIcons.library) {
            Quote("Home copy","Chapter 7   ·   3 notes")
            Quote("Travel copy","Page 84   ·   1 note")
            c.to(MOVE,"Decide where annotations belong",WpIcons.mapPin)
            j.confirm("Separate copies","Keep original notes with their editions.","Copies separated")
        }
        ENRICH -> Shell(c,"Source review","Mae Linden","A proposed biography for the author page.",WpIcons.penLine) {
            Quote("From the jacket of The Last Light","Mae Linden writes about the people who live and work along the river.")
            j.switch("Use this biography")
            j.switch("Include a licensed portrait","Source and image permission required")
            j.switch("Write metadata to file","Keep the original copy")
            j.confirm("Apply changes","Keep a record of the original and source.","Changes applied")
        }
        else -> error("Unknown account step $p")
    }
}
