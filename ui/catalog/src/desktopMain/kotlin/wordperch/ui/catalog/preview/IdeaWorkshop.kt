package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import kotlin.math.pow

@Composable
internal fun Membership(lab: Brainstorm, f: IdeaFrame) {
    val line=accent
    val alt=gold
    val muted=ink.copy(.14f)
    val critique=f.page==CRITIQUE
    val month = if (view.short) 6 else f.month
    val count = f.subscribers(month)
    val value = count * f.price
    val testLoss=f.loss/2
    val loss by animateFloatAsState(f.loss.toFloat(),tween(if (wp.reduceMotion) 0 else 420))
    Column(Modifier.fillMaxWidth().frost(shape).padding(if (view.short) 10.dp else gap),
        verticalArrangement=Arrangement.spacedBy(if (view.short) 2.dp else gap*.35f)) {
        WpText("Monthly revenue   ·   Month "+month,meta,wp.colors.text2)
        Row(verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(12.dp)) {
            WpText("$"+value,when { wp.isTv -> 68f; view.short -> 30f; else -> 42f },ink,book=true)
            WpText(count.toString()+" members",meta,line)
        }
        if (critique) WpText("At "+testLoss+"% loss   ·   $"+(f.copy(loss=testLoss).subscribers(month)*f.price),meta,alt)
        Canvas(Modifier.fillMaxWidth().height(when { wp.isTv -> 181.dp; view.short -> 57.dp;view.split -> 140.dp;else -> 95.dp })
            .padding(horizontal=6.dp,vertical=8.dp)) {
            repeat(4) { i ->
                val y=size.height*i/3
                drawLine(muted,Offset(0f,y),Offset(size.width,y),1.dp.toPx())
            }
            fun plot(percent:Float,color:Color,fill:Boolean) {
                val points=(0..6).map { m -> Offset(size.width*m/6,size.height*(1-(1-percent/100f).pow(m))) }
                val path=Path().apply { moveTo(0f,0f); points.drop(1).forEach { lineTo(it.x,it.y) } }
                drawPath(path,color,style=Stroke(2.4.dp.toPx(),cap=StrokeCap.Round))
                if (fill) {
                    path.lineTo(size.width,size.height)
                    path.lineTo(0f,size.height)
                    path.close()
                    drawPath(path,Brush.verticalGradient(listOf(color.copy(.33f),Color.Transparent)))
                }
                points.forEachIndexed { i,point ->
                    drawCircle(color,if(i==month) 6.dp.toPx() else 2.4.dp.toPx(),point)
                }
            }
            val x = size.width*month/6
            drawLine(muted,Offset(x,0f),Offset(x,size.height),2.dp.toPx())
            plot(loss,line,true)
            if (critique) plot(testLoss.toFloat(),alt,false)
        }
        Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.SpaceBetween) {
            WpText("Today",meta,dim)
            WpText("6 months",meta,dim)
        }
        if (!view.short) {
            AdjustValue("Month",month.toString(),month,1..6) { lab.change(f.copy(month=it)) }
            if(critique) {
                val increase = f.copy(loss=testLoss).subscribers(month)-count
                Prose("Keeping "+increase+" more members adds $"+(increase*f.price)+" this month, before costs.")
            }
        }
        if (critique) {
            ChoicePill("Try "+testLoss+"% loss",icon=WpIcons.refreshCw) {
                lab.go(SIMULATE,"What if fewer readers left?")
                lab.change(lab.frame.copy(loss=testLoss))
            }
        } else {
            AdjustValue("Monthly loss",f.loss.toString()+"%",f.loss,0..30) { lab.change(f.copy(loss=it)) }
            AdjustValue("Price","$"+f.price,f.price,1..40) { lab.change(f.copy(price=it)) }
        }
    }
}

@Composable
private fun AdjustValue(label: String,text: String,value: Int,range: IntRange,update: (Int)->Unit) {
    val size=if (wp.isTv) 56 else 44
    Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
        WpText(label,bodySize,ink,Modifier.weight(1f))
        Button(WpIcons.minus,"Decrease "+label,size=size) { update((value-1).coerceIn(range)) }
        Box(Modifier.width(if (wp.isTv) 110.dp else 64.dp),Alignment.Center) { WpText(text,bodySize,ink,weight=FontWeight.Medium) }
        Button(WpIcons.plus,"Increase "+label,size=size) { update((value+1).coerceIn(range)) }
    }
}

@Composable
internal fun Proposal(lab: Brainstorm) {
    val sentence=if (lab.modelContext) "Track how many founding members return after six months." else
        "If Jory had left, Mara might never have found someone to trust with the key."
    Column(Modifier.fillMaxWidth().frost(shape).padding(gap),verticalArrangement=Arrangement.spacedBy(9.dp)) {
        WpText(if (lab.modelContext) "Reading club pilot" else "The meaning of the key",bodySize*1.38f,ink,book=true)
        Field(lab.draft,"Your draft",if (view.short) 3 else 7,WpIcons.penLine)
        if (lab.suggestion) {
            WpText("Suggested addition",meta,accent)
            Prose(sentence,true)
            Row(horizontalArrangement=Arrangement.spacedBy(8.dp)) {
                ChoicePill("Apply",solid=true) {
                    lab.oldDraft=lab.draft.text.toString()
                    lab.draft.setTextAndPlaceCursorAtEnd(lab.draft.text.toString()+" "+sentence)
                    lab.suggestion=false
                }
                ChoicePill("Dismiss") { lab.suggestion=false }
            }
        } else if (lab.oldDraft!=null) Link(WpIcons.rotateCcw,"Undo edit") {
            lab.draft.setTextAndPlaceCursorAtEnd(lab.oldDraft.orEmpty())
            lab.oldDraft=null
        } else Link(WpIcons.sparkles,"Suggest an edit") { lab.suggestion=true }
        Link(WpIcons.bookmark,"Save with sources") { lab.proposeSave() }
    }
}

@Composable
internal fun Presentation(lab: Brainstorm,f: IdeaFrame,art: Boolean) {
    val i=f.slide
    val model=lab.modelContext
    val title=if (model) listOf("The first 100","Month six","The next step")[i]
        else listOf("The lesson","The watch","The decision")[i]
    val body=if (model) listOf("100 members at $"+f.price+" each.",
        "At "+f.loss+"% monthly loss, about "+f.subscribers(6)+" remain.",
        "Interview departing members and test one change.")[i] else moments[i].detail
    Column(Modifier.fillMaxWidth().frost(shape).padding(gap),verticalArrangement=Arrangement.spacedBy(10.dp)) {
        if (art && !model) Art(3+i,Modifier.fillMaxWidth().aspectRatio(3f).clip(RoundedCornerShape(12.dp)))
        WpText(title,bodySize*1.61f,ink,book=true)
        WpText(if (i==2 && lab.draft.text.isNotBlank()) lab.draft.text.toString() else body,bodySize,wp.colors.text2)
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.SpaceBetween) {
            Button(WpIcons.chevronLeft,"Previous slide") { lab.change(f.copy(slide=(i+2)%3)) }
            WpText((i+1).toString()+" / 3",meta,accent)
            Button(WpIcons.chevronRight,"Next slide") { lab.change(f.copy(slide=(i+1)%3)) }
        }
    }
}
