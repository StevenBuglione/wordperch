import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../i18n/language.dart';
import '../../reading_spot.dart';
import '../home_opening.dart';

String factsOf(BuildContext context, CatalogBook book, ReadingSpot? saved) {
  final words = context.words;
  final standing = HomeOpening.standing(context, book, saved);
  final percent = saved?.percent ?? book.percent;
  final share = words.libraryPercentRead(percent);
  return [
    ...standing,
    if (percent > 0 && !book.estimate && !standing.contains(share)) share,
  ].join('  ·  ');
}
