import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../test_me/buttons.dart';
import '../tv/pause/cards.dart';
import '../tv/pause/view.dart';
import '../tv/said.dart';
import '../tv/side.dart';
import 'heading.dart';

typedef LookBackActs = ({
  bool Function(Json moment) kept,
  void Function(Json moment) save,
  void Function(Json moment) read,
  void Function(Json moment)? ask,
  VoidCallback? recap,
  VoidCallback? test,
  VoidCallback onward,
});

class CouchLookBack extends StatefulWidget {
  const CouchLookBack(
    this.session,
    this.book, {
    required this.chapter,
    required this.moments,
    required this.met,
    required this.acts,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String chapter;
  final List<Json> moments;
  final List<String> met;
  final LookBackActs acts;

  @override
  State<CouchLookBack> createState() => _CouchLookBackState();
}

class _CouchLookBackState extends State<CouchLookBack> {
  int _at = 0;

  static const _title = 772.0, _row = 932.0, _cover = 560.0;

  static String _shown(Json moment) =>
      (moment['shown'] ?? moment['quote']) as String;

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final by = switch (event.logicalKey) {
      LogicalKeyboardKey.arrowUp => -1,
      LogicalKeyboardKey.arrowDown => 1,
      _ => 0,
    };
    final to = _at + by;
    if (by == 0 || to < 0 || to >= widget.moments.length) {
      return KeyEventResult.ignored;
    }
    setState(() => _at = to);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false,
    skipTraversal: true,
    onKeyEvent: _key,
    child: MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.3,
      child: Stack(
        fit: StackFit.expand,
        children: [
          Positioned(
            top: PauseView.area.top,
            right: TvSide.edge,
            child: BookCover(
              widget.session,
              widget.book,
              _cover,
              lifted: true,
              alignment: Alignment.topRight,
            ),
          ),
          if (widget.moments.isNotEmpty)
            Positioned.fromRect(rect: PauseView.area, child: _words(context)),
          Positioned(
            left: TvSide.edge,
            right: TvSide.edge,
            top: _title,
            child: _names(context),
          ),
          Positioned(
            left: TvSide.edge,
            right: TvSide.edge,
            top: _row,
            child: _buttons(context),
          ),
        ],
      ),
    ),
  );

  Widget _words(BuildContext context) {
    final moments = widget.moments;
    Widget? beside(int at) => at < 0 || at >= moments.length
        ? null
        : TvSaid.near(context, _shown(moments[at]), lines: 1);
    return Semantics(
      liveRegion: true,
      child: MediaQuery.withNoTextScaling(
        child: TvSaid(
          _at,
          _shown(moments[_at]),
          before: beside(_at - 1),
          after: beside(_at + 1),
        ),
      ),
    );
  }

  Widget _names(BuildContext context) {
    final words = context.words, moments = widget.moments;
    final title = moments.isEmpty
        ? words.studyChapterComplete
        : headingOf(words, moments[_at]);
    final named =
        moments.elementAtOrNull(_at)?['names'] as List? ?? const <Object?>[];
    return Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 48,
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 2,
            children: [
              text(
                [
                  widget.chapter,
                  if (!widget.met.every(named.contains))
                    words.studyDebriefMet(widget.met.join(', ')),
                ].join('  ·  '),
                27,
                weight: FontWeight.w500,
                lines: 1,
              ),
              Semantics(
                header: true,
                child: FittedWords(
                  title,
                  54,
                  height: 1.12,
                  lines: 1,
                  book: false,
                  weight: FontWeight.w700,
                ),
              ),
            ],
          ),
        ),
        if (moments.length > 1)
          Padding(
            padding: const EdgeInsets.only(bottom: 22),
            child: Row(
              spacing: 20,
              children: [
                _UpDown(up: _at > 0, down: _at < moments.length - 1),
                TestSteps(
                  _at,
                  moments.length,
                  name: words.readerPagePlace(_at + 1, moments.length),
                ),
              ],
            ),
          ),
      ],
    );
  }

  Widget _buttons(BuildContext context) {
    final words = context.words, acts = widget.acts;
    final moment = widget.moments.elementAtOrNull(_at);
    return FittedBox(
      fit: BoxFit.scaleDown,
      alignment: Alignment.centerLeft,
      child: Row(
        spacing: 18,
        children: [
          CouchButton(words.studyKeepReading, null, acts.onward, first: true),
          if (moment != null) ...[
            CouchButton(words.studyReadIt, null, () => acts.read(moment)),
            if (moment['kind'] != 'note')
              acts.kept(moment)
                  ? CouchButton(words.libraryFilterSaved, Icons.check, () {})
                  : CouchButton(
                      words.commonSave,
                      null,
                      () => acts.save(moment),
                    ),
            if (acts.ask case final ask?)
              CouchButton(words.appTabAsk, null, () => ask(moment)),
          ],
          if (acts.recap case final recap?)
            CouchButton(words.libraryHomeRecap, null, recap),
          if (acts.test case final test?) CouchButton(words.testMe, null, test),
        ],
      ),
    );
  }
}

class _UpDown extends StatelessWidget {
  const _UpDown({required this.up, required this.down});
  final bool up, down;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return ExcludeSemantics(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final (icon, more) in [
            (Icons.keyboard_arrow_up, up),
            (Icons.keyboard_arrow_down, down),
          ])
            WpGlyph(
              icon,
              size: 40,
              color: ink.withValues(alpha: more ? .9 : .3),
            ),
        ],
      ),
    );
  }
}
