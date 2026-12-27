import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';
import '../i18n/language.dart';
import '../tv/corner_card.dart';
import '../tv/two_places.dart';
import '../two_places.dart';
import 'heard_book.dart';
import 'heard_words.dart';

enum HeardAnswer { went, stayed, unanswered }

Future<HeardAnswer> askElsewhere(BuildContext context, HeardBook book) async {
  final there = book.elsewhere;
  if (there == null) return HeardAnswer.stayed;
  final played = book.playing, couch = displayOf(context).couch;
  if (played) book.pause();
  final goes = couch
      ? await _onTv(context, book, there)
      : await _onPage(context, there) ?? false;
  if (!context.mounted) return HeardAnswer.unanswered;
  switch (goes) {
    case null:
      return HeardAnswer.unanswered;
    case true:
      await book.goThere();
    case false:
      book.stayHere();
  }
  if (played && context.mounted && !book.playing && book.error == null) {
    book.toggle();
  }
  return goes && book.error == null ? HeardAnswer.went : HeardAnswer.stayed;
}

Future<bool?> _onTv(
  BuildContext context,
  HeardBook book,
  HeardElsewhere there,
) {
  final words = context.words;
  return openCornerCard<bool>(
    context,
    dims: false,
    TwoPlaces(
      book.furtherOn(words, there),
      book.furtherDetail(words, there, now: DateTime.now()),
      device: there.device,
      ahead: true,
      changes: book,
      goesOn: () => book.playing,
    ),
  );
}

Future<bool?> _onPage(BuildContext context, HeardElsewhere there) async {
  final words = context.words;
  final said = switch (there) {
    (begun: true, device: _, at: _, chapter: _, gone: _) =>
      words.placeBegunSaid,
    (:final device?, begun: _, at: _, chapter: _, gone: _) =>
      words.listenElsewhereNamed(device),
    _ => words.listenElsewhere,
  };
  final place = await askPlace(context, said, [
    (
      there.begun ? words.placeBegunGo : words.readerChromeGoThere,
      WhichPlace.there,
    ),
    (words.tvPlaceStay, WhichPlace.here),
  ]);
  return place == null ? null : place == WhichPlace.there;
}
