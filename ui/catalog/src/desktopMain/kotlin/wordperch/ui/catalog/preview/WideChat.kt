package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*

/** A single reading measure. Only the requested passage takes space away from the conversation. */
@Composable
internal fun WideChat(c: Conversation, landing: Boolean, art: Boolean = true, visual: Boolean = false) {
    val ms = if (wp.reduceMotion) 0 else 240
    val source = c.panel == Panel.SOURCE
    val margin = if (view.wide) 38.dp else 22.dp
    Row(Modifier.fillMaxSize().then(view.safe).padding(horizontal = margin, vertical = 18.dp),
        horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        Column(Modifier.weight(1f).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
            if (landing) {
                Box(Modifier.fillMaxWidth(), Alignment.Center) {
                    Box(Modifier.align(Alignment.CenterStart)) {
                        Button(menu, "Chat history") { c.panel = Panel.HISTORY }
                    }
                    StageNav(c)
                    Box(Modifier.align(Alignment.CenterEnd)) {
                        Button(WpIcons.notebookPen, "Notebook") { c.panel = Panel.NOTE }
                    }
                }
                Column(Modifier.fillMaxWidth().weight(1f).padding(start = margin),
                    verticalArrangement = Arrangement.Center) {
                    StageTitle(c)
                    Spacer(Modifier.height(26.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpButton("Catch me up", { c.open(Topic.RECAP) }, icon = WpIcons.history, lifted = true)
                        WpButton("Who’s who", { c.study.show(StudyPage.PEOPLE) }, kind = ButtonKind.SECONDARY, icon = WpIcons.users)
                        WpButton(c.study.quizLabel, { c.open(Topic.QUIZ) }, kind = ButtonKind.SECONDARY, icon = WpIcons.lightbulb)
                    }
                    Spacer(Modifier.height(if (view.wide) 12.dp else 76.dp))
                }
            } else {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(WpIcons.chevronLeft, "Back") { c.back() }
                    if (!visual && (view.wide || !source)) Button(menu, "Chat history") { c.panel = Panel.HISTORY }
                    Box(Modifier.weight(1f), Alignment.Center) {
                        if (visual && (c.lab.modelContext || c.lab.origin != BOOK)) {
                            WpText(c.bookContext, 18f, ink)
                        } else BookIdentity(c, Modifier.action("Reading context", RoundedCornerShape(12.dp)) {
                            c.panel = Panel.SCOPE
                        }.padding(6.dp))
                    }
                    if (visual) AnswerActions(c) else Button(WpIcons.penLine, "New chat") { c.open() }
                }
                val narrow = source && !view.wide
                val column = Modifier.widthIn(max = 716.dp).fillMaxWidth()
                if (!narrow && (!visual || c.lab.previousAnswer != null)) WpText(c.topic.title, 32f, ink, column.padding(top = 34.dp),
                    weight = FontWeight.Medium, book = true)
                Transcript(c, column.weight(1f), art, visual)
            }
            Box(Modifier.widthIn(max = 716.dp).fillMaxWidth().padding(bottom = 16.dp), Alignment.Center) {
                ChatInput(c, visual)
            }
        }
        AnimatedVisibility(source, enter = expandHorizontally(tween(ms)) + fadeIn(tween(ms)),
            exit = shrinkHorizontally(tween(ms)) + fadeOut(tween(ms / 2))) {
            Box(Modifier.width(if (view.wide) 410.dp else 346.dp).fillMaxHeight()
                .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(sheet)) {
                PanelContent(c, Panel.SOURCE)
            }
        }
    }
}
