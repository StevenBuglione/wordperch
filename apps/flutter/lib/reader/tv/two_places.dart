import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/progress.dart';
import '../../domain/book_outline.dart';
import '../../domain/device_groups.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../../ui/wp_glyph.dart';
import '../chapter_name.dart';
import '../devices/words.dart';
import '../facts.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import '../returning/words.dart';
import 'corner_card.dart';

Future<bool?> askWhichOfTwo(
  BuildContext context,
  ReadingSession r,
  Checkpoint there,
) {
  final words = context.words;
  return showCornerCard<bool>(
    context,
    r,
    TwoPlaces(
      placeTitle(words, r, there),
      placeDetail(words, r, there, now: DateTime.now()),
      device: there.device,
      ahead: r.journal.begun || r.ahead(there),
      changes: Listenable.merge([r, r.speaking]),
      goesOn: () => r.playing || r.speaking.value,
    ),
  );
}

String placeTitle(ReaderStrings words, ReadingSession r, Checkpoint there) {
  if (r.journal.begun) return words.placeBegun;
  final who = deviceSaid(words, there.device) ?? words.tvPlaceAnother;
  final place = (r.edition.chapters.indexOf(there.href), there.offset);
  final number = place.$1 < 0 ? null : chapterHeard(r, place);
  if (number != null && number != chapterHeard(r, (r.section, r.offset))) {
    return words.tvPlaceInChapter(who, number);
  }
  return r.ahead(there)
      ? words.tvPlaceFurtherOn(who)
      : words.tvPlaceFurtherBack(who);
}

List<String> placeDetail(
  ReaderStrings words,
  ReadingSession r,
  Checkpoint there, {
  required DateTime now,
}) {
  final place = (r.edition.chapters.indexOf(there.href), there.offset);
  final number = place.$1 < 0 ? null : chapterHeard(r, place);
  final title = place.$1 < 0 ? '' : chapterTitleOf(r, place);
  final name =
      number != null && number != chapterHeard(r, (r.section, r.offset))
      ? nameWithoutNumber(title, number)
      : title;
  final age = switch (there.at) {
    final at? => placeAge(
      words,
      now.difference(DateTime.fromMillisecondsSinceEpoch(at * 1000)),
    ),
    null => null,
  };
  return [
    if (name.isNotEmpty) name,
    if (age != null)
      name.isEmpty ? age : '${age[0].toLowerCase()}${age.substring(1)}',
  ];
}

String placeAge(ReaderStrings words, Duration away) => switch (away) {
  < const Duration(minutes: 1) => words.settingsAgoNow,
  < const Duration(hours: 1) => words.settingsAgoMinutes(away.inMinutes),
  < const Duration(days: 1) => words.settingsAgoHours(away.inHours),
  _ => ReturnWords(words).ago(away),
};

class TwoPlaces extends StatefulWidget {
  const TwoPlaces(
    this.title,
    this.detail, {
    required this.device,
    required this.ahead,
    required this.changes,
    required this.goesOn,
    super.key,
  });
  final String title;
  final List<String> detail;
  final String? device;
  final bool ahead;
  final Listenable changes;
  final bool Function() goesOn;

  static const patience = Duration(seconds: 20);

  @override
  State<TwoPlaces> createState() => _TwoPlacesState();
}

class _TwoPlacesState extends State<TwoPlaces> {
  Timer? _patience;
  bool _answered = false;

  @override
  void initState() {
    super.initState();
    widget.changes.addListener(_goesOn);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _patience?.cancel();
    _patience = MediaQuery.accessibleNavigationOf(context)
        ? null
        : Timer(TwoPlaces.patience, () => _answer(null));
  }

  @override
  void dispose() {
    _patience?.cancel();
    widget.changes.removeListener(_goesOn);
    super.dispose();
  }

  void _goesOn() {
    if (widget.goesOn()) _answer(null);
  }

  void _answer(bool? goes) {
    if (_answered || !mounted) return;
    _answered = true;
    Navigator.of(context).pop(goes);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) _answer(false);
      },
      child: CornerCard(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [_said, gap(26), _choices(words)],
        ),
      ),
    );
  }

  Widget get _said => MergeSemantics(
    child: Semantics(
      liveRegion: true,
      child: Row(
        spacing: 20,
        children: [
          DecoratedBox(
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: white.withValues(alpha: .14),
            ),
            child: SizedBox.square(
              dimension: 68,
              child: Center(
                child: WpGlyph(deviceIcon(kindSaidBy(widget.device)), size: 38),
              ),
            ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 5,
              children: [
                text(widget.title, 29, bold: true, tracking: -.6, lines: 2),
                if (widget.detail.isNotEmpty)
                  Facts(
                    widget.detail,
                    24,
                    color: white.withValues(alpha: .7),
                    lines: 1,
                  ),
              ],
            ),
          ),
        ],
      ),
    ),
  );

  Widget _choices(ReaderStrings words) => Row(
    spacing: 18,
    children: [
      for (final (name, goes) in [
        (words.readerChromeGoThere, true),
        (words.tvPlaceStay, false),
      ])
        Expanded(
          child: CouchButton(
            name,
            null,
            () => _answer(goes),
            wide: true,
            first: goes == widget.ahead,
          ),
        ),
    ],
  );
}
