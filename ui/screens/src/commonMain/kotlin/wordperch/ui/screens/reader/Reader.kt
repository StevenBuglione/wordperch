package wordperch.ui.screens.reader

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route
import wordperch.ui.screens.tv.TvReader

@Composable
fun ReaderScreen(model: AppModel, route: Route.Reader) {
    if (model.isTv) TvReader(model, route) else TouchReader(model, route)
}
