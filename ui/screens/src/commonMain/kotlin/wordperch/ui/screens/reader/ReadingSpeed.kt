package wordperch.ui.screens.reader

import wordperch.client.DisplayBook
import wordperch.client.SectionInfo
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import kotlin.math.ceil

/**
 * Reading speed (#181): one pace, in words a minute, behind every time estimate on this device: Page, Home, the book
 * page, Contents and the TV. Focus keeps its own pace and Listen its voice rate, since those set how fast the words go.
 * The server sends word counts; an older server sends only minutes at [SERVER_WPM], which are scaled the same way.
 */
internal object ReadingSpeed {
    /** This device's pace: state, so every estimate on screen follows a change at once. [AppModel] loads and keeps it. */
    var wpm by mutableIntStateOf(250)
    const val KEY = "reader.wpm"
    const val DEFAULT = 250
    /** The pace an older server's minutes assume. */
    const val SERVER_WPM = 250
    val choices = listOf(150, 200, 250, 300, 350, 400, 500)
    fun valid(v: Int?): Int? = v?.takeIf { it in 100..1000 }
}

/** Minutes, fractional, to read [words] at [wpm]; from [minutes] at the server's pace when there's no word count. */
internal fun readingTime(words: Int?, minutes: Int?, wpm: Int): Float? = when {
    words != null && words > 0 -> words.toFloat() / wpm.coerceAtLeast(1)
    minutes != null && minutes > 0 -> minutes * ReadingSpeed.SERVER_WPM.toFloat() / wpm.coerceAtLeast(1)
    else -> null
}

/** Whole minutes for a section at [wpm], never under one for a section with text; 0 for an empty one. */
internal fun SectionInfo.minutesAt(wpm: Int = ReadingSpeed.wpm): Int = readingTime(words, minutes, wpm)?.let { ceil(it).toInt().coerceAtLeast(1) } ?: 0

/** Minutes left in [book] at [wpm], or null when the server didn't say. */
internal fun DisplayBook.minutesLeftAt(wpm: Int = ReadingSpeed.wpm): Int? = readingTime(wordsLeft, minutesLeft, wpm)?.let { ceil(it).toInt() }

/** Minutes for the whole of [book] at [wpm], or null when the server didn't say. */
internal fun DisplayBook.minutesAt(wpm: Int = ReadingSpeed.wpm): Int? = readingTime(words, minutes, wpm)?.let { ceil(it).toInt() }
