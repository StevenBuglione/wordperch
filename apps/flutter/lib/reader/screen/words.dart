import 'package:flutter/widgets.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/book_films.dart';
import '../components.dart' show humanError;
import '../i18n/language.dart';

String filmName(String title, int? year) =>
    year == null ? title : '$title ($year)';

String filmKind(ReaderStrings w, ScreenKind kind) => switch (kind) {
  ScreenKind.film => w.screenFilm,
  ScreenKind.series => w.screenSeries,
};

String filmStanding(ReaderStrings w, ScreenFilm film) => film.trailers > 0
    ? w.screenHasTrailer
    : film.copies > 0
    ? w.screenHasCopy
    : w.screenHasNothing;

String filmProblem(BuildContext context, Object error) {
  final w = context.words;
  return switch (error is ApiFailure ? error.code : null) {
    'screen_already_linked' => w.screenAlready,
    'screen_film_not_found' || 'screen_link_not_found' => w.screenGone,
    _ => humanError(error),
  };
}
