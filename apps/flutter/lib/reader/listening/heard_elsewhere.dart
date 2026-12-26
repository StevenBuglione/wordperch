import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../i18n/language.dart';
import '../tv/two_places.dart';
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
  return showTwoPlaces(
    context,
    dims: false,
    TwoPlaces(
      book.furtherOn(words, there),
      book.furtherDetail(words, there, now: DateTime.now()),
      ahead: true,
      changes: book,
      goesOn: () => book.playing,
    ),
  );
}

Future<bool?> _onPage(BuildContext context, HeardElsewhere there) =>
    showDialog<bool>(
      context: context,
      builder: (context) {
        final words = context.words;
        Widget answer(String name, {required bool goes}) => TextButton(
          onPressed: () => Navigator.pop(context, goes),
          autofocus: goes,
          child: Text(name),
        );
        return AlertDialog(
          title: Text(words.tvPlaceTwo),
          content: Text(switch (there.device) {
            final device? => words.listenElsewhereNamed(device),
            null => words.listenElsewhere,
          }),
          actions: [
            answer(words.tvPlaceStay, goes: false),
            answer(words.readerChromeGoThere, goes: true),
          ],
        );
      },
    );
