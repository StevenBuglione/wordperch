package wordperch.ui.screens

import wordperch.ui.screens.reader.SelectionLayout
import wordperch.ui.screens.reader.selectionLayout
import kotlin.test.Test
import kotlin.test.assertEquals

/** The selection menu never scrolls (#211): five across, four and More, or a list, by what fits. */
class SelectionMenuTest {
    @Test fun fiveFitAcrossWhenEveryLabelHasRoom() =
        assertEquals(SelectionLayout.ALL, selectionLayout(5, widest = 54f, room = 351f, pad = 6f, more = 48f))

    @Test fun theLastWaitsBehindMoreOnTheSmallestPhones() =
        assertEquals(SelectionLayout.MORE, selectionLayout(5, widest = 54f, room = 296f, pad = 6f, more = 48f))

    @Test fun theLargestTextStacksTheActions() =
        assertEquals(SelectionLayout.LIST, selectionLayout(5, widest = 150f, room = 351f, pad = 6f, more = 48f))

    @Test fun twoActionsNeverHideOneBehindMore() =
        assertEquals(SelectionLayout.LIST, selectionLayout(2, widest = 200f, room = 296f, pad = 6f, more = 48f))
}
