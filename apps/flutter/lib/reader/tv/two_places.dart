import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/progress.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../../ui/couch/glass.dart';
import '../../ui/symbol_view.dart';
import '../chapter_name.dart';
import '../facts.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import '../returning/words.dart';

Future<bool?> showTwoPlaces(
  BuildContext context,
  TwoPlaces card, {
  required bool dims,
}) => showGeneralDialog<bool>(
  context: context,
  barrierColor: Color(dims ? 0x66000000 : 0x00000000),
  transitionDuration: motion(context, 300),
  pageBuilder: (context, _, _) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: card,
  ),
  transitionBuilder: (context, animation, _, child) => FadeTransition(
    opacity: animation,
    child: SlideTransition(
      position: Tween(
        begin: const Offset(0, -.03),
        end: Offset.zero,
      ).chain(CurveTween(curve: Curves.easeOutCubic)).animate(animation),
      child: child,
    ),
  ),
);

Future<bool?> askWhichOfTwo(
  BuildContext context,
  ReadingSession r,
  Checkpoint there,
) async {
  final words = context.words;
  r.openOver.asking.value = true;
  try {
    return await showTwoPlaces(
      context,
      dims: !r.focus && !r.listening,
      TwoPlaces(
        placeTitle(words, r, there),
        placeDetail(words, r, there, now: DateTime.now()),
        ahead: r.ahead(there),
        changes: Listenable.merge([r, r.speaking]),
        goesOn: () => r.playing || r.speaking.value,
      ),
    );
  } finally {
    r.openOver.asking.value = false;
  }
}

String placeTitle(ReaderStrings words, ReadingSession r, Checkpoint there) {
  final who = there.device ?? words.tvPlaceAnother;
  final place = (r.edition.chapters.indexOf(there.href), there.offset);
  final number = place.$1 < 0 ? null : chapterNumber(r, place);
  if (number != null && number != chapterNumber(r)) {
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
  final name = place.$1 < 0 ? '' : chapterTitleOf(r, place);
  final age = switch (there.at) {
    final at? => placeAge(
      words,
      now.difference(DateTime.fromMillisecondsSinceEpoch(at * 1000)),
    ),
    null => null,
  };
  return [if (name.isNotEmpty) name, ?age];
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
    required this.ahead,
    required this.changes,
    required this.goesOn,
    super.key,
  });
  final String title;
  final List<String> detail;
  final bool ahead;
  final Listenable changes;
  final bool Function() goesOn;

  static const patience = Duration(seconds: 20);
  static const width = 544.0;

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
      child: Align(
        alignment: Alignment.topRight,
        child: Padding(
          padding: const EdgeInsets.only(top: 48, right: 56),
          child: SizedBox(
            width: TwoPlaces.width,
            child: CouchGlass(
              radius: 44,
              child: Material(
                type: MaterialType.transparency,
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(30, 28, 30, 30),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [_said, gap(26), _choices(words)],
                  ),
                ),
              ),
            ),
          ),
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
            child: const SizedBox.square(
              dimension: 68,
              child: Center(child: SymbolView(WpSymbol.phone, size: 38)),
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
